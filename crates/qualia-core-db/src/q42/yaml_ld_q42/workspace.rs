use super::{emit_spo, lex_insert, HcfCompileResult};
use crate::NQuin;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Represents a simple event from the streaming YAML lexer.
/// In a zero-alloc edge system, these would stream directly from a `&[u8]` buffer.
#[derive(Debug)]
pub enum YamlToken<'a> {
    MapStart,
    MapEnd,
    ListStart,
    ListEnd,
    Key(&'a str),
    ValueString(&'a str),
    ValueInt(i64),
}

/// A lightweight, state-machine based lexer for yaml-ld-q42.
/// Designed to parse without full document materialisation, avoiding `Vec` or `String` allocs
/// during the hot-path traversal of pane manifests.
pub struct YamlStreamingLexer<'a> {
    buffer: &'a [u8],
    cursor: usize,
}

impl<'a> YamlStreamingLexer<'a> {
    /// Creates a default `YamlStreamingLexer`.
    pub fn new(buffer: &'a [u8]) -> Self {
        Self { buffer, cursor: 0 }
    }

    fn skip_ws_and_comments(&mut self) {
        while self.cursor < self.buffer.len() {
            let b = self.buffer[self.cursor];
            if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                self.cursor += 1;
                continue;
            }
            if b == b'#' {
                while self.cursor < self.buffer.len() && self.buffer[self.cursor] != b'\n' {
                    self.cursor += 1;
                }
                continue;
            }
            break;
        }
    }

    /// Advance the lexer to the next semantic token.
    pub fn next_token(&mut self) -> Option<YamlToken<'a>> {
        self.skip_ws_and_comments();
        if self.cursor >= self.buffer.len() {
            return None;
        }
        if self.buffer[self.cursor] == b'-' {
            self.cursor += 1;
            return Some(YamlToken::ListStart);
        }
        let start = self.cursor;
        while self.cursor < self.buffer.len() {
            let b = self.buffer[self.cursor];
            if b == b':' || b.is_ascii_whitespace() {
                break;
            }
            self.cursor += 1;
        }
        if self.cursor >= self.buffer.len() || self.buffer[self.cursor] != b':' {
            self.cursor = self.buffer.len();
            return None;
        }
        let key = std::str::from_utf8(&self.buffer[start..self.cursor]).ok()?;
        self.cursor += 1;
        Some(YamlToken::Key(key))
    }
}

/// A fully structured Webizen Studio workspace, typically deserialized from yaml-ld-q42.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WebizenWorkspace {
    #[serde(rename = "@id", default)]
    pub id: Option<String>,
    #[serde(default)]
    pub theme_tokens: BTreeMap<String, String>,
    pub pages: Vec<Page>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Page {
    #[serde(default)]
    pub url_path: String,
    pub name: String,
    #[serde(default)]
    pub panes: Vec<Pane>,
    #[serde(default)]
    pub views: Vec<ManifoldView>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Pane {
    pub component_id: String,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    #[serde(default)]
    pub data_bindings: Vec<String>,
}

/// Phase 5 Manifold World view definition (`QappView` wire representation).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ManifoldView {
    pub manifold: String,
    #[serde(default = "default_view_kind")]
    pub kind: String,
    #[serde(default = "default_view_sensitivity")]
    pub sensitivity: String,
    #[serde(default)]
    pub requires_attestation: bool,
}

fn default_view_kind() -> String {
    "Scene3D".into()
}

fn default_view_sensitivity() -> String {
    "Public".into()
}

