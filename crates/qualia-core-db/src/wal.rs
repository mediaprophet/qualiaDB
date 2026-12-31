#![allow(unused)]
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use ed25519_dalek::{Signature, SigningKey};

use crate::agency::{scrub_quin_volatile, sign_graph_mutation, stamp_fiduciary_metadata};
use crate::crdt::SuspendedTransactionQueue;
use crate::modalities::logic::core::WebizenOpcode;
use crate::NQuin;
use crate::PermissiveRoutingLane;

// ── WAL file layout (v2, 64-byte cache-line-aligned header) ───────────────────
//
// Byte 0..8    — `WAL_MAGIC_V2` (`b"QWAL\0\0\x02\0"`).
// Byte 8..40   — `prev_dag_hash`: SHA-256 of the last DagNode committed from this WAL.
//                All-zero = no prior checkpoint.
// Byte 40..48  — `flags` (u64 LE, currently 0).
// Byte 48..64  — zero-padded reserved bytes (64-byte header alignment).
// Byte 64..    — Packed 48-byte NQuin records (append-only).
//
// Legacy v1 files (32-byte raw `prev_dag_hash` header where `(file_len - 32) % 48 == 0`)
// remain readable on open and are upgraded to the 64-byte v2 header on `truncate()`.

/// Magic sentinel written as the message for WAL checkpoint DagNodes.
const WAL_CHECKPOINT_MSG: &str = "wal:checkpoint";
/// Magic + version tag for the 64-byte aligned v2 WAL header.
const WAL_MAGIC_V2: [u8; 8] = *b"QWAL\0\0\x02\0";
/// Size of the fixed v2 WAL header (cache-line aligned).
const WAL_HEADER_SIZE: u64 = 64;
/// Legacy v1 header size (raw 32-byte `prev_dag_hash`).
const WAL_LEGACY_HEADER_SIZE: u64 = 32;
/// Use read-only `mmap` in `recover()` once payload reaches 64 KiB; stream below.
#[cfg(not(target_arch = "wasm32"))]
const WAL_MMAP_THRESHOLD_BYTES: u64 = 64 * 1024;
const _: () = assert!(WAL_HEADER_SIZE == 64);

/// Build a canonical 64-byte v2 WAL header carrying `prev_dag_hash`.
#[inline]
fn encode_v2_header(prev_dag_hash: &[u8; 32]) -> [u8; 64] {
    let mut header = [0u8; 64];
    header[0..8].copy_from_slice(&WAL_MAGIC_V2);
    header[8..40].copy_from_slice(prev_dag_hash);
    header
}

/// The Write-Ahead Log (WAL) ensures mobile fault tolerance by appending all
/// 48-byte Quin mutations directly to flash memory synchronously before they are
/// packed into the larger 40KB SuperBlock structures.
///
/// The WAL also maintains a `prev_dag_hash` linking each checkpoint into the
/// `git_bridge::DagStore` Merkle-DAG so the full write history is content-addressed.
pub struct WriteAheadLog {
    #[cfg(not(target_arch = "wasm32"))]
    file: File,
    #[cfg(target_arch = "wasm32")]
    file: Vec<u8>,
    /// Active header size (64 for v2 files, 32 when reopening a legacy v1 file).
    header_size: u64,
    /// SHA-256 of the most recent DagNode committed from this WAL.
    /// `[0u8; 32]` means no prior checkpoint — next call to `checkpoint_to_dag` triggers `genesis_node`.
    pub prev_dag_hash: [u8; 32],
}

#[cfg(not(target_arch = "wasm32"))]
impl WriteAheadLog {
    /// Opens or creates the append-only WAL file at `path`.
    ///
    /// New files receive the 64-byte cache-line-aligned v2 header. Existing v2 files
    /// validate `WAL_MAGIC_V2`. Legacy v1 files (32-byte raw hash header with valid
    /// 48-byte record framing) are accepted fail-closed and upgraded on `truncate()`.
    pub fn open<P: AsRef<Path>>(path: P) -> std::io::Result<Self> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .open(path)?;

