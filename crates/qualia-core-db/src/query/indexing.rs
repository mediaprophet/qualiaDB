use crate::NQuin;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Deterministic 64-bit FxHash mixer (zero-dependency, non-cryptographic).
#[inline(always)]
pub(crate) fn fx_hash_u64(v: u64) -> usize {
    const K: u64 = 0x517C_C1B7_2722_0A95;
    (v.wrapping_mul(K) ^ (v >> 32)) as usize
}

/// Fast non-cryptographic `Hasher` for `u64` keys (replaces SipHash in query/index maps).
#[derive(Default)]
pub(crate) struct FxHasher(u64);

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0x517C_C1B7_2722_0A95;
        let mut hash = self.0;
        for &b in bytes {
            hash = hash.rotate_left(5) ^ (b as u64);
            hash = hash.wrapping_mul(K);
        }
        self.0 = hash;
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        const K: u64 = 0x517C_C1B7_2722_0A95;
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(K);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }
}

pub(crate) type FxBuildHasher = BuildHasherDefault<FxHasher>;
pub(crate) type FxHashMap<K, V> = HashMap<K, V, FxBuildHasher>;

const EMPTY_SLOT: u32 = u32::MAX;

/// Compact Compressed Sparse Row (CSR) inverted index over `u64` keys -> ascending row indices,
/// indexed by an open-addressed FxHash directory (`slots` maps bucket -> key index).
/// Zero per-key heap allocations; zero heap allocations on lookup.
struct CsrColumn {
    keys: Vec<u64>,
    offsets: Vec<usize>,
    rows: Vec<usize>,
    slots: Vec<u32>,
    mask: usize,
}

impl CsrColumn {
    fn empty() -> Self {
        Self {
            keys: Vec::new(),
            offsets: Vec::new(),
            rows: Vec::new(),
            slots: Vec::new(),
            mask: 0,
        }
    }

    fn build(quins: &[NQuin], key_fn: impl Fn(&NQuin) -> u64) -> Self {
        if quins.is_empty() {
            return Self::empty();
        }
        let init_cap = (quins.len().min(1 << 20).max(8)).next_power_of_two();
        let mut slots = vec![EMPTY_SLOT; init_cap];
        let mut mask = init_cap - 1;
        let mut keys: Vec<u64> = Vec::new();
        let mut counts: Vec<usize> = Vec::new();

        // Pass 1: collect unique keys and frequencies with load factor <= 0.5.
        for q in quins {
            let key = key_fn(q);
            if keys.len() * 2 >= slots.len() {
                let new_cap = slots.len() * 2;
                let new_mask = new_cap - 1;
                let mut new_slots = vec![EMPTY_SLOT; new_cap];
                for (ki, &existing) in keys.iter().enumerate() {
                    let mut b = fx_hash_u64(existing) & new_mask;
                    while new_slots[b] != EMPTY_SLOT {
                        b = (b + 1) & new_mask;
                    }
                    new_slots[b] = ki as u32;
                }
                slots = new_slots;
                mask = new_mask;
            }
            let mut b = fx_hash_u64(key) & mask;
            loop {
                let slot = slots[b];
                if slot == EMPTY_SLOT {
                    let ki = keys.len();
                    debug_assert!(ki < u32::MAX as usize);
                    slots[b] = ki as u32;
                    keys.push(key);
                    counts.push(1);
                    break;
                }
                if keys[slot as usize] == key {
                    counts[slot as usize] += 1;
                    break;
                }
                b = (b + 1) & mask;
            }
        }

        // Prefix sum counts -> CSR offsets.
        let mut offsets = Vec::with_capacity(keys.len() + 1);
        let mut acc = 0usize;
        for &c in &counts {
            offsets.push(acc);
            acc += c;
        }
        offsets.push(acc);
        let mut cursor = offsets[..keys.len()].to_vec();

        // Pass 2: scatter ascending row indices directly into flat `rows`.
        let mut rows = vec![0usize; quins.len()];
        for (row_idx, q) in quins.iter().enumerate() {
            let key = key_fn(q);
            let mut b = fx_hash_u64(key) & mask;
            loop {
                let ki = slots[b] as usize;
                if keys[ki] == key {
                    let pos = cursor[ki];
                    rows[pos] = row_idx;
                    cursor[ki] = pos + 1;
                    break;
                }
                b = (b + 1) & mask;
            }
        }

        Self {
            keys,
            offsets,
            rows,
            slots,
            mask,
        }
    }

