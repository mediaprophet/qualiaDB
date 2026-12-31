use super::*;

#[cfg(feature = "alloc_buffers")]
extern crate alloc;

const ACTIVE_SNAP_CAP: usize = RECENT_SLOT_RING;
const INDEX_CAP: usize = 1024; // power-of-two, load factor <= 0.5 for 512 active entries
const INDEX_MASK: usize = INDEX_CAP - 1;
const EMPTY_IDX: u16 = u16::MAX;
const _: () = assert!(INDEX_CAP.is_power_of_two());
const _: () = assert!(ACTIVE_SNAP_CAP <= u16::MAX as usize);
const _: () = assert!(ACTIVE_SNAP_CAP * 2 <= INDEX_CAP);

/// Cache-line-aligned (64 B) slot wrapping a canonical 48-byte [`NQuin`].
/// Inner `NQuin` ABI remains 48 bytes; `epoch` occupies 8 B of the 16 B pad so
/// `reset_pass()` invalidates all 524,288 slots in O(1) without leaving evicted facts live.
#[repr(C, align(64))]
#[derive(Clone, Copy, Default, bytemuck::Zeroable)]
struct ArenaSlot {
    quin: NQuin,
    epoch: u64,
    _pad: u64,
}
const _: () = assert!(core::mem::size_of::<ArenaSlot>() == SLOT_SIZE);
const _: () = assert!(core::mem::align_of::<ArenaSlot>() == SLOT_SIZE);

/// Arena-owned scratch & fixed-capacity open-addressed hash indices.
/// Allocated once with `SlgArena::new()`; zero heap allocation on all hot paths,
/// eliminating >100 KiB stack frames in `fire_guard_rules`, `has_quin`, and VM opcodes.
struct ArenaScratch {
    active_quins: [NQuin; ACTIVE_SNAP_CAP],
    active_len: usize,
    active_dirty: bool,
    pending: [NQuin; MAX_GUARD_CONCLUSIONS],
    sp_heads: [u16; INDEX_CAP],
    sp_keys: [(u64, u64); INDEX_CAP],
    sp_next: [u16; ACTIVE_SNAP_CAP],
    p_heads: [u16; INDEX_CAP],
    p_keys: [u64; INDEX_CAP],
    p_next: [u16; ACTIVE_SNAP_CAP],
}

impl ArenaScratch {
    #[inline]
    fn clear_indices(&mut self) {
        self.active_len = 0;
        self.active_dirty = true;
        self.sp_heads.fill(EMPTY_IDX);
        self.p_heads.fill(EMPTY_IDX);
    }
}

#[cfg(feature = "alloc_buffers")]
fn alloc_zeroed_slots(count: usize) -> alloc::vec::Vec<ArenaSlot> {
    let layout = alloc::alloc::Layout::array::<ArenaSlot>(count).expect("slot layout overflow");
    // SAFETY: `ArenaSlot` is `bytemuck::Zeroable`, so all-zero bytes are valid.
    // `alloc_zeroed` preserves 64 B alignment and OS demand-zeros untouched pages.
    let ptr = unsafe { alloc::alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        alloc::alloc::handle_alloc_error(layout);
    }
    unsafe { alloc::vec::Vec::from_raw_parts(ptr.cast::<ArenaSlot>(), count, count) }
}

#[cfg(not(feature = "alloc_buffers"))]
fn alloc_zeroed_slots(count: usize) -> std::vec::Vec<ArenaSlot> {
    let layout = std::alloc::Layout::array::<ArenaSlot>(count).expect("slot layout overflow");
    // SAFETY: `ArenaSlot` is `bytemuck::Zeroable`, so all-zero bytes are valid.
    // `alloc_zeroed` preserves 64 B alignment and OS demand-zeros untouched pages.
    let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    unsafe { std::vec::Vec::from_raw_parts(ptr.cast::<ArenaSlot>(), count, count) }
}