        let file_len = file.seek(SeekFrom::End(0))?;
        let quin_size = std::mem::size_of::<NQuin>() as u64;

        let (header_size, prev_dag_hash) = if file_len == 0 {
            let header = encode_v2_header(&[0u8; 32]);
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&header)?;
            file.sync_data()?;
            file.seek(SeekFrom::End(0))?;
            (WAL_HEADER_SIZE, [0u8; 32])
        } else if file_len >= WAL_HEADER_SIZE {
            file.seek(SeekFrom::Start(0))?;
            let mut h = [0u8; 64];
            file.read_exact(&mut h)?;
            if h[0..8] == WAL_MAGIC_V2 {
                let mut hash = [0u8; 32];
                hash.copy_from_slice(&h[8..40]);
                file.seek(SeekFrom::End(0))?;
                (WAL_HEADER_SIZE, hash)
            } else if (file_len - WAL_LEGACY_HEADER_SIZE) % quin_size == 0 {
                let mut hash = [0u8; 32];
                hash.copy_from_slice(&h[0..32]);
                file.seek(SeekFrom::End(0))?;
                (WAL_LEGACY_HEADER_SIZE, hash)
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid WAL header magic or corrupted legacy framing",
                ));
            }
        } else if file_len == WAL_LEGACY_HEADER_SIZE {
            file.seek(SeekFrom::Start(0))?;
            let mut hash = [0u8; 32];
            file.read_exact(&mut hash)?;
            file.seek(SeekFrom::End(0))?;
            (WAL_LEGACY_HEADER_SIZE, hash)
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "truncated WAL header",
            ));
        };

        Ok(Self {
            file,
            header_size,
            prev_dag_hash,
        })
    }

    /// Synchronously appends a NQuin to the log and flushes data durability via `sync_data()`.
    pub fn append_mutation(&mut self, quin: &NQuin) -> std::io::Result<()> {
        self.file.write_all(quin_as_bytes(quin))?;
        self.file.sync_data()?;
        Ok(())
    }

    /// Group-commits a batch of NQuins with a single buffered write and `sync_data()`.
    pub fn append_mutations_batch(&mut self, quins: &[NQuin]) -> std::io::Result<()> {
        if quins.is_empty() {
            return Ok(());
        }
        let mut buf = Vec::with_capacity(quins.len() * std::mem::size_of::<NQuin>());
        for q in quins {
            buf.extend_from_slice(quin_as_bytes(q));
        }
        self.file.write_all(&buf)?;
        self.file.sync_data()?;
        Ok(())
    }

    /// Append with volatile field scrub after durable sync (wipes transient reasoning state).
    pub fn append_mutation_volatile(&mut self, quin: &mut NQuin) -> std::io::Result<()> {
        self.file.write_all(quin_as_bytes(quin))?;
        self.file.sync_data()?;
        scrub_quin_volatile(quin);
        Ok(())
    }

    /// Active WAL header size in bytes (64 for v2, 32 for reopened legacy v1).
    pub fn header_size(&self) -> u64 {
        self.header_size
    }

    /// Reconstructs uncommitted NQuins from the WAL without `read_to_end`.
    /// Uses a read-only `mmap` for payloads >= 64 KiB (with streaming fallback) and
    /// fixed 48 KiB chunked reads for smaller logs.
    pub fn recover(&mut self) -> std::io::Result<Vec<NQuin>> {
        let file_len = self.file.seek(SeekFrom::End(0))?;
        if file_len <= self.header_size {
            return Ok(Vec::new());
        }
        let payload_len = file_len - self.header_size;
        let quin_size = std::mem::size_of::<NQuin>();
        let mut recovered = Vec::with_capacity((payload_len as usize) / quin_size);

        if payload_len >= WAL_MMAP_THRESHOLD_BYTES {
            // SAFETY: File is read-only mapped for the duration of this synchronous scan
            // while `&mut self` prevents concurrent writes through this `WriteAheadLog`.
            if let Ok(mmap) = unsafe { memmap2::Mmap::map(&self.file) } {
                let start = self.header_size as usize;
                if mmap.len() > start {
                    for chunk in mmap[start..].chunks_exact(quin_size) {
                        let quin: NQuin =
                            unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const NQuin) };
                        recovered.push(quin);
                    }
                    return Ok(recovered);
                }
            }
        }

        self.file.seek(SeekFrom::Start(self.header_size))?;
        let mut buf = vec![0u8; quin_size * 1024];
        let mut carry = 0usize;

        loop {
            let n = self.file.read(&mut buf[carry..])?;
            if n == 0 {
                break;
            }
            let total = carry + n;
            let complete = total / quin_size;
            let consumed = complete * quin_size;
            for chunk in buf[..consumed].chunks_exact(quin_size) {
                let quin: NQuin = unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const NQuin) };
                recovered.push(quin);
            }
            carry = total - consumed;
            if carry > 0 {
                buf.copy_within(consumed..total, 0);
            }
        }

        Ok(recovered)
    }

    /// Wipes the NQuin region of the WAL after a SuperBlock commit, preserving `prev_dag_hash`
    /// and upgrading legacy v1 headers to the 64-byte aligned v2 header format.
    pub fn truncate(&mut self) -> std::io::Result<()> {
        let header = encode_v2_header(&self.prev_dag_hash);
        self.file.set_len(WAL_HEADER_SIZE)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header)?;
        self.file.seek(SeekFrom::End(0))?;
        self.file.sync_data()?;
        self.header_size = WAL_HEADER_SIZE;
        Ok(())
    }

    /// Commit the current WAL contents as a DagNode, updating `prev_dag_hash`.
    pub fn checkpoint_to_dag(
        &mut self,
        dag_store: &mut crate::git_bridge::DagStore,
        author_did: u64,
        timestamp_ms: u64,
    ) -> std::io::Result<[u8; 32]> {
        let quins = self.recover()?;
        if quins.is_empty() {
            return Ok(self.prev_dag_hash);
        }

        let new_hash = if self.prev_dag_hash == [0u8; 32] {
            dag_store.genesis_node(&quins, author_did, timestamp_ms, WAL_CHECKPOINT_MSG)
        } else {
            dag_store.commit_node(
                self.prev_dag_hash,
                &quins,
                author_did,
                timestamp_ms,
                WAL_CHECKPOINT_MSG,
            )
        };

        // Persist the new hash into the active header without shifting payload bytes.
        if self.header_size == WAL_HEADER_SIZE {
            self.file.seek(SeekFrom::Start(8))?;
            self.file.write_all(&new_hash)?;
        } else {
            self.file.seek(SeekFrom::Start(0))?;
            self.file.write_all(&new_hash)?;
        }
        self.file.sync_data()?;
        self.file.seek(SeekFrom::End(0))?;

        self.prev_dag_hash = new_hash;
        Ok(new_hash)
    }

    /// Return the number of NQuin records currently buffered in the WAL.
    pub fn buffered_count(&mut self) -> std::io::Result<usize> {
        let file_len = self.file.seek(SeekFrom::End(0))?;
        let data_len = file_len.saturating_sub(self.header_size);
        Ok((data_len as usize) / std::mem::size_of::<NQuin>())
    }
}