    #[inline]
    fn get(&self, key: u64) -> &[usize] {
        if self.slots.is_empty() {
            return &[];
        }
        let mut b = fx_hash_u64(key) & self.mask;
        loop {
            let slot = self.slots[b];
            if slot == EMPTY_SLOT {
                return &[];
            }
            let ki = slot as usize;
            if self.keys[ki] == key {
                return &self.rows[self.offsets[ki]..self.offsets[ki + 1]];
            }
            b = (b + 1) & self.mask;
        }
    }
}

/// Zero-copy borrowed CSR + FxHash inverted index over `&'a [NQuin]`.
/// Avoids copying the caller's `NQuin` slice (`to_vec()`).
pub struct QuinIndexRef<'a> {
    quins: &'a [NQuin],
    by_subject: CsrColumn,
    by_predicate: CsrColumn,
    by_object: CsrColumn,
    by_context: CsrColumn,
}

impl<'a> QuinIndexRef<'a> {
    /// Build a zero-copy CSR + FxHash index borrowing `quins`.
    pub fn from_slice(quins: &'a [NQuin]) -> Self {
        Self {
            quins,
            by_subject: CsrColumn::build(quins, |q| q.subject),
            by_predicate: CsrColumn::build(quins, |q| q.predicate),
            by_object: CsrColumn::build(quins, |q| q.object),
            by_context: CsrColumn::build(quins, |q| q.context),
        }
    }

    #[inline]
    pub fn quins(&self) -> &'a [NQuin] {
        self.quins
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.quins.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.quins.is_empty()
    }

    #[inline]
    pub fn rows_by_subject(&self, s: u64) -> &[usize] {
        self.by_subject.get(s)
    }

    #[inline]
    pub fn rows_by_predicate(&self, p: u64) -> &[usize] {
        self.by_predicate.get(p)
    }

    #[inline]
    pub fn rows_by_object(&self, o: u64) -> &[usize] {
        self.by_object.get(o)
    }

    #[inline]
    pub fn rows_by_context(&self, c: u64) -> &[usize] {
        self.by_context.get(c)
    }

    #[inline]
    pub fn quin_at(&self, i: usize) -> NQuin {
        self.quins[i]
    }

    pub fn by_subject(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_subject(id).iter().map(|&i| self.quins[i]).collect()
    }

    pub fn by_predicate(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_predicate(id).iter().map(|&i| self.quins[i]).collect()
    }

    pub fn by_object(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_object(id).iter().map(|&i| self.quins[i]).collect()
    }

    pub fn by_context(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_context(id).iter().map(|&i| self.quins[i]).collect()
    }

    pub fn by_subject_and_predicate(&self, s: u64, p: u64) -> Vec<NQuin> {
        self.rows_by_subject(s)
            .iter()
            .filter_map(|&i| {
                let q = self.quins[i];
                (q.predicate == p).then_some(q)
            })
            .collect()
    }

    pub fn iter_by_subject(&self, s: u64) -> impl Iterator<Item = NQuin> + '_ {
        self.rows_by_subject(s).iter().map(move |&i| self.quins[i])
    }

    pub fn iter_by_subject_and_predicate(
        &self,
        s: u64,
        p: u64,
    ) -> impl Iterator<Item = NQuin> + '_ {
        self.iter_by_subject(s).filter(move |q| q.predicate == p)
    }

    pub fn object_of(&self, s: u64, p: u64) -> Option<u64> {
        self.iter_by_subject_and_predicate(s, p)
            .next()
            .map(|q| q.object)
    }
}