/// Parses a `yaml-ld-q42/workspace` byte stream (including 2D `panes` and Phase 5 Manifold `views`),
/// populates the `Q42LEX` surface map, and compiles into 48-byte `NQuin` records.
pub fn compile_workspace_yaml_ld_to_quins(
    yaml_bytes: &[u8],
    namespace: u64,
    lamport_clock: u64,
) -> Result<HcfCompileResult, &'static str> {
    let mut lexer = YamlStreamingLexer::new(yaml_bytes);
    while lexer.next_token().is_some() {}

    let workspace: WebizenWorkspace =
        serde_yaml::from_slice(yaml_bytes).map_err(|_| "Failed to parse yaml-ld-q42 payload")?;

    let mut quins = Vec::new();
    let mut lexicon: HashMap<u64, String> = HashMap::new();

    let ws_id = workspace
        .id
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("q42:WebizenWorkspaceRoot");
    let ws_subject = lex_insert(&mut lexicon, ws_id);
    emit_spo(
        &mut quins,
        &mut lexicon,
        ws_subject,
        "rdf:type",
        "WebizenWorkspace",
        namespace,
        lamport_clock,
    );

    for (token_key, token_val) in &workspace.theme_tokens {
        let token_pred = format!("q42:themeToken:{token_key}");
        emit_spo(
            &mut quins,
            &mut lexicon,
            ws_subject,
            &token_pred,
            token_val,
            namespace,
            lamport_clock,
        );
    }

    let pred_pane = lex_insert(&mut lexicon, "q42:SystemPaneState");
    let pred_page = lex_insert(&mut lexicon, "q42:SystemPageDef");

    for (pi, page) in workspace.pages.into_iter().enumerate() {
        let page_id_surface = if page.url_path.trim().is_empty() {
            format!("{ws_id}#page-{pi}")
        } else {
            page.url_path.clone()
        };
        let page_hash = lex_insert(&mut lexicon, &page_id_surface);
        let page_name_hash = lex_insert(&mut lexicon, &page.name);

        let page_meta = lamport_clock << 32;
        quins.push(NQuin {
            subject: page_hash,
            predicate: pred_page,
            object: page_name_hash,
            context: namespace,
            metadata: page_meta,
            parity: page_hash ^ pred_page ^ page_name_hash ^ namespace ^ page_meta,
        });

        for pane in page.panes {
            let packed_layout: u64 = ((pane.x as u64) << 24)
                | ((pane.y as u64) << 16)
                | ((pane.w as u64) << 8)
                | (pane.h as u64);

            let metadata = packed_layout | (lamport_clock << 32);
            let subject = lex_insert(&mut lexicon, &pane.component_id);

            quins.push(NQuin {
                subject,
                predicate: pred_pane,
                object: page_hash,
                context: namespace,
                metadata,
                parity: subject ^ pred_pane ^ page_hash ^ namespace ^ metadata,
            });

            for binding in &pane.data_bindings {
                emit_spo(
                    &mut quins,
                    &mut lexicon,
                    subject,
                    "q42:paneDataBinding",
                    binding,
                    namespace,
                    lamport_clock,
                );
            }
        }

        for (vi, view) in page.views.into_iter().enumerate() {
            let view_id = format!("{page_id_surface}#view-{vi}");
            let view_subject = lex_insert(&mut lexicon, &view_id);
            emit_spo(
                &mut quins,
                &mut lexicon,
                page_hash,
                "q42:ManifoldViewDef",
                &view_id,
                namespace,
                lamport_clock,
            );
            emit_spo(
                &mut quins,
                &mut lexicon,
                view_subject,
                "q42:viewManifold",
                &view.manifold,
                namespace,
                lamport_clock,
            );
            emit_spo(
                &mut quins,
                &mut lexicon,
                view_subject,
                "q42:viewKind",
                &view.kind,
                namespace,
                lamport_clock,
            );
            emit_spo(
                &mut quins,
                &mut lexicon,
                view_subject,
                "q42:viewSensitivity",
                &view.sensitivity,
                namespace,
                lamport_clock,
            );
            emit_spo(
                &mut quins,
                &mut lexicon,
                view_subject,
                "q42:viewRequiresAttestation",
                if view.requires_attestation {
                    "true"
                } else {
                    "false"
                },
                namespace,
                lamport_clock,
            );
        }
    }

    Ok((quins, lexicon))
}

/// Backward-compatible workspace compiler returning `Vec<NQuin>`.
pub fn compile_yaml_ld_to_quins(
    yaml_bytes: &[u8],
    namespace: u64,
    lamport_clock: u64,
) -> Result<Vec<NQuin>, &'static str> {
    compile_workspace_yaml_ld_to_quins(yaml_bytes, namespace, lamport_clock).map(|(quins, _)| quins)
}