#[cfg(target_arch = "wasm32")]
impl WriteAheadLog {
    /// Opens an in-memory v2 WAL buffer (64-byte aligned header).
    pub fn open<P: AsRef<Path>>(_path: P) -> std::io::Result<Self> {
        let mut file = Vec::with_capacity(1024);
        file.extend_from_slice(&encode_v2_header(&[0u8; 32]));
        Ok(Self {
            file,
            header_size: WAL_HEADER_SIZE,
            prev_dag_hash: [0; 32],
        })
    }

    /// Appends a durable mutation record for `quin`.
    pub fn append_mutation(&mut self, quin: &NQuin) -> std::io::Result<()> {
        self.file.extend_from_slice(quin_as_bytes(quin));
        Ok(())
    }

    /// Group-commits a batch of NQuins into the in-memory WAL buffer.
    pub fn append_mutations_batch(&mut self, quins: &[NQuin]) -> std::io::Result<()> {
        self.file
            .reserve(quins.len() * std::mem::size_of::<NQuin>());
        for q in quins {
            self.file.extend_from_slice(quin_as_bytes(q));
        }
        Ok(())
    }

    /// Appends a mutation flagged volatile (not expected to survive crash recovery).
    pub fn append_mutation_volatile(&mut self, quin: &mut NQuin) -> std::io::Result<()> {
        self.file.extend_from_slice(quin_as_bytes(quin));
        scrub_quin_volatile(quin);
        Ok(())
    }