enum IndexBacking {
    Csr {
        by_subject: CsrColumn,
        by_predicate: CsrColumn,
        by_object: CsrColumn,
        by_context: CsrColumn,
    },
    Incremental {
        by_subject: FxHashMap<u64, Vec<usize>>,
        by_predicate: FxHashMap<u64, Vec<usize>>,
        by_object: FxHashMap<u64, Vec<usize>>,
        by_context: FxHashMap<u64, Vec<usize>>,
    },
}

/// Owned in-memory inverted index over an `NQuin` collection.
///
/// `from_slice` builds compact CSR arrays with open-addressed FxHash directories
/// (zero per-key heap allocations). `new()`/`insert()` uses `FxHashMap` for amortized
/// O(1) incremental growth and may be compacted into CSR via [`Self::compact`].
/// For zero-copy borrowing without `to_vec()`, use [`QuinIndexRef`].
pub struct QuinIndex {
    quins: Vec<NQuin>,
    backing: IndexBacking,
}

impl QuinIndex {
    /// Build a CSR + FxHash index from a slice of quins.
    pub fn from_slice(quins: &[NQuin]) -> Self {
        let owned = quins.to_vec();
        let backing = IndexBacking::Csr {
            by_subject: CsrColumn::build(&owned, |q| q.subject),
            by_predicate: CsrColumn::build(&owned, |q| q.predicate),
            by_object: CsrColumn::build(&owned, |q| q.object),
            by_context: CsrColumn::build(&owned, |q| q.context),
        };
        Self {
            quins: owned,
            backing,
        }
    }

    /// Build an empty incremental index populated via `insert()`.
    pub fn new() -> Self {
        Self {
            quins: Vec::new(),
            backing: IndexBacking::Incremental {
                by_subject: FxHashMap::default(),
                by_predicate: FxHashMap::default(),
                by_object: FxHashMap::default(),
                by_context: FxHashMap::default(),
            },
        }
    }

    /// Compact an incremental index into flat CSR arrays + open-addressed FxHash directories.
    pub fn compact(&mut self) {
        if matches!(self.backing, IndexBacking::Incremental { .. }) {
            self.backing = IndexBacking::Csr {
                by_subject: CsrColumn::build(&self.quins, |q| q.subject),
                by_predicate: CsrColumn::build(&self.quins, |q| q.predicate),
                by_object: CsrColumn::build(&self.quins, |q| q.object),
                by_context: CsrColumn::build(&self.quins, |q| q.context),
            };
        }
    }

    /// Insert a single quin into the index.
    pub fn insert(&mut self, quin: NQuin) {
        if matches!(self.backing, IndexBacking::Csr { .. }) {
            let mut by_subject = FxHashMap::default();
            let mut by_predicate = FxHashMap::default();
            let mut by_object = FxHashMap::default();
            let mut by_context = FxHashMap::default();
            for (i, q) in self.quins.iter().enumerate() {
                by_subject.entry(q.subject).or_insert_with(Vec::new).push(i);
                by_predicate.entry(q.predicate).or_insert_with(Vec::new).push(i);
                by_object.entry(q.object).or_insert_with(Vec::new).push(i);
                by_context.entry(q.context).or_insert_with(Vec::new).push(i);
            }
            self.backing = IndexBacking::Incremental {
                by_subject,
                by_predicate,
                by_object,
                by_context,
            };
        }
        let i = self.quins.len();
        if let IndexBacking::Incremental {
            by_subject,
            by_predicate,
            by_object,
            by_context,
        } = &mut self.backing
        {
            by_subject.entry(quin.subject).or_default().push(i);
            by_predicate.entry(quin.predicate).or_default().push(i);
            by_object.entry(quin.object).or_default().push(i);
            by_context.entry(quin.context).or_default().push(i);
        }
        self.quins.push(quin);
    }

    /// Indexed quins.
    #[inline]
    pub fn len(&self) -> usize {
        self.quins.len()
    }