#[cfg(feature = "alloc_buffers")]
fn alloc_scratch() -> alloc::boxed::Box<ArenaScratch> {
    let layout = alloc::alloc::Layout::new::<ArenaScratch>();
    let ptr = unsafe { alloc::alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        alloc::alloc::handle_alloc_error(layout);
    }
    let mut boxed = unsafe { alloc::boxed::Box::from_raw(ptr.cast::<ArenaScratch>()) };
    boxed.sp_heads.fill(EMPTY_IDX);
    boxed.p_heads.fill(EMPTY_IDX);
    boxed.active_dirty = true;
    boxed
}

#[cfg(not(feature = "alloc_buffers"))]
fn alloc_scratch() -> std::boxed::Box<ArenaScratch> {
    let layout = std::alloc::Layout::new::<ArenaScratch>();
    let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    let mut boxed = unsafe { std::boxed::Box::from_raw(ptr.cast::<ArenaScratch>()) };
    boxed.sp_heads.fill(EMPTY_IDX);
    boxed.p_heads.fill(EMPTY_IDX);
    boxed.active_dirty = true;
    boxed
}

/// Fast non-cryptographic bitwise hash for SLG sub-goal lookup.
#[inline(always)]
fn fast_hash_goal(subject: u64, predicate: u64, object: u64) -> usize {
    let mut hash = subject.wrapping_add(0x9E3779B97F4A7C15);
    hash = (hash ^ (hash >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    hash = (hash ^ predicate).wrapping_mul(0x94D049BB133111EB);
    hash = (hash ^ object).wrapping_mul(0x9E3779B97F4A7C15);
    (hash ^ (hash >> 31)) as usize
}

#[inline(always)]
fn hash_sp(subject: u64, predicate: u64) -> usize {
    let h = subject
        .wrapping_mul(0x517C_C1B7_2722_0A95)
        .rotate_left(17)
        ^ predicate.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 32)) as usize
}

#[inline(always)]
fn hash_p(predicate: u64) -> usize {
    let h = predicate.wrapping_mul(0x517C_C1B7_2722_0A95);
    (h ^ (h >> 32)) as usize
}

struct SpLookup<'a> {
    heads: &'a [u16; INDEX_CAP],
    keys: &'a [(u64, u64); INDEX_CAP],
    next: &'a [u16; ACTIVE_SNAP_CAP],
}

impl<'a> SpLookup<'a> {
    #[inline]
    fn head(&self, s: u64, p: u64) -> u16 {
        let mut b = hash_sp(s, p) & INDEX_MASK;
        for _ in 0..INDEX_CAP {
            let h = self.heads[b];
            if h == EMPTY_IDX {
                return EMPTY_IDX;
            }
            if self.keys[b] == (s, p) {
                return h;
            }
            b = (b + 1) & INDEX_MASK;
        }
        EMPTY_IDX
    }
}

struct PredLookup<'a> {
    heads: &'a [u16; INDEX_CAP],
    keys: &'a [u64; INDEX_CAP],
    next: &'a [u16; ACTIVE_SNAP_CAP],
}

impl<'a> PredLookup<'a> {
    #[inline]
    fn head(&self, p: u64) -> u16 {
        let mut b = hash_p(p) & INDEX_MASK;
        for _ in 0..INDEX_CAP {
            let h = self.heads[b];
            if h == EMPTY_IDX {
                return EMPTY_IDX;
            }
            if self.keys[b] == p {
                return h;
            }
            b = (b + 1) & INDEX_MASK;
        }
        EMPTY_IDX
    }
}

/// True when any triple in the rule's premise or conclusion carries a variable.
fn rule_has_variables(rule: &CompiledRule) -> bool {
    let term_is_var = |t: &crate::modalities::logic::n3_compiler::CompiledTerm| t.is_variable();
    rule.premise
        .triples
        .iter()
        .chain(rule.conclusion.triples.iter())
        .any(|tr| term_is_var(&tr.subject) || term_is_var(&tr.predicate) || term_is_var(&tr.object))
}

fn unify_field(
    t: &CompiledTerm,
    field: u64,
    bindings: &mut [(u64, u64)],
    nbound: &mut usize,
) -> bool {
    match t {
        CompiledTerm::Uri(s) | CompiledTerm::Literal(s) => *s == field,
        CompiledTerm::Variable(key) => {
            for i in 0..*nbound {
                if bindings[i].0 == *key {
                    return bindings[i].1 == field;
                }
            }
            if *nbound < bindings.len() {
                bindings[*nbound] = (*key, field);
                *nbound += 1;
                true
            } else {
                false
            }
        }
    }
}

