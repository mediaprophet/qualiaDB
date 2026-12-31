//! Bytecode execution engine.
//!
//! Runs a compiled `mini_parser` program against a `&[NQuin]` database
//! slice, writing every matching Quin into a caller-supplied output buffer.
//! No heap allocation is performed inside this module.
//!
//! # Return value
//! `execute_program` returns `Ok((match_count, vm_cycles))`:
//! - `match_count` — number of Quins written to `out[..match_count]`.
//! - `vm_cycles`   — total VM opcodes decoded across all Quin evaluations.
//!   The daemon exposes this as `X-Qualia-Compute-Cost`.
//!
//! For richer diagnostics use [`execute_program_with_stats`] which returns an
//! [`ExecutionStats`] breakdown distinguishing topological-pointer ops (MSB=1,
//! `did:q42` coordinates) from plain dictionary/lexicon hash ops (MSB=0).
//!
//! # Error contract
//! - `Err(VmError::OutputBufferFull)` — `out` was exhausted; return HTTP 413.
//! - `Err(VmError::InvalidProgram)`  — malformed bytecode.
//!
//! # MSB dispatch convention
//! Operand bit 63 encodes the evaluation path for every `MATCH_*` opcode:
//! - **MSB = 1** → operand is a `did:q42` topological pointer (physical byte-offset
//!   coordinate produced by [`crate::identifier::parse_did_q42`]).  The VM takes
//!   the *direct jump* path: the value is compared as a raw hardware address with
//!   no lexicon indirection.
//! - **MSB = 0** → operand is a plain FNV-1a dictionary hash.  The VM takes the
//!   *lexicon lookup* path: standard equality against the stored Quin field.

use crate::mini_parser::{
    OP_END, OP_EVAL_FORBID, OP_EVAL_OBLIGATE, OP_EVAL_PERMIT, OP_HALT_IF_FALSE, OP_HALT_VIOLATION,
    OP_MATCH_OBJECT, OP_MATCH_PREDICATE, OP_MATCH_SUBJECT,
};
use crate::NQuin;

const MSB: u64 = 1u64 << 63;

#[derive(Debug, PartialEq)]
pub enum VmError {
    /// The caller-supplied `out` buffer was filled before the full scan completed.
    OutputBufferFull,
    /// The bytecode stream contains an unrecognised opcode or a truncated operand.
    InvalidProgram,
    /// Execution halted due to a Sentinel Deontic Logic violation.
    HaltViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GuardianshipContext {
    pub principal_did: u64,
    pub guardian_did: Option<u64>,
}

/// Per-execution breakdown returned by [`execute_program_with_stats`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionStats {
    /// Number of Quins written to the output buffer.
    pub match_count: usize,
    /// Total VM opcodes decoded across all Quin evaluations.
    pub vm_cycles: u64,
    /// Match-opcode evaluations where the operand had MSB=1 (`did:q42` direct jump path).
    pub direct_jump_ops: u64,
    /// Match-opcode evaluations where the operand had MSB=0 (resolver/lexicon hash path).
    pub lexicon_lookup_ops: u64,
}

/// Execute `program` against every Quin in `db`, collecting matches into `out`.
///
/// Returns `Ok((match_count, vm_cycles))` on success.
/// For the full [`ExecutionStats`] breakdown use [`execute_program_with_stats`].
#[inline]
pub fn execute_program(
    program: &[u8],
    db: &[NQuin],
    out: &mut [NQuin],
    guardianship_context: Option<&GuardianshipContext>,
) -> Result<(usize, u64), VmError> {
    let s = execute_program_with_stats(program, db, out, guardianship_context)?;
    Ok((s.match_count, s.vm_cycles))
}

/// Maximum instructions cached in the stack-allocated pre-decoded bytecode array.
pub const MAX_COMPILED_OPS: usize = 16;