    /// `true` when empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.quins.is_empty()
    }

    /// All quins with subject `id`.
    pub fn by_subject(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_subject(id).iter().map(|&i| self.quins[i]).collect()
    }

    /// All quins with predicate `id`.
    pub fn by_predicate(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_predicate(id).iter().map(|&i| self.quins[i]).collect()
    }

    /// All quins with object `id`.
    pub fn by_object(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_object(id).iter().map(|&i| self.quins[i]).collect()
    }

    /// All quins with context `id`.
    pub fn by_context(&self, id: u64) -> Vec<NQuin> {
        self.rows_by_context(id).iter().map(|&i| self.quins[i]).collect()
    }

    /// Returns all quins where subject==s AND predicate==p.
    pub fn by_subject_and_predicate(&self, s: u64, p: u64) -> Vec<NQuin> {
        self.rows_by_subject(s)
            .iter()
            .filter_map(|&i| {
                let q = self.quins[i];
                (q.predicate == p).then_some(q)
            })
            .collect()
    }

    /// Zero-alloc: every quin with this subject, yielded by copy.
    pub fn iter_by_subject(&self, s: u64) -> impl Iterator<Item = NQuin> + '_ {
        self.rows_by_subject(s).iter().map(move |&i| self.quins[i])
    }

    /// Zero-alloc: every quin matching subject AND predicate, yielded by copy.
    pub fn iter_by_subject_and_predicate(
        &self,
        s: u64,
        p: u64,
    ) -> impl Iterator<Item = NQuin> + '_ {
        self.iter_by_subject(s).filter(move |q| q.predicate == p)
    }

    /// Zero-alloc modal-kind resolution primitive: the first object of `(s, p)`.
    pub fn object_of(&self, s: u64, p: u64) -> Option<u64> {
        self.iter_by_subject_and_predicate(s, p)
            .next()
            .map(|q| q.object)
    }

    /// Zero-copy raw backing-store row indices for a subject.
    #[inline]
    pub fn rows_by_subject(&self, s: u64) -> &[usize] {
        match &self.backing {
            IndexBacking::Csr { by_subject, .. } => by_subject.get(s),
            IndexBacking::Incremental { by_subject, .. } => {
                by_subject.get(&s).map(Vec::as_slice).unwrap_or(&[])
            }
        }
    }

    /// Zero-copy raw backing-store row indices for a predicate, in ascending row order.
    #[inline]
    pub fn rows_by_predicate(&self, p: u64) -> &[usize] {
        match &self.backing {
            IndexBacking::Csr { by_predicate, .. } => by_predicate.get(p),
            IndexBacking::Incremental { by_predicate, .. } => {
                by_predicate.get(&p).map(Vec::as_slice).unwrap_or(&[])
            }
        }
    }

    /// Zero-copy raw backing-store row indices for an object, in ascending row order.
    #[inline]
    pub fn rows_by_object(&self, o: u64) -> &[usize] {
        match &self.backing {
            IndexBacking::Csr { by_object, .. } => by_object.get(o),
            IndexBacking::Incremental { by_object, .. } => {
                by_object.get(&o).map(Vec::as_slice).unwrap_or(&[])
            }
        }
    }

    /// Zero-copy raw backing-store row indices for a context, in ascending row order.
    #[inline]
    pub fn rows_by_context(&self, c: u64) -> &[usize] {
        match &self.backing {
            IndexBacking::Csr { by_context, .. } => by_context.get(c),
            IndexBacking::Incremental { by_context, .. } => {
                by_context.get(&c).map(Vec::as_slice).unwrap_or(&[])
            }
        }
    }

    /// The quin at a backing-store row index. Copy, no allocation.
    #[inline]
    pub fn quin_at(&self, i: usize) -> NQuin {
        self.quins[i]
    }
}

impl Default for QuinIndex {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_quin(s: u64, p: u64, o: u64, c: u64) -> NQuin {
        NQuin {
            subject: s,
            predicate: p,
            object: o,
            context: c,
            metadata: 0,
            parity: NQuin::calculate_parity(s, p, o, c, 0),
        }
    }