#[allow(clippy::ptr_arg)]
fn resolve_term(term: &CompiledTerm, bindings: &[(u64, u64)]) -> Option<u64> {
    match term {
        CompiledTerm::Uri(s) | CompiledTerm::Literal(s) => Some(*s),
        CompiledTerm::Variable(key) => bindings.iter().find(|(k, _)| *k == *key).map(|(_, v)| *v),
    }
}

#[inline]
fn stage_conclusions(
    conclusion: &[CompiledTriple],
    bindings: &[(u64, u64)],
    pending: &mut [NQuin],
    pending_count: &mut usize,
) {
    for ct in conclusion {
        if *pending_count >= pending.len() {
            return;
        }
        let (Some(s), Some(p), Some(o)) = (
            resolve_term(&ct.subject, bindings),
            resolve_term(&ct.predicate, bindings),
            resolve_term(&ct.object, bindings),
        ) else {
            continue;
        };
        let mut q = NQuin {
            subject: s,
            predicate: p,
            object: o,
            context: 0,
            metadata: 1,
            parity: 0,
        };
        q.recalculate_parity();
        pending[*pending_count] = q;
        *pending_count += 1;
    }
}

/// Indexed conjunctive backtracking join of a rule's premise triples against `facts`.
/// Uses the `(s, p)` open-addressed hash table when both subject and predicate are bound,
/// the predicate hash table when only predicate is bound, and linear scan otherwise.
#[allow(clippy::too_many_arguments)]
fn join_premise(
    premise: &[CompiledTriple],
    conclusion: &[CompiledTriple],
    facts: &[NQuin],
    sp: &SpLookup<'_>,
    p_idx: &PredLookup<'_>,
    idx: usize,
    bindings: &mut [(u64, u64)],
    nbound: usize,
    pending: &mut [NQuin],
    pending_count: &mut usize,
) {
    if idx >= MAX_PREMISE_DEPTH {
        return;
    }
    if idx == premise.len() {
        stage_conclusions(conclusion, &bindings[..nbound], pending, pending_count);
        return;
    }

    let t = &premise[idx];
    let s_bound = resolve_term(&t.subject, &bindings[..nbound]);
    let p_bound = resolve_term(&t.predicate, &bindings[..nbound]);

    let mut try_fact = |fact: &NQuin| {
        let mut local_nbound = nbound;
        if unify_field(&t.subject, fact.subject, bindings, &mut local_nbound)
            && unify_field(&t.predicate, fact.predicate, bindings, &mut local_nbound)
            && unify_field(&t.object, fact.object, bindings, &mut local_nbound)
        {
            join_premise(
                premise,
                conclusion,
                facts,
                sp,
                p_idx,
                idx + 1,
                bindings,
                local_nbound,
                pending,
                pending_count,
            );
        }
    };

    match (s_bound, p_bound) {
        (Some(s), Some(p)) => {
            let mut cur = sp.head(s, p);
            while cur != EMPTY_IDX {
                try_fact(&facts[cur as usize]);
                cur = sp.next[cur as usize];
            }
        }
        (None, Some(p)) => {
            let mut cur = p_idx.head(p);
            while cur != EMPTY_IDX {
                try_fact(&facts[cur as usize]);
                cur = p_idx.next[cur as usize];
            }
        }
        _ => {
            for fact in facts {
                try_fact(fact);
            }
        }
    }
}