/// Pre-decoded bytecode instruction avoiding per-quin `u64::from_le_bytes` parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompiledOp {
    End,
    HaltIfFalse,
    MatchSubject(u64),
    MatchPredicate(u64),
    MatchObject(u64),
    EvalPermit,
    EvalObligate,
    EvalForbid,
    HaltViolation,
}

impl Default for CompiledOp {
    fn default() -> Self {
        Self::End
    }
}

/// Pre-decode `program` into a fixed `[CompiledOp; MAX_COMPILED_OPS]` buffer.
/// Returns `Ok(Some((ops, count)))` for valid programs up to 16 ops,
/// `Ok(None)` when the program is longer than 16 ops (raw interpreter handles it),
/// and `Err(VmError::InvalidProgram)` on malformed/truncated bytecode.
pub fn decode_program_fixed(
    program: &[u8],
) -> Result<Option<([CompiledOp; MAX_COMPILED_OPS], usize)>, VmError> {
    let mut ops = [CompiledOp::End; MAX_COMPILED_OPS];
    let mut count = 0usize;
    let mut ip = 0usize;
    while ip < program.len() {
        let op = match program[ip] {
            OP_END => {
                ip += 1;
                CompiledOp::End
            }
            OP_HALT_IF_FALSE => {
                ip += 1;
                CompiledOp::HaltIfFalse
            }
            opcode @ (OP_MATCH_SUBJECT | OP_MATCH_PREDICATE | OP_MATCH_OBJECT) => {
                if ip + 9 > program.len() {
                    return Err(VmError::InvalidProgram);
                }
                let bytes: [u8; 8] = program[ip + 1..ip + 9]
                    .try_into()
                    .map_err(|_| VmError::InvalidProgram)?;
                let operand = u64::from_le_bytes(bytes);
                ip += 9;
                match opcode {
                    OP_MATCH_SUBJECT => CompiledOp::MatchSubject(operand),
                    OP_MATCH_PREDICATE => CompiledOp::MatchPredicate(operand),
                    _ => CompiledOp::MatchObject(operand),
                }
            }
            OP_EVAL_PERMIT => {
                ip += 1;
                CompiledOp::EvalPermit
            }
            OP_EVAL_OBLIGATE => {
                ip += 1;
                CompiledOp::EvalObligate
            }
            OP_EVAL_FORBID => {
                ip += 1;
                CompiledOp::EvalForbid
            }
            OP_HALT_VIOLATION => {
                ip += 1;
                CompiledOp::HaltViolation
            }
            _ => return Err(VmError::InvalidProgram),
        };
        if count >= MAX_COMPILED_OPS {
            return Ok(None);
        }
        ops[count] = op;
        count += 1;
        if op == CompiledOp::End {
            break;
        }
    }
    Ok(Some((ops, count)))
}

/// Borrowed Structure-of-Arrays (SoA) columnar view over canonical 48-byte [`NQuin`] fields
/// for cache-efficient, SIMD-friendly s/p/o scanning without changing the 48-byte ABI.
#[derive(Debug, Clone, Copy)]
pub struct NQuinSoaView<'a> {
    pub subjects: &'a [u64],
    pub predicates: &'a [u64],
    pub objects: &'a [u64],
    pub contexts: &'a [u64],
    pub metadata: &'a [u64],
    pub parity: &'a [u64],
}

impl<'a> NQuinSoaView<'a> {
    #[inline]
    pub fn len(&self) -> usize {
        self.subjects.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.subjects.is_empty()
    }

    #[inline]
    pub fn is_aligned(&self) -> bool {
        let n = self.subjects.len();
        self.predicates.len() == n
            && self.objects.len() == n
            && self.contexts.len() == n
            && self.metadata.len() == n
            && self.parity.len() == n
    }