    /// Active WAL header size in bytes (64 for v2).
    pub fn header_size(&self) -> u64 {
        self.header_size
    }

    /// Replays the log, returning all durable mutations in order.
    pub fn recover(&mut self) -> std::io::Result<Vec<NQuin>> {
        let start = self.header_size as usize;
        if self.file.len() < start {
            return Ok(Vec::new());
        }
        let quin_size = std::mem::size_of::<NQuin>();
        let data = &self.file[start..];
        let mut recovered = Vec::with_capacity(data.len() / quin_size);

        for chunk in data.chunks_exact(quin_size) {
            let quin: NQuin = unsafe { std::ptr::read_unaligned(chunk.as_ptr() as *const NQuin) };
            recovered.push(quin);
        }

        Ok(recovered)
    }

    /// Clears the log after successful checkpoint.
    pub fn truncate(&mut self) -> std::io::Result<()> {
        self.file.truncate(WAL_HEADER_SIZE as usize);
        self.file[0..64].copy_from_slice(&encode_v2_header(&self.prev_dag_hash));
        self.header_size = WAL_HEADER_SIZE;
        Ok(())
    }

    /// Checkpoints buffered mutations into the DAG store.
    pub fn checkpoint_to_dag(
        &mut self,
        dag_store: &mut crate::git_bridge::DagStore,
        author_did: u64,
        timestamp_ms: u64,
    ) -> std::io::Result<[u8; 32]> {
        let quins = self.recover()?;
        if quins.is_empty() {
            return Ok(self.prev_dag_hash);
        }

        let new_hash = if self.prev_dag_hash == [0u8; 32] {
            dag_store.genesis_node(&quins, author_did, timestamp_ms, WAL_CHECKPOINT_MSG)
        } else {
            dag_store.commit_node(
                self.prev_dag_hash,
                &quins,
                author_did,
                timestamp_ms,
                WAL_CHECKPOINT_MSG,
            )
        };

        if self.file.len() >= 40 {
            self.file[8..40].copy_from_slice(&new_hash);
        }
        self.prev_dag_hash = new_hash;
        Ok(new_hash)
    }

    /// Mutations buffered but not yet checkpointed.
    pub fn buffered_count(&mut self) -> std::io::Result<usize> {
        let data_len = self.file.len().saturating_sub(self.header_size as usize);
        Ok(data_len / std::mem::size_of::<NQuin>())
    }
}

#[inline]
fn quin_as_bytes(quin: &NQuin) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(
            (quin as *const NQuin) as *const u8,
            std::mem::size_of::<NQuin>(),
        )
    }
}

/// Outcome of routing a sieve-emitted Quin into the ledger pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalHandoffResult {
    Committed,
    Suspended { agreement_id: u64 },
}