pub struct SlgArena {
    #[cfg(feature = "alloc_buffers")]
    buffer: alloc::vec::Vec<ArenaSlot>,
    #[cfg(not(feature = "alloc_buffers"))]
    buffer: std::vec::Vec<ArenaSlot>,
    #[cfg(feature = "alloc_buffers")]
    scratch: alloc::boxed::Box<ArenaScratch>,
    #[cfg(not(feature = "alloc_buffers"))]
    scratch: std::boxed::Box<ArenaScratch>,
    head_pointer: usize,
    pass_epoch: u64,
    recent_slots: [usize; RECENT_SLOT_RING],
    recent_slot_head: usize,
    #[cfg(feature = "alloc_buffers")]
    rule_registry: alloc::vec::Vec<CompiledRule>,
    #[cfg(not(feature = "alloc_buffers"))]
    rule_registry: std::vec::Vec<CompiledRule>,
    #[cfg(feature = "alloc_buffers")]
    staged_rules: alloc::vec::Vec<CompiledRule>,
    #[cfg(not(feature = "alloc_buffers"))]
    staged_rules: std::vec::Vec<CompiledRule>,
}

impl SlgArena {
    /// Creates `SlgArena` with demand-zeroed 64 B cache-line-aligned slots (32 MiB)
    /// and a reusable ~66 KiB scratch slab (total well inside the 42 MiB Sentinel).
    pub fn new() -> Self {
        #[cfg(feature = "alloc_buffers")]
        let (rule_registry, staged_rules) = (alloc::vec::Vec::new(), alloc::vec::Vec::new());
        #[cfg(not(feature = "alloc_buffers"))]
        let (rule_registry, staged_rules) = (std::vec::Vec::new(), std::vec::Vec::new());

        Self {
            buffer: alloc_zeroed_slots(MAX_SLOTS),
            scratch: alloc_scratch(),
            head_pointer: 0,
            pass_epoch: 1,
            recent_slots: [0; RECENT_SLOT_RING],
            recent_slot_head: 0,
            rule_registry,
            staged_rules,
        }
    }

    /// Registers a logical implication rule into the Webizen VM.
    pub fn register_rule(&mut self, rule: &Rule<'_>) {
        vm_log!("Webizen registered new Compiled N3 Rule");
        self.rule_registry.push(compile_rule_to_zero_heap(rule));
    }

    /// Stage a parsed rule for later activation via `NativeRegisterRule`.
    pub fn stage_rule(&mut self, rule: &Rule<'_>) -> u64 {
        let id = self.staged_rules.len() as u64;
        self.staged_rules.push(compile_rule_to_zero_heap(rule));
        id
    }

    /// Activate a staged rule by id into the live rule registry.
    pub fn activate_staged_rule(&mut self, rule_id: u64) -> bool {
        let idx = rule_id as usize;
        if idx >= self.staged_rules.len() {
            return false;
        }
        self.rule_registry.push(self.staged_rules[idx].clone());
        true
    }

    /// Clear all live and staged rules (used when recycling a pooled arena lease).
    pub fn clear_rules(&mut self) {
        self.rule_registry.clear();
        self.staged_rules.clear();
    }

    /// Committed rules.
    pub fn rule_count(&self) -> usize {
        self.rule_registry.len()
    }

    /// Staged (uncommitted) rules.
    pub fn staged_rule_count(&self) -> usize {
        self.staged_rules.len()
    }

    /// Reset the live pass working set in O(1) via `pass_epoch` bump.
    /// Guarantees zero cross-scope stale-fact leaks even when more than
    /// `RECENT_SLOT_RING` (512) facts were written. Only on `u64` wraparound
    /// (after 2^64 - 1 resets) is the backing buffer scrubbed.
    pub fn reset_pass(&mut self) {
        self.head_pointer = 0;
        self.recent_slot_head = 0;
        self.scratch.clear_indices();
        self.pass_epoch = self.pass_epoch.wrapping_add(1);
        if self.pass_epoch == 0 {
            self.buffer.fill(ArenaSlot::default());
            self.pass_epoch = 1;
        }
    }

    #[inline]
    pub fn pass_head(&self) -> usize {
        self.head_pointer
    }