    #[inline]
    pub fn reconstruct(&self, idx: usize) -> NQuin {
        NQuin {
            subject: self.subjects[idx],
            predicate: self.predicates[idx],
            object: self.objects[idx],
            context: self.contexts[idx],
            metadata: self.metadata[idx],
            parity: self.parity[idx],
        }
    }
}

/// Execute `program` against a columnar [`NQuinSoaView`], writing matching canonical
/// 48-byte `NQuin` records into `out`.
pub fn execute_program_soa(
    program: &[u8],
    view: NQuinSoaView<'_>,
    out: &mut [NQuin],
) -> Result<(usize, u64), VmError> {
    if !view.is_aligned() {
        return Err(VmError::InvalidProgram);
    }
    let Some((ops, op_len)) = decode_program_fixed(program)? else {
        // Fallback for programs exceeding MAX_COMPILED_OPS.
        let mut match_count = 0usize;
        let mut cycles = 0u64;
        for i in 0..view.len() {
            let q = view.reconstruct(i);
            let mut single = [NQuin::default(); 1];
            let (m, c) = execute_program(program, &[q], &mut single, None)?;
            cycles += c;
            if m == 1 {
                if match_count >= out.len() {
                    return Err(VmError::OutputBufferFull);
                }
                out[match_count] = q;
                match_count += 1;
            }
        }
        return Ok((match_count, cycles));
    };

    let mut match_count = 0usize;
    let mut cycles = 0u64;
    'row: for i in 0..view.len() {
        let mut condition = true;
        for &op in &ops[..op_len] {
            cycles += 1;
            match op {
                CompiledOp::End => {
                    if condition {
                        if match_count >= out.len() {
                            return Err(VmError::OutputBufferFull);
                        }
                        out[match_count] = view.reconstruct(i);
                        match_count += 1;
                    }
                    continue 'row;
                }
                CompiledOp::HaltIfFalse => {
                    if !condition {
                        continue 'row;
                    }
                }
                CompiledOp::MatchSubject(operand) => condition = view.subjects[i] == operand,
                CompiledOp::MatchPredicate(operand) => condition = view.predicates[i] == operand,
                CompiledOp::MatchObject(operand) => condition = view.objects[i] == operand,
                CompiledOp::EvalPermit | CompiledOp::EvalObligate | CompiledOp::EvalForbid => {}
                CompiledOp::HaltViolation => return Err(VmError::HaltViolation),
            }
        }
    }
    Ok((match_count, cycles))
}