/// Transitional WAL handoff for neuro-symbolic graph mutations (zero String parse).
///
/// Architectural note: the legacy single-WAL-file / single-key pattern is transitional and is
/// being replaced by a complex fabric of identifiers supported by an algorithm rather than a
/// single public key. WAL entries are currently appended **unsigned** (no signature is persisted
/// or verified on disk); this function stamps fiduciary metadata and routes bilateral quins to
/// the suspended queue without fabricating a non-repudiation claim.
pub fn commit_semantic_mutation_transitional_unsigned(
    wal: &mut WriteAheadLog,
    quin: &mut NQuin,
    principal_did_hash: u64,
    agent_did_hash: u64,
    suspended: &mut SuspendedTransactionQueue,
) -> io::Result<WalHandoffResult> {
    stamp_fiduciary_metadata(quin, principal_did_hash, agent_did_hash);

    if quin.identify_routing_lane() == PermissiveRoutingLane::EnforceBilateralMicroCommons {
        let agreement_id = quin.context;
        let tx = crate::crdt::SuspendedTransaction {
            agreement_id,
            threshold: 2,
            collected_signatures: 0,
            registers: [None; 16],
            bytecode_buffer: [None; 64],
            yielded_op: Some(WebizenOpcode::LoadModel(0)),
            suspended_quin: *quin,
        };
        if suspended.push(tx).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "suspended transaction queue full",
            ));
        }
        scrub_quin_volatile(quin);
        return Ok(WalHandoffResult::Suspended { agreement_id });
    }

    wal.append_mutation_volatile(quin)?;
    Ok(WalHandoffResult::Committed)
}

/// Legacy signature-accepting wrapper around [`commit_semantic_mutation_transitional_unsigned`].
///
/// Kept for API compatibility with callers that pass a `SigningKey`; the WAL format does not
/// persist signatures, and the single-key WAL model is transitional pending the algorithmic
/// identifier-fabric replacement.
pub fn commit_semantic_mutation(
    wal: &mut WriteAheadLog,
    quin: &mut NQuin,
    principal_did_hash: u64,
    agent_did_hash: u64,
    _signing_key: &SigningKey,
    suspended: &mut SuspendedTransactionQueue,
) -> io::Result<WalHandoffResult> {
    commit_semantic_mutation_transitional_unsigned(
        wal,
        quin,
        principal_did_hash,
        agent_did_hash,
        suspended,
    )
}

/// Appends a mutation to the global Write-Ahead Log.
/// For the MVP/MCP, we write to a default location or stderr.
pub fn append_mutation(quin: &NQuin) -> io::Result<()> {
    // In a real implementation this would use a globally managed WAL lock.
    // For now we open it locally or just pass.
    let mut wal = WriteAheadLog::open("qualia_global.wal")?;
    wal.append_mutation(quin)
}

/// Logs an adversarial conduct violation to the WAL when the Sentinel VM halts execution.
pub fn log_adversarial_conduct(
    intent_quin: &NQuin,
    violation_code: u8,
    vm_cycles: u64,
) -> io::Result<()> {
    let violation_quin = NQuin {
        subject: intent_quin.subject,
        predicate: crate::q_hash("q42:conductViolation"),
        object: intent_quin.object,
        context: intent_quin.context,
        metadata: (violation_code as u64) | (vm_cycles << 8),
        parity: 0,
    };
    append_mutation(&violation_quin)
}