    #[test]
    fn index_lookup_by_subject() {
        let quins = vec![
            make_quin(1, 10, 100, 1000),
            make_quin(2, 20, 200, 2000),
            make_quin(1, 30, 300, 3000),
        ];
        let idx = QuinIndex::from_slice(&quins);
        let hits = idx.by_subject(1);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|q| q.subject == 1));
    }

    #[test]
    fn index_lookup_by_context() {
        let quins = vec![
            make_quin(1, 10, 100, 42),
            make_quin(2, 20, 200, 42),
            make_quin(3, 30, 300, 99),
        ];
        let idx = QuinIndex::from_slice(&quins);
        assert_eq!(idx.by_context(42).len(), 2);
        assert_eq!(idx.by_context(99).len(), 1);
        assert_eq!(idx.by_context(0).len(), 0);
    }

    #[test]
    fn index_incremental_insert() {
        let mut idx = QuinIndex::new();
        idx.insert(make_quin(5, 6, 7, 8));
        idx.insert(make_quin(5, 9, 10, 11));
        assert_eq!(idx.len(), 2);
        assert_eq!(idx.by_subject(5).len(), 2);
        idx.compact();
        assert_eq!(idx.by_subject(5).len(), 2);
    }

    #[test]
    fn index_subject_and_predicate() {
        let quins = vec![
            make_quin(1, 10, 100, 1000),
            make_quin(1, 20, 200, 2000),
            make_quin(2, 10, 300, 3000),
        ];
        let idx = QuinIndex::from_slice(&quins);
        let hits = idx.by_subject_and_predicate(1, 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].object, 100);
    }

    #[test]
    fn quin_index_ref_zero_copy_csr_matches_owned() {
        let quins: Vec<NQuin> = (0..512u64)
            .map(|i| make_quin(i % 17, i % 7, i % 31, i % 5))
            .collect();
        let owned = QuinIndex::from_slice(&quins);
        let borrowed = QuinIndexRef::from_slice(&quins);
        assert_eq!(borrowed.quins().as_ptr(), quins.as_ptr(), "must borrow without copying");
        assert_eq!(borrowed.len(), owned.len());
        for k in 0..32u64 {
            assert_eq!(borrowed.rows_by_subject(k), owned.rows_by_subject(k));
            assert_eq!(borrowed.rows_by_predicate(k), owned.rows_by_predicate(k));
            assert_eq!(borrowed.rows_by_object(k), owned.rows_by_object(k));
            assert_eq!(borrowed.rows_by_context(k), owned.rows_by_context(k));
        }
        assert_eq!(borrowed.rows_by_subject(999), &[] as &[usize]);
        assert_eq!(borrowed.object_of(3, 3), owned.object_of(3, 3));
    }

    #[test]
    fn incremental_insert_survives_reallocation_with_zero_alloc_accessors() {
        let mut idx = QuinIndex::new();
        idx.insert(make_quin(5000, 101, 12345, 0));
        for i in 0..2000u64 {
            idx.insert(make_quin(i, 200, i + 1, 0));
        }
        idx.insert(make_quin(6000, 101, 67890, 0));
        assert_eq!(idx.len(), 2002);

        assert_eq!(idx.object_of(5000, 101), Some(12345));
        assert_eq!(idx.object_of(6000, 101), Some(67890));
        assert_eq!(idx.iter_by_subject(5000).count(), 1);
        assert_eq!(idx.iter_by_subject_and_predicate(6000, 101).count(), 1);
        assert!(idx.object_of(5000, 999).is_none());

        // Compact to CSR and verify identical answers with zero allocations.
        idx.compact();
        crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc(
            "QuinIndex_csr_lookup_zero_alloc",
            || {
                assert_eq!(idx.object_of(5000, 101), Some(12345));
                assert_eq!(idx.object_of(6000, 101), Some(67890));
                assert_eq!(idx.rows_by_predicate(200).len(), 2000);
            },
        );
    }
}