/// Execute `program` against every Quin in `db`, returning full [`ExecutionStats`].
/// Pre-decodes up to 16 ops into `[CompiledOp; MAX_COMPILED_OPS]` outside the hot loop.
pub fn execute_program_with_stats(
    program: &[u8],
    db: &[NQuin],
    out: &mut [NQuin],
    guardianship_context: Option<&GuardianshipContext>,
) -> Result<ExecutionStats, VmError> {
    let mut stats = ExecutionStats::default();
    if let Some((ops, op_len)) = decode_program_fixed(program)? {
        'quin_loop: for &quin in db {
            let mut condition = true;
            for &op in &ops[..op_len] {
                stats.vm_cycles += 1;
                match op {
                    CompiledOp::End => {
                        if condition {
                            if stats.match_count >= out.len() {
                                return Err(VmError::OutputBufferFull);
                            }
                            out[stats.match_count] = quin;
                            stats.match_count += 1;
                        }
                        continue 'quin_loop;
                    }
                    CompiledOp::HaltIfFalse => {
                        if !condition {
                            continue 'quin_loop;
                        }
                    }
                    CompiledOp::MatchSubject(operand)
                    | CompiledOp::MatchPredicate(operand)
                    | CompiledOp::MatchObject(operand) => {
                        let field = match op {
                            CompiledOp::MatchSubject(_) => quin.subject,
                            CompiledOp::MatchPredicate(_) => quin.predicate,
                            _ => quin.object,
                        };
                        if operand & MSB != 0 {
                            stats.direct_jump_ops += 1;
                        } else {
                            stats.lexicon_lookup_ops += 1;
                        }
                        condition = field == operand;
                    }
                    CompiledOp::EvalPermit => {
                        if let Some(ctx) = guardianship_context {
                            if ctx.guardian_did.is_none() && quin.subject == ctx.principal_did {
                                let _ =
                                    crate::wal::log_adversarial_conduct(&quin, 1, stats.vm_cycles);
                                return Err(VmError::HaltViolation);
                            }
                        }
                    }
                    CompiledOp::EvalObligate => {}
                    CompiledOp::EvalForbid => {
                        if let Some(ctx) = guardianship_context {
                            if quin.subject == ctx.principal_did {
                                let _ =
                                    crate::wal::log_adversarial_conduct(&quin, 2, stats.vm_cycles);
                                return Err(VmError::HaltViolation);
                            }
                        }
                    }
                    CompiledOp::HaltViolation => {
                        let _ = crate::wal::log_adversarial_conduct(&quin, 3, stats.vm_cycles);
                        return Err(VmError::HaltViolation);
                    }
                }
            }
        }
        return Ok(stats);
    }

    // Raw interpreter fallback for programs longer than MAX_COMPILED_OPS.
    'quin_loop: for &quin in db {
        let mut ip = 0usize;
        let mut condition = true;
        while ip < program.len() {
            match program[ip] {
                OP_END => {
                    stats.vm_cycles += 1;
                    if condition {
                        if stats.match_count >= out.len() {
                            return Err(VmError::OutputBufferFull);
                        }
                        out[stats.match_count] = quin;
                        stats.match_count += 1;
                    }
                    continue 'quin_loop;
                }
                OP_HALT_IF_FALSE => {
                    stats.vm_cycles += 1;
                    if !condition {
                        continue 'quin_loop;
                    }
                    ip += 1;
                }
                opcode @ (OP_MATCH_SUBJECT | OP_MATCH_PREDICATE | OP_MATCH_OBJECT) => {
                    stats.vm_cycles += 1;
                    if ip + 9 > program.len() {
                        return Err(VmError::InvalidProgram);
                    }
                    let hash_bytes: [u8; 8] = program[ip + 1..ip + 9]
                        .try_into()
                        .map_err(|_| VmError::InvalidProgram)?;
                    let operand = u64::from_le_bytes(hash_bytes);
                    let field = match opcode {
                        OP_MATCH_SUBJECT => quin.subject,
                        OP_MATCH_PREDICATE => quin.predicate,
                        _ => quin.object,
                    };
                    if operand & MSB != 0 {
                        stats.direct_jump_ops += 1;
                    } else {
                        stats.lexicon_lookup_ops += 1;
                    }
                    condition = field == operand;
                    ip += 9;
                }
                OP_EVAL_PERMIT => {
                    stats.vm_cycles += 1;
                    if let Some(ctx) = guardianship_context {
                        if ctx.guardian_did.is_none() && quin.subject == ctx.principal_did {
                            let _ = crate::wal::log_adversarial_conduct(&quin, 1, stats.vm_cycles);
                            return Err(VmError::HaltViolation);
                        }
                    }
                    ip += 1;
                }
                OP_EVAL_OBLIGATE => {
                    stats.vm_cycles += 1;
                    ip += 1;
                }
                OP_EVAL_FORBID => {
                    stats.vm_cycles += 1;
                    if let Some(ctx) = guardianship_context {
                        if quin.subject == ctx.principal_did {
                            let _ = crate::wal::log_adversarial_conduct(&quin, 2, stats.vm_cycles);
                            return Err(VmError::HaltViolation);
                        }
                    }
                    ip += 1;
                }
                OP_HALT_VIOLATION => {
                    stats.vm_cycles += 1;
                    let _ = crate::wal::log_adversarial_conduct(&quin, 3, stats.vm_cycles);
                    return Err(VmError::HaltViolation);
                }
                _ => return Err(VmError::InvalidProgram),
            }
        }
    }

    Ok(stats)
}