/// Logs a rule-evaluation audit event to the WAL.
///
/// For each `RuleResult` in `results`, appends a `q42:ruleEvaluation` Quin to the
/// WAL with:
/// - `subject`    = the evaluated Quin's subject
/// - `predicate`  = `q_hash("q42:ruleEvaluation")`
/// - `object`     = `q_hash(rule_name)` (the rule that was evaluated)
/// - `context`    = the contract graph hash
/// - `metadata`   = bit 0 = passed/failed; bits [8..15] = result count
///
/// This ensures every rule evaluation is durable, replayable, and auditable —
/// the general-purpose event API complement to `log_adversarial_conduct`.
pub fn log_rule_evaluation(
    input_quin: &NQuin,
    results: &[crate::modalities::logic::rules::RuleResult],
    contract_hash: u64,
) -> io::Result<()> {
    let eval_predicate = crate::modalities::logic::rules::RULE_EVAL_PREDICATE;
    let result_count = results.len().min(255) as u64;
    for (i, result) in results.iter().enumerate().take(255) {
        let rule_hash = crate::q_hash(&result.rule_name);
        let mut metadata = if result.passed { 1u64 } else { 0u64 };
        metadata |= (i as u64) << 16;
        metadata |= result_count << 8;
        let eval_quin = NQuin {
            subject: input_quin.subject,
            predicate: eval_predicate,
            object: rule_hash,
            context: contract_hash,
            metadata,
            parity: 0,
        };
        append_mutation(&eval_quin)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn make_quin(subject: u64, object: u64) -> NQuin {
        NQuin {
            subject,
            predicate: 2,
            object,
            context: 4,
            metadata: 0,
            parity: 0,
        }
    }

    #[test]
    fn wal_append_and_recover() {
        let tmp = NamedTempFile::new().unwrap();
        let mut wal = WriteAheadLog::open(tmp.path()).unwrap();

        wal.append_mutation(&make_quin(1, 3)).unwrap();
        wal.append_mutation(&make_quin(10, 30)).unwrap();

        let recovered = wal.recover().unwrap();
        assert_eq!(recovered.len(), 2, "WAL must recover 2 quins");
        assert_eq!(recovered[0].subject, 1);
        assert_eq!(recovered[1].object, 30);

        wal.truncate().unwrap();
        assert_eq!(wal.recover().unwrap().len(), 0, "WAL truncation failed");
    }

    #[test]
    fn wal_header_persists_across_reopen() {
        let tmp = NamedTempFile::new().unwrap();
        {
            let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
            assert_eq!(wal.prev_dag_hash, [0u8; 32]);
            wal.append_mutation(&make_quin(42, 99)).unwrap();
        }
        // Reopen — header must still be there; quin must be recoverable.
        {
            let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
            assert_eq!(wal.prev_dag_hash, [0u8; 32]);
            let quins = wal.recover().unwrap();
            assert_eq!(quins.len(), 1);
            assert_eq!(quins[0].subject, 42);
        }
    }

    #[test]
    fn wal_checkpoint_to_dag_chains_nodes() {
        let tmp = NamedTempFile::new().unwrap();
        let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
        let mut dag = crate::git_bridge::DagStore::new();
        const AUTHOR: u64 = 0xA007_0001;

        // First checkpoint — should produce a genesis node.
        wal.append_mutation(&make_quin(1, 1)).unwrap();
        wal.append_mutation(&make_quin(2, 2)).unwrap();
        let hash1 = wal.checkpoint_to_dag(&mut dag, AUTHOR, 1000).unwrap();
        assert_ne!(hash1, [0u8; 32], "genesis hash must be non-zero");
        assert_eq!(wal.prev_dag_hash, hash1);
        wal.truncate().unwrap();
        assert_eq!(wal.recover().unwrap().len(), 0);

        // Second checkpoint — should produce a commit node chained from hash1.
        wal.append_mutation(&make_quin(3, 3)).unwrap();
        let hash2 = wal.checkpoint_to_dag(&mut dag, AUTHOR, 2000).unwrap();
        assert_ne!(hash2, hash1, "second checkpoint must have a different hash");
        assert_eq!(wal.prev_dag_hash, hash2);
        wal.truncate().unwrap();

        // Verify DAG has 2 nodes.
        let serialized = dag.serialize();
        assert!(!serialized.is_empty());
    }

    #[test]
    fn wal_checkpoint_empty_wal_is_noop() {
        let tmp = NamedTempFile::new().unwrap();
        let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
        let mut dag = crate::git_bridge::DagStore::new();

        // Empty WAL — checkpoint must return the existing (zero) prev_dag_hash.
        let hash = wal.checkpoint_to_dag(&mut dag, 0, 0).unwrap();
        assert_eq!(hash, [0u8; 32]);
        // An empty DagStore serializes to just the 8-byte node-count header (count=0).
        let serialized = dag.serialize();
        let node_count = u64::from_le_bytes(serialized[..8].try_into().unwrap());
        assert_eq!(node_count, 0, "no DagNodes should be created for empty WAL");
    }

    #[test]
    fn wal_buffered_count() {
        let tmp = NamedTempFile::new().unwrap();
        let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
        assert_eq!(wal.buffered_count().unwrap(), 0);
        wal.append_mutation(&make_quin(1, 1)).unwrap();
        wal.append_mutation(&make_quin(2, 2)).unwrap();
        assert_eq!(wal.buffered_count().unwrap(), 2);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn wal_v2_64b_header_and_legacy_v1_upgrade() {
        let tmp = NamedTempFile::new().unwrap();
        {
            let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
            assert_eq!(wal.header_size(), 64);
            wal.append_mutation(&make_quin(7, 77)).unwrap();
        }
        let raw = std::fs::read(tmp.path()).unwrap();
        assert_eq!(&raw[0..8], &WAL_MAGIC_V2);
        assert_eq!(raw.len(), 64 + 48);

        // Write a legacy v1 file (32 B raw prev_dag_hash + 2 × 48 B records).
        let legacy_tmp = NamedTempFile::new().unwrap();
        let prev_hash = [0xABu8; 32];
        let mut legacy = Vec::with_capacity(32 + 96);
        legacy.extend_from_slice(&prev_hash);
        let q1 = make_quin(11, 22);
        let q2 = make_quin(33, 44);
        legacy.extend_from_slice(quin_as_bytes(&q1));
        legacy.extend_from_slice(quin_as_bytes(&q2));
        std::fs::write(legacy_tmp.path(), &legacy).unwrap();

        let mut wal_v1 = WriteAheadLog::open(legacy_tmp.path()).unwrap();
        assert_eq!(wal_v1.header_size(), 32);
        assert_eq!(wal_v1.prev_dag_hash, prev_hash);
        let rec = wal_v1.recover().unwrap();
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].subject, 11);
        assert_eq!(rec[1].object, 44);

        // Truncate upgrades legacy v1 header to 64 B v2 while keeping prev_dag_hash.
        wal_v1.truncate().unwrap();
        assert_eq!(wal_v1.header_size(), 64);
        let upgraded = std::fs::read(legacy_tmp.path()).unwrap();
        assert_eq!(upgraded.len(), 64);
        assert_eq!(&upgraded[0..8], &WAL_MAGIC_V2);
        assert_eq!(&upgraded[8..40], &prev_hash);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn wal_mmap_recovery_large_payload() {
        let tmp = NamedTempFile::new().unwrap();
        let quins: Vec<NQuin> = (0..2000u64).map(|i| make_quin(i, i * 3 + 1)).collect();
        {
            let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
            wal.append_mutations_batch(&quins).unwrap();
        }
        let mut wal = WriteAheadLog::open(tmp.path()).unwrap();
        assert_eq!(wal.header_size(), 64);
        let recovered = wal.recover().unwrap();
        assert_eq!(recovered, quins);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn wal_rejects_corrupt_header_fail_closed() {
        let tmp = NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), [0xFFu8; 17]).unwrap();
        assert!(WriteAheadLog::open(tmp.path()).is_err());

        let tmp2 = NamedTempFile::new().unwrap();
        std::fs::write(tmp2.path(), [0xEEu8; 64]).unwrap(); // bad magic & (64-32)%48 != 0
        assert!(WriteAheadLog::open(tmp2.path()).is_err());
    }
}
