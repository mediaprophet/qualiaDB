//! O(1) constant-pool interning cache for [`super::op::Chunk`].

use super::op::Const;
use std::collections::HashMap;

/// Lazy interning index accelerating `Chunk::add_string` and `Chunk::add_iri` from O(N) to O(1).
///
/// The cache is ignored by `PartialEq` on `Chunk` and stays empty on `decode_chunk`
/// until new constants are interned. Direct length changes (push/truncate) are
/// synced automatically; in-place overwrites are caught on stale-hit lookup and
/// trigger a rebuild.
#[derive(Debug, Clone, Default)]
pub(crate) struct ConstInternCache {
    strings: HashMap<String, u16>,
    iris: HashMap<String, u16>,
    indexed_len: usize,
}

impl ConstInternCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn sync(&mut self, constants: &[Const]) {
        if constants.len() < self.indexed_len {
            self.strings.clear();
            self.iris.clear();
            self.indexed_len = 0;
        }
        for idx in self.indexed_len..constants.len() {
            if let Ok(slot) = u16::try_from(idx) {
                match &constants[idx] {
                    Const::String(s) => {
                        self.strings.entry(s.clone()).or_insert(slot);
                    }
                    Const::Iri(s) => {
                        self.iris.entry(s.clone()).or_insert(slot);
                    }
                }
            }
        }
        self.indexed_len = constants.len();
    }

    pub(crate) fn intern_string(&mut self, constants: &mut Vec<Const>, s: &str) -> u16 {
        self.sync(constants);
        if let Some(&idx) = self.strings.get(s) {
            if matches!(constants.get(idx as usize), Some(Const::String(x)) if x == s) {
                return idx;
            }
            // Slot was overwritten externally; rebuild and retry once.
            self.indexed_len = constants.len().saturating_add(1);
            self.sync(constants);
            if let Some(&idx) = self.strings.get(s) {
                return idx;
            }
        }
        let idx = constants.len() as u16;
        let owned = s.to_string();
        self.strings.insert(owned.clone(), idx);
        constants.push(Const::String(owned));
        self.indexed_len = constants.len();
        idx
    }

    pub(crate) fn intern_iri(&mut self, constants: &mut Vec<Const>, s: &str) -> u16 {
        self.sync(constants);
        if let Some(&idx) = self.iris.get(s) {
            if matches!(constants.get(idx as usize), Some(Const::Iri(x)) if x == s) {
                return idx;
            }
            self.indexed_len = constants.len().saturating_add(1);
            self.sync(constants);
            if let Some(&idx) = self.iris.get(s) {
                return idx;
            }
        }
        let idx = constants.len() as u16;
        let owned = s.to_string();
        self.iris.insert(owned.clone(), idx);
        constants.push(Const::Iri(owned));
        self.indexed_len = constants.len();
        idx
    }
}