// ---------------------------------------------------------------------------
// SIMD vectorized execution branch (wasm32 + wasm_simd feature only)
// ---------------------------------------------------------------------------

/// SIMD-vectorized execution of `program` against `db` using pre-decoded ops and
/// live `v128` lane comparisons (no dead loads).
#[cfg(all(target_arch = "wasm32", feature = "wasm_simd"))]
pub fn execute_program_simd(
    program: &[u8],
    db: &[NQuin],
    out: &mut [NQuin],
) -> Result<(usize, u64), VmError> {
    use core::arch::wasm32::*;
    use core::mem::size_of;

    const _: () = assert!(
        size_of::<NQuin>() == 3 * 16,
        "NQuin must be 48 bytes (3 × 16-byte SIMD registers) for perfect alignment"
    );

    let Some((ops, op_len)) = decode_program_fixed(program)? else {
        return execute_program(program, db, out, None);
    };

    let mut match_count: usize = 0;
    let mut cycles: u64 = 0;

    'quin_loop: for &quin in db {
        // Load lanes actually referenced by the program into live v128 registers.
        let quin_ptr = &quin as *const NQuin as *const v128;
        let reg_a = unsafe { v128_load(quin_ptr.add(0)) }; // lane 0 = subject, lane 1 = predicate
        let reg_b = unsafe { v128_load(quin_ptr.add(1)) }; // lane 0 = object,  lane 1 = context
        let mut condition = true;

        for &op in &ops[..op_len] {
            cycles += 1;
            match op {
                CompiledOp::End => {
                    if condition {
                        if match_count >= out.len() {
                            return Err(VmError::OutputBufferFull);
                        }
                        out[match_count] = quin;
                        match_count += 1;
                    }
                    continue 'quin_loop;
                }
                CompiledOp::HaltIfFalse => {
                    if !condition {
                        continue 'quin_loop;
                    }
                }
                CompiledOp::MatchSubject(operand) => {
                    condition = u64x2_extract_lane::<0>(u64x2_eq(reg_a, u64x2_splat(operand))) != 0;
                }
                CompiledOp::MatchPredicate(operand) => {
                    condition = u64x2_extract_lane::<1>(u64x2_eq(reg_a, u64x2_splat(operand))) != 0;
                }
                CompiledOp::MatchObject(operand) => {
                    condition = u64x2_extract_lane::<0>(u64x2_eq(reg_b, u64x2_splat(operand))) != 0;
                }
                _ => return Err(VmError::InvalidProgram),
            }
        }
    }

    Ok((match_count, cycles))
}