    /// Rebuild the arena-owned active-quin snapshot and `(s, p)` / `p` hash indices if dirty.
    pub(crate) fn ensure_active_snapshot(&mut self) {
        if !self.scratch.active_dirty {
            return;
        }
        let sc = &mut *self.scratch;
        sc.sp_heads.fill(EMPTY_IDX);
        sc.p_heads.fill(EMPTY_IDX);
        let mut n = 0usize;
        let scan = RECENT_SLOT_RING.min(self.recent_slot_head);
        let epoch = self.pass_epoch;
        for off in 0..scan {
            let ring_idx = (self.recent_slot_head + RECENT_SLOT_RING - 1 - off) & RECENT_RING_MASK;
            let idx = self.recent_slots[ring_idx];
            let entry = self.buffer[idx];
            if entry.epoch != epoch {
                continue;
            }
            let q = entry.quin;
            if q.subject == 0 || !q.verify_ecc_parity() {
                continue;
            }
            if n >= ACTIVE_SNAP_CAP {
                break;
            }
            sc.active_quins[n] = q;
            // Insert into (subject, predicate) open-addressed index.
            let mut b = hash_sp(q.subject, q.predicate) & INDEX_MASK;
            for _ in 0..INDEX_CAP {
                let head = sc.sp_heads[b];
                if head == EMPTY_IDX {
                    sc.sp_keys[b] = (q.subject, q.predicate);
                    sc.sp_heads[b] = n as u16;
                    sc.sp_next[n] = EMPTY_IDX;
                    break;
                }
                if sc.sp_keys[b] == (q.subject, q.predicate) {
                    sc.sp_next[n] = head;
                    sc.sp_heads[b] = n as u16;
                    break;
                }
                b = (b + 1) & INDEX_MASK;
            }
            // Insert into predicate open-addressed index.
            let mut pb = hash_p(q.predicate) & INDEX_MASK;
            for _ in 0..INDEX_CAP {
                let head = sc.p_heads[pb];
                if head == EMPTY_IDX {
                    sc.p_keys[pb] = q.predicate;
                    sc.p_heads[pb] = n as u16;
                    sc.p_next[n] = EMPTY_IDX;
                    break;
                }
                if sc.p_keys[pb] == q.predicate {
                    sc.p_next[n] = head;
                    sc.p_heads[pb] = n as u16;
                    break;
                }
                pb = (pb + 1) & INDEX_MASK;
            }
            n += 1;
        }
        sc.active_len = n;
        sc.active_dirty = false;
    }

    #[inline]
    pub(crate) fn active_snapshot(&self) -> &[NQuin] {
        &self.scratch.active_quins[..self.scratch.active_len]
    }

