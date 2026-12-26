// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Strict `#![no_std]` statement- and subject-aware Turtle parser for fiscal instruments.
//! Strips `#` comments only outside `<IRI>` and `"..."` literals, requires a single subject,
//! enforces valid prefixes and punctuation, requires `qtax:carfPosture`, and rejects unknown
//! or duplicate single-valued predicates.

use crate::{bps_valid, iso3166_valid, BasisPoints, CarfDcrrPosture, TaxError};

pub(crate) struct ParsedInstrumentTurtle {
    pub source_iso3166: u16,
    pub residence_iso3166: u16,
    pub royalty_cap_bps: BasisPoints,
    pub gst_b2c_bps: BasisPoints,
    pub carf_posture: CarfDcrrPosture,
    pub treaty_in_force: bool,
    pub legislative_uri_digest: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Tok<'a> {
    Iri(&'a str),
    Str(&'a str),
    Word(&'a str),
    Semi,
    Dot,
    Comma,
}

const KNOWN_PREFIXES: [&str; 8] = [
    "qinst:", "qtax:", "xsd:", "rdf:", "rdfs:", "time:", "prov:", "dcterms:",
];

fn tokenize<'a>(input: &'a str, out: &mut [Tok<'a>; 128]) -> Result<usize, TaxError> {
    let bytes = input.as_bytes();
    let (mut i, mut count) = (0usize, 0usize);
    let mut push = |tok: Tok<'a>| -> Result<(), TaxError> {
        if count >= out.len() {
            return Err(TaxError::InvalidTurtleSchema);
        }
        out[count] = tok;
        count += 1;
        Ok(())
    };

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b';' {
            push(Tok::Semi)?;
            i += 1;
            continue;
        }
        if b == b'.' {
            push(Tok::Dot)?;
            i += 1;
            continue;
        }
        if b == b',' {
            push(Tok::Comma)?;
            i += 1;
            continue;
        }
        if b == b'<' {
            let start = i + 1;
            i = start;
            while i < bytes.len() && bytes[i] != b'>' && bytes[i] != b'\n' {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'>' {
                return Err(TaxError::InvalidTurtleSchema);
            }
            let inner = input.get(start..i).ok_or(TaxError::InvalidTurtleSchema)?;
            if inner.is_empty() || inner.bytes().any(|c| c.is_ascii_whitespace()) {
                return Err(TaxError::InvalidTurtleSchema);
            }
            push(Tok::Iri(inner))?;
            i += 1;
            continue;
        }
        if b == b'"' {
            let start = i + 1;
            i = start;
            while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\n' {
                if bytes[i] == b'\\' {
                    return Err(TaxError::InvalidTurtleSchema);
                }
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'"' {
                return Err(TaxError::InvalidTurtleSchema);
            }
            let inner = input.get(start..i).ok_or(TaxError::InvalidTurtleSchema)?;
            push(Tok::Str(inner))?;
            i += 1;
            // Allow optional `^^xsd:datatype` suffix directly attached to a quoted literal.
            if i + 2 <= bytes.len() && &bytes[i..i + 2] == b"^^" {
                i += 2;
                let dt_start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !matches!(bytes[i], b';' | b'.' | b',' | b'#')
                {
                    i += 1;
                }
                let dt = input.get(dt_start..i).ok_or(TaxError::InvalidTurtleSchema)?;
                if !matches!(
                    dt,
                    "xsd:unsignedShort" | "xsd:unsignedInt" | "xsd:integer" | "xsd:nonNegativeInteger"
                ) {
                    return Err(TaxError::InvalidTurtleSchema);
                }
            }
            continue;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b';' | b'.' | b',' | b'#' | b'<' | b'>' | b'"')
        {
            i += 1;
        }
        let word = input.get(start..i).ok_or(TaxError::InvalidTurtleSchema)?;
        if word.is_empty() {
            return Err(TaxError::InvalidTurtleSchema);
        }
        push(Tok::Word(word))?;
    }
    Ok(count)
}

fn parse_u64_obj(tok: Tok<'_>) -> Result<u64, TaxError> {
    let raw = match tok {
        Tok::Word(w) | Tok::Str(w) => w,
        _ => return Err(TaxError::InvalidTurtleSchema),
    };
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(TaxError::IntegerOutOfRange);
    }
    raw.parse::<u64>().map_err(|_| TaxError::IntegerOutOfRange)
}

fn parse_iso_obj(tok: Tok<'_>) -> Result<u16, TaxError> {
    let v = u16::try_from(parse_u64_obj(tok)?).map_err(|_| TaxError::IntegerOutOfRange)?;
    if iso3166_valid(v) { Ok(v) } else { Err(TaxError::InvalidJurisdictionCode) }
}

fn parse_bps_obj(tok: Tok<'_>) -> Result<BasisPoints, TaxError> {
    let v = u32::try_from(parse_u64_obj(tok)?).map_err(|_| TaxError::IntegerOutOfRange)?;
    if bps_valid(v) { Ok(v) } else { Err(TaxError::IntegerOutOfRange) }
}

fn is_valid_subject(tok: Tok<'_>) -> bool {
    match tok {
        Tok::Iri(s) => !s.is_empty(),
        Tok::Word(w) => {
            if let Some((pfx, local)) = w.split_once(':') {
                !pfx.is_empty() && !local.is_empty()
            } else {
                false
            }
        }
        _ => false,
    }
}

pub(crate) fn parse_instrument_turtle(turtle: &str) -> Result<ParsedInstrumentTurtle, TaxError> {
    let mut tokens = [Tok::Dot; 128];
    let n = tokenize(turtle, &mut tokens)?;
    let toks = &tokens[..n];
    let mut idx = 0usize;

    // Parse optional `@prefix` declarations strictly before the subject statement.
    while idx < toks.len() {
        if let Tok::Word("@prefix") = toks[idx] {
            if idx + 3 >= toks.len() {
                return Err(TaxError::InvalidTurtleSchema);
            }
            let (Tok::Word(pfx), Tok::Iri(_), Tok::Dot) = (toks[idx + 1], toks[idx + 2], toks[idx + 3]) else {
                return Err(TaxError::InvalidTurtleSchema);
            };
            if !KNOWN_PREFIXES.contains(&pfx) {
                return Err(TaxError::InvalidTurtleSchema);
            }
            idx += 4;
        } else {
            break;
        }
    }

    if idx >= toks.len() {
        return Err(TaxError::InvalidTurtleSchema);
    }
    let subject = toks[idx];
    if !is_valid_subject(subject) {
        return Err(TaxError::InvalidTurtleSchema);
    }
    idx += 1;

    let (mut src, mut dst, mut rwt, mut gst) = (None, None, None, None);
    let (mut leg, mut posture, mut treaty, mut saw_type) = (None, None, None, false);
    let mut saw_end_dot = false;

    while idx < toks.len() {
        if saw_end_dot {
            // Only one subject statement block is permitted per instrument cartridge.
            return Err(TaxError::InvalidTurtleSchema);
        }
        let Tok::Word(pred) = toks[idx] else {
            return Err(TaxError::InvalidTurtleSchema);
        };
        idx += 1;
        if idx >= toks.len() {
            return Err(TaxError::InvalidTurtleSchema);
        }
        let obj = toks[idx];
        idx += 1;

        match pred {
            "a" | "rdf:type" => {
                if saw_type { return Err(TaxError::InvalidTurtleSchema); }
                match obj {
                    Tok::Word("qinst:DoubleTaxAgreementInstrument" | "qinst:SemanticInstrument") => saw_type = true,
                    _ => return Err(TaxError::InvalidTurtleSchema),
                }
            }
            "qtax:sourceState" => {
                if src.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                src = Some(parse_iso_obj(obj)?);
            }
            "qtax:residenceState" => {
                if dst.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                dst = Some(parse_iso_obj(obj)?);
            }
            "qtax:royaltyCapBasisPoints" => {
                if rwt.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                rwt = Some(parse_bps_obj(obj)?);
            }
            "qtax:indirectTaxB2cBasisPoints" => {
                if gst.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                gst = Some(parse_bps_obj(obj)?);
            }
            "qinst:treatyInForce" => {
                if treaty.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                treaty = match obj {
                    Tok::Word("true") => Some(true),
                    Tok::Word("false") => Some(false),
                    _ => return Err(TaxError::InvalidTurtleSchema),
                };
            }
            "qinst:authoritativeLegislationUri" => {
                if leg.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                let Tok::Iri(uri) = obj else { return Err(TaxError::InvalidTurtleSchema); };
                leg = Some(*blake3::hash(uri.as_bytes()).as_bytes());
            }
            "qtax:carfPosture" => {
                if posture.is_some() { return Err(TaxError::InvalidTurtleSchema); }
                posture = Some(match obj {
                    Tok::Word("qtax:NonTransferableProvenanceRecord") => CarfDcrrPosture::NonTransferableProvenanceRecord,
                    Tok::Word("qtax:ClosedLoopUtilityAllocation") => CarfDcrrPosture::ClosedLoopUtilityAllocation,
                    Tok::Word("qtax:ReportableSettlementExchangeEvent") => CarfDcrrPosture::ReportableSettlementExchangeEvent,
                    Tok::Word("qtax:RoutedUnderCrs") => CarfDcrrPosture::RoutedUnderCrs,
                    Tok::Word("qtax:PeerTransferNoRcasp") => CarfDcrrPosture::PeerTransferNoRcasp,
                    _ => {
                        let code = u8::try_from(parse_u64_obj(obj)?).map_err(|_| TaxError::IntegerOutOfRange)?;
                        CarfDcrrPosture::from_u8(code).ok_or(TaxError::InvalidTurtleSchema)?
                    }
                });
            }
            _ => return Err(TaxError::InvalidTurtleSchema),
        }

        match toks.get(idx).copied() {
            Some(Tok::Semi) => {
                idx += 1;
                if matches!(toks.get(idx), Some(Tok::Dot)) {
                    saw_end_dot = true;
                    idx += 1;
                }
            }
            Some(Tok::Dot) => {
                saw_end_dot = true;
                idx += 1;
            }
            _ => return Err(TaxError::InvalidTurtleSchema),
        }
    }

    if !saw_end_dot {
        return Err(TaxError::InvalidTurtleSchema);
    }

    Ok(ParsedInstrumentTurtle {
        source_iso3166: src.ok_or(TaxError::InvalidTurtleSchema)?,
        residence_iso3166: dst.ok_or(TaxError::InvalidTurtleSchema)?,
        royalty_cap_bps: rwt.ok_or(TaxError::InvalidTurtleSchema)?,
        gst_b2c_bps: gst.ok_or(TaxError::InvalidTurtleSchema)?,
        carf_posture: posture.ok_or(TaxError::InvalidTurtleSchema)?,
        treaty_in_force: treaty.unwrap_or(false),
        legislative_uri_digest: leg.ok_or(TaxError::InvalidTurtleSchema)?,
    })
}