/// Scalar fallback used on non-wasm32 targets or when `wasm_simd` is not enabled.
#[cfg(not(all(target_arch = "wasm32", feature = "wasm_simd")))]
#[inline]
pub fn execute_program_simd(
    program: &[u8],
    db: &[NQuin],
    out: &mut [NQuin],
) -> Result<(usize, u64), VmError> {
    execute_program(program, db, out, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mini_parser::compile_ntriples_to_bytecode;

    fn make_quin(s: &str, p: &str, o: &str) -> NQuin {
        crate::q_turtle!(s, p, o)
    }

    #[test]
    fn full_match() {
        let db = [
            make_quin("Alice", "knows", "Bob"),
            make_quin("Alice", "knows", "Carol"),
        ];
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"<Alice> <knows> <Bob>", &mut prog).unwrap();

        let mut out = [NQuin::default(); 10];
        let (n, _cycles) = execute_program(&prog, &db, &mut out, None).unwrap();
        assert_eq!(n, 1);
        assert_eq!(out[0], db[0]);
    }

    #[test]
    fn soa_view_and_predecoded_ops_match_aos_execution() {
        let db = [
            make_quin("Alice", "knows", "Bob"),
            make_quin("Alice", "likes", "Bob"),
            make_quin("Carol", "knows", "Bob"),
        ];
        let subjects: Vec<u64> = db.iter().map(|q| q.subject).collect();
        let predicates: Vec<u64> = db.iter().map(|q| q.predicate).collect();
        let objects: Vec<u64> = db.iter().map(|q| q.object).collect();
        let contexts: Vec<u64> = db.iter().map(|q| q.context).collect();
        let metadata: Vec<u64> = db.iter().map(|q| q.metadata).collect();
        let parity: Vec<u64> = db.iter().map(|q| q.parity).collect();
        let view = NQuinSoaView {
            subjects: &subjects,
            predicates: &predicates,
            objects: &objects,
            contexts: &contexts,
            metadata: &metadata,
            parity: &parity,
        };

        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"?who <knows> <Bob>", &mut prog).unwrap();
        let decoded = decode_program_fixed(&prog).unwrap();
        assert!(decoded.is_some());

        let mut out_aos = [NQuin::default(); 10];
        let mut out_soa = [NQuin::default(); 10];
        let (n_aos, c_aos) = execute_program(&prog, &db, &mut out_aos, None).unwrap();
        let (n_soa, c_soa) = execute_program_soa(&prog, view, &mut out_soa).unwrap();
        assert_eq!(n_soa, n_aos);
        assert_eq!(c_soa, c_aos);
        assert_eq!(&out_soa[..n_soa], &out_aos[..n_aos]);
    }

    #[test]
    fn wildcard_predicate_matches_multiple() {
        let db = [
            make_quin("Alice", "knows", "Bob"),
            make_quin("Alice", "likes", "Bob"),
            make_quin("Carol", "knows", "Bob"),
        ];
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"?who <knows> <Bob>", &mut prog).unwrap();

        let mut out = [NQuin::default(); 10];
        let (n, _cycles) = execute_program(&prog, &db, &mut out, None).unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn output_buffer_full_returns_error() {
        let db = [make_quin("A", "p", "B"), make_quin("C", "p", "D")];
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"?s ?p ?o", &mut prog).unwrap();

        let mut out = [NQuin::default(); 1]; // too small
        assert_eq!(
            execute_program(&prog, &db, &mut out, None),
            Err(VmError::OutputBufferFull)
        );
    }

    #[test]
    fn empty_db_returns_zero_matches_and_zero_cycles() {
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"<Alice> <knows> <Bob>", &mut prog).unwrap();
        let mut out = [NQuin::default(); 10];
        let (n, cycles) = execute_program(&prog, &[], &mut out, None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(cycles, 0, "no cycles should be burned on an empty database");
    }

    #[test]
    fn cycle_count_is_positive_for_non_empty_db() {
        let db = [make_quin("Alice", "knows", "Bob")];
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"<Alice> <knows> <Bob>", &mut prog).unwrap();
        let mut out = [NQuin::default(); 10];
        let (n, cycles) = execute_program(&prog, &db, &mut out, None).unwrap();
        assert_eq!(n, 1);
        assert!(
            cycles > 0,
            "VM must report non-zero cycles for a non-empty database"
        );
    }

    #[test]
    fn cycle_count_scales_with_db_size() {
        let q = make_quin("Alice", "knows", "Bob");
        let db1 = [q];
        let db2 = [q, q];
        let mut prog = [0u8; 1024];
        compile_ntriples_to_bytecode(b"<Alice> <knows> <Bob>", &mut prog).unwrap();
        let mut out = [NQuin::default(); 10];

        let (_, c1) = execute_program(&prog, &db1, &mut out, None).unwrap();
        let (_, c2) = execute_program(&prog, &db2, &mut out, None).unwrap();
        assert_eq!(
            c2,
            c1 * 2,
            "cycle count must scale linearly with matching db rows"
        );
    }
}