    /// Temporarily reverse the snapshot into chronological order, run `f`, then restore
    /// reverse-recency order via a drop guard so `sp_next`/`p_next` chains stay valid even
    /// if `f` unwinds (marking `active_dirty = true` defensively on unwind).
    pub(crate) fn with_chrono_snapshot<R>(&mut self, f: impl FnOnce(&[NQuin]) -> R) -> R {
        self.ensure_active_snapshot();
        let len = self.scratch.active_len;
        let sc = &mut *self.scratch;
        sc.active_quins[..len].reverse();
        struct UnwindGuard<'a> {
            slice: &'a mut [NQuin],
            dirty: &'a mut bool,
            armed: bool,
        }
        impl Drop for UnwindGuard<'_> {
            fn drop(&mut self) {
                self.slice.reverse();
                if self.armed {
                    *self.dirty = true;
                }
            }
        }
        let mut guard = UnwindGuard {
            slice: &mut sc.active_quins[..len],
            dirty: &mut sc.active_dirty,
            armed: true,
        };
        let out = f(guard.slice);
        guard.armed = false;
        out
    }

    /// Indexed unify search across active quins (zero stack buffer).
    pub(crate) fn find_unify_match(&mut self, s: u64, p: u64, o: u64) -> Option<NQuin> {
        self.ensure_active_snapshot();
        let sc = &*self.scratch;
        let facts = &sc.active_quins[..sc.active_len];
        let matches = |q: &NQuin| {
            (s == 0 || q.subject == s) && (p == 0 || q.predicate == p) && (o == 0 || q.object == o)
        };
        if s != 0 && p != 0 {
            let sp = SpLookup {
                heads: &sc.sp_heads,
                keys: &sc.sp_keys,
                next: &sc.sp_next,
            };
            let mut cur = sp.head(s, p);
            while cur != EMPTY_IDX {
                let q = facts[cur as usize];
                if matches(&q) {
                    return Some(q);
                }
                cur = sp.next[cur as usize];
            }
            return None;
        }
        if p != 0 {
            let p_idx = PredLookup {
                heads: &sc.p_heads,
                keys: &sc.p_keys,
                next: &sc.p_next,
            };
            let mut cur = p_idx.head(p);
            while cur != EMPTY_IDX {
                let q = facts[cur as usize];
                if matches(&q) {
                    return Some(q);
                }
                cur = p_idx.next[cur as usize];
            }
            return None;
        }
        facts.iter().copied().find(matches)
    }

    /// Indexed count of active quins matching `(predicate, object)`.
    pub(crate) fn count_active_by_predicate_object(&mut self, p: u64, o: u64) -> usize {
        self.ensure_active_snapshot();
        let sc = &*self.scratch;
        let p_idx = PredLookup {
            heads: &sc.p_heads,
            keys: &sc.p_keys,
            next: &sc.p_next,
        };
        let mut matches = 0usize;
        let mut cur = p_idx.head(p);
        while cur != EMPTY_IDX {
            if sc.active_quins[cur as usize].object == o {
                matches += 1;
            }
            cur = p_idx.next[cur as usize];
        }
        matches
    }

    /// Collect recently written Quins with valid ECC parity (bounded scan, zero heap).
    pub fn collect_active_quins(&self, out: &mut [NQuin]) -> usize {
        let mut n = 0usize;
        let scan = RECENT_SLOT_RING.min(self.recent_slot_head);
        let epoch = self.pass_epoch;
        for off in 0..scan {
            let ring_idx = (self.recent_slot_head + RECENT_SLOT_RING - 1 - off) & RECENT_RING_MASK;
            let idx = self.recent_slots[ring_idx];
            let entry = self.buffer[idx];
            if entry.epoch != epoch {
                continue;
            }
            let q = entry.quin;
            if q.subject == 0 || !q.verify_ecc_parity() {
                continue;
            }
            if n < out.len() {
                out[n] = q;
                n += 1;
            }
        }
        n
    }

    /// Compile registered N3 rules to norms + bytecode and execute on Core 1 (cold path).
    pub fn fire_registered_rules(&mut self, contract_hash: u64) -> usize {
        let rules = core::mem::take(&mut self.rule_registry);
        let mut fired = 0usize;
        for rule in &rules {
            if !rule_has_variables(rule) {
                if let Some(norm) = crate::modalities::logic::deontic::compile_n3_rule_to_norm(
                    rule,
                    contract_hash,
                    0,
                ) {
                    self.write_table(norm);
                }
            }
            let mut opcodes = [SlgOpcode::Halt; 64];
            if let Ok(count) =
                crate::modalities::logic::n3_compiler::compile_rule_to_opcodes(rule, &mut opcodes)
            {
                let mut frame = VmFrame::default();
                if execute_vm_frame(self, &opcodes[..count], &mut frame).is_some() {
                    fired += 1;
                }
            }
        }
        self.rule_registry = rules;
        fired += self.fire_guard_rules();
        fired
    }

    /// Forward-chaining grounding pass for variable (non-ground) N3 guard rules.
    /// Zero heap allocation and zero large stack arrays: snapshots active quins once
    /// per round into arena-owned scratch and joins via `(s, p)` / `p` hash indices.
    pub fn fire_guard_rules(&mut self) -> usize {
        let rules = core::mem::take(&mut self.rule_registry);
        let mut total = 0usize;

        for _round in 0..MAX_FIXPOINT_ROUNDS {
            self.ensure_active_snapshot();
            let pending_count = {
                let sc = &mut *self.scratch;
                let facts = &sc.active_quins[..sc.active_len];
                let sp = SpLookup {
                    heads: &sc.sp_heads,
                    keys: &sc.sp_keys,
                    next: &sc.sp_next,
                };
                let p_idx = PredLookup {
                    heads: &sc.p_heads,
                    keys: &sc.p_keys,
                    next: &sc.p_next,
                };
                let mut pending_count = 0usize;
                for rule in &rules {
                    if !rule_has_variables(rule)
                        || rule.premise.len == 0
                        || rule.conclusion.len == 0
                    {
                        continue;
                    }
                    let mut bindings = [(0u64, 0u64); MAX_RULE_VARS];
                    join_premise(
                        &rule.premise.triples[..rule.premise.len],
                        &rule.conclusion.triples[..rule.conclusion.len],
                        facts,
                        &sp,
                        &p_idx,
                        0,
                        &mut bindings,
                        0,
                        &mut sc.pending,
                        &mut pending_count,
                    );
                }
                pending_count
            };

            let mut asserted = 0usize;
            for i in 0..pending_count {
                let q = self.scratch.pending[i];
                if !self.has_quin(q.subject, q.predicate, q.object) {
                    self.write_table(q);
                    asserted += 1;
                }
            }
            total += asserted;
            if asserted == 0 {
                break;
            }
        }
        self.rule_registry = rules;
        total
    }

    /// True when a fact `(subject, predicate, object)` is live in the current pass epoch
    /// with valid ECC parity. O(1) direct slot probe with zero stack copy.
    #[inline]
    pub fn has_quin(&self, subject: u64, predicate: u64, object: u64) -> bool {
        if subject == 0 {
            return false;
        }
        let slot = fast_hash_goal(subject, predicate, object) & SLOT_MASK;
        let entry = self.buffer[slot];
        let q = entry.quin;
        entry.epoch == self.pass_epoch
            && q.subject == subject
            && q.predicate == predicate
            && q.object == object
            && q.verify_ecc_parity()
    }

    /// Checks the SLG Arena for a previously proven sub-goal in the current pass epoch.
    #[inline]
    pub fn check_table(&self, subject: u64, predicate: u64, object: u64) -> Option<NQuin> {
        let slot = fast_hash_goal(subject, predicate, object) & SLOT_MASK;
        let entry = self.buffer[slot];
        let cached = entry.quin;
        if entry.epoch == self.pass_epoch
            && cached.subject == subject
            && cached.predicate == predicate
            && cached.object == object
        {
            Some(cached)
        } else {
            None
        }
    }

    /// Writes a proven sub-goal into the SLG Arena tagged with `self.pass_epoch`.
    #[inline]
    pub fn write_table(&mut self, result: NQuin) {
        let slot = fast_hash_goal(result.subject, result.predicate, result.object) & SLOT_MASK;
        self.buffer[slot].quin = result;
        self.buffer[slot].epoch = self.pass_epoch;
        self.recent_slots[self.recent_slot_head & RECENT_RING_MASK] = slot;
        self.recent_slot_head = self.recent_slot_head.saturating_add(1);
        self.head_pointer = (self.head_pointer + 1) & SLOT_MASK;
        self.scratch.active_dirty = true;
    }

    /// Mutable quin slot for a key in the current pass epoch. Probes `fast_hash_goal`
    /// directly in O(1) when `object != 0`; falls back to bounded recent-ring scan only
    /// for wildcard `object == 0`.
    pub(crate) fn find_mutable_quin(
        &mut self,
        subject: u64,
        predicate: u64,
        object: u64,
    ) -> Option<&mut NQuin> {
        self.scratch.active_dirty = true;
        let epoch = self.pass_epoch;
        if object != 0 {
            let slot = fast_hash_goal(subject, predicate, object) & SLOT_MASK;
            let entry = &mut self.buffer[slot];
            return if entry.epoch == epoch
                && entry.quin.subject == subject
                && entry.quin.predicate == predicate
                && entry.quin.object == object
            {
                Some(&mut entry.quin)
            } else {
                None
            };
        }
        let scan = RECENT_SLOT_RING.min(self.recent_slot_head);
        for off in 0..scan {
            let ring_idx = (self.recent_slot_head + RECENT_SLOT_RING - 1 - off) & RECENT_RING_MASK;
            let idx = self.recent_slots[ring_idx];
            if self.buffer[idx].epoch == epoch
                && self.buffer[idx].quin.subject == subject
                && self.buffer[idx].quin.predicate == predicate
            {
                return Some(&mut self.buffer[idx].quin);
            }
        }
        None
    }
}
