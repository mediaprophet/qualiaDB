//! SPARQL Physical Query Executor
//!
//! Executes query plans against NQuin arrays using zero-allocation patterns.

use crate::lexicon::generate_embedded_triple_id;
use crate::query::indexing::{fx_hash_u64, FxBuildHasher, FxHashMap, QuinIndex, QuinIndexRef};
use crate::rdf_star::is_virtual_id;
use crate::sparql_aggregates::{AggregationContext, GroupKey};
use crate::sparql_ast::*;
use crate::sparql_filter::{EvalResult, ExpressionEvaluator};
use crate::sparql_planner::*;
use crate::NQuin;
use std::collections::HashSet;

#[cfg(not(target_arch = "wasm32"))]
mod range_q42_exec {
    use super::*;

    /// Resume state for a caller-buffered triple-pattern page over a range-backed
    /// Q42 segment.  It is deliberately separate from the resident executor: no
    /// graph-sized `Vec<NQuin>` is constructed on this path.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeSparqlCursor {
        pub scan: crate::q42_volume::Q42RangeQueryCursor,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeSparqlPage {
        pub returned: usize,
        pub next_cursor: Option<Q42RangeSparqlCursor>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeVolumeSetSparqlCursor {
        pub scan: crate::q42_volume::Q42VolumeSetQueryCursor,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeVolumeSetSparqlPage {
        pub returned: usize,
        pub next_cursor: Option<Q42RangeVolumeSetSparqlCursor>,
    }

    /// A range-executable subset of a physical plan: one triple pattern with
    /// optional projection and LIMIT/OFFSET. Unsupported trees are rejected so a
    /// caller can deliberately choose the resident compatibility executor instead
    /// of receiving a partial SPARQL result.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeTripleSelectPlan {
        pub subject: u64,
        pub predicate: u64,
        pub object: u64,
        pub projection: [VariableId; MAX_VARIABLES],
        pub projection_count: u8,
        pub filters: [ExpressionId; 8],
        pub filter_count: u8,
        pub limit: u64,
        pub offset: u64,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeTripleSelectCursor {
        pub scan: Q42RangeSparqlCursor,
        pub skipped: u64,
        pub emitted: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeTripleSelectPage {
        pub returned: usize,
        pub next_cursor: Option<Q42RangeTripleSelectCursor>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeVolumeSetTripleSelectCursor {
        pub scan: Q42RangeVolumeSetSparqlCursor,
        pub skipped: u64,
        pub emitted: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeVolumeSetTripleSelectPage {
        pub returned: usize,
        pub next_cursor: Option<Q42RangeVolumeSetTripleSelectCursor>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeTriplePattern {
        pub subject: u64,
        pub predicate: u64,
        pub object: u64,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeNestedLoopJoinPlan {
        pub left: Q42RangeTriplePattern,
        pub right: Q42RangeTriplePattern,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeNestedLoopJoinState {
        pub left_scan: Q42RangeSparqlCursor,
        pub right_scan: Q42RangeSparqlCursor,
        pub left_count: usize,
        pub left_index: usize,
        pub right_count: usize,
        pub right_index: usize,
        pub left_exhausted: bool,
        pub right_active: bool,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Q42RangeNestedLoopJoinPage {
        pub returned: usize,
        pub done: bool,
    }

    /// Resumable state for the logical-volume equivalent of
    /// [`Q42RangeNestedLoopJoinState`].  The cursors include manifest child
    /// positions, so a join never has to re-open or materialise a volume set.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub struct Q42RangeVolumeSetNestedLoopJoinState {
        pub left_scan: Q42RangeVolumeSetSparqlCursor,
        pub right_scan: Q42RangeVolumeSetSparqlCursor,
        pub left_count: usize,
        pub left_index: usize,
        pub right_count: usize,
        pub right_index: usize,
        pub left_exhausted: bool,
        pub right_active: bool,
    }

    impl Q42RangeNestedLoopJoinPlan {
        /// Snapshot the join plan from the plan's root operator.
        pub fn from_execution_plan(plan: &ExecutionPlan) -> Result<Self, String> {
            Self::from_join_root(plan, plan.root_operator)
        }

        /// Snapshot the operator subtree reachable from `root`.
    pub fn from_join_root(plan: &ExecutionPlan, root: OperatorId) -> Result<Self, String> {
            if plan.operator_count == 0 || root as usize >= plan.operator_count as usize {
                return Err("range join requires a non-empty execution plan".to_string());
            }
            let PhysicalOperatorType::NestedLoopJoin { left, right, .. } =
                plan.operators[root as usize].operator_type
            else {
                return Err("range join currently requires a NestedLoopJoin".to_string());
            };
            let triple = |operator: OperatorId| -> Result<Q42RangeTriplePattern, String> {
                let Some(entry) = plan.operators.get(operator as usize) else {
                    return Err("range join input operator is out of bounds".to_string());
                };
                match entry.operator_type {
                    PhysicalOperatorType::TripleScan {
                        subject,
                        predicate,
                        object,
                    } => Ok(Q42RangeTriplePattern {
                        subject,
                        predicate,
                        object,
                    }),
                    _ => Err("range join currently requires TripleScan inputs".to_string()),
                }
            };
            Ok(Self {
                left: triple(left)?,
                right: triple(right)?,
            })
        }
    }

    #[inline]
    fn rows_compatible_and_merge(left: &BindingRow, right: &BindingRow) -> Option<BindingRow> {
        let mut joined = BindingRow::new();
        for k in 0..MAX_BINDINGS {
            match (left.slots[k], right.slots[k]) {
                (Some(a), Some(b)) if a != b => return None,
                (a, b) => joined.slots[k] = a.or(b),
            }
        }
        Some(joined)
    }

    /// Execute a bounded page of a two-pattern **block-nested** join (`O(B_L × B_R)`).
    /// Each decoded right-volume page is joined in memory against the entire current
    /// left block (`left_rows[..left_count]`) instead of re-decompressing the right
    /// volume once per left row. When `left_count == 1`, the lone left row seeds BIDX
    /// pruning on the right scan.
    pub fn execute_range_nested_loop_join_page_into<S: crate::q42_volume::Q42RangeSource>(
        volume: &crate::q42_volume::Q42RangeVolume<S>,
        plan: Q42RangeNestedLoopJoinPlan,
        ctx: &SparqlQueryContext,
        state: &mut Q42RangeNestedLoopJoinState,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        left_rows: &mut [BindingRow],
        right_rows: &mut [BindingRow],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeNestedLoopJoinPage, String> {
        if quin_scratch.is_empty()
            || left_rows.len() < quin_scratch.len()
            || right_rows.len() < quin_scratch.len()
            || out.len() < quin_scratch.len()
        {
            return Err(
                "range nested-loop join requires row buffers at least as large as Quin scratch"
                    .to_string(),
            );
        }
        let mut returned = 0usize;
        loop {
            if returned == out.len() {
                return Ok(Q42RangeNestedLoopJoinPage {
                    returned,
                    done: false,
                });
            }
            while state.left_index < state.left_count {
                let left = &left_rows[state.left_index];
                while state.right_index < state.right_count {
                    let right = &right_rows[state.right_index];
                    state.right_index += 1;
                    if let Some(joined) = rows_compatible_and_merge(left, right) {
                        out[returned] = joined;
                        returned += 1;
                        if returned == out.len() {
                            return Ok(Q42RangeNestedLoopJoinPage {
                                returned,
                                done: false,
                            });
                        }
                    }
                }
                state.left_index += 1;
                state.right_index = 0;
            }
            if state.left_count > 0 && state.right_active {
                state.left_index = 0;
                state.right_index = 0;
                let probe_seed = if state.left_count == 1 {
                    &left_rows[0]
                } else {
                    &BindingRow::default()
                };
                let page = execute_range_triple_page_into(
                    volume,
                    plan.right.subject,
                    plan.right.predicate,
                    plan.right.object,
                    None,
                    ctx,
                    probe_seed,
                    state.right_scan,
                    compressed,
                    decoded,
                    quin_scratch,
                    right_rows,
                )?;
                state.right_count = page.returned;
                state.right_scan = page.next_cursor.unwrap_or_default();
                state.right_active = page.next_cursor.is_some();
                if state.right_count == 0 {
                    state.left_index = state.left_count;
                }
                continue;
            }
            if state.left_exhausted {
                state.left_count = 0;
                state.right_count = 0;
                return Ok(Q42RangeNestedLoopJoinPage {
                    returned,
                    done: true,
                });
            }
            let page = execute_range_triple_page_into(
                volume,
                plan.left.subject,
                plan.left.predicate,
                plan.left.object,
                None,
                ctx,
                &BindingRow::default(),
                state.left_scan,
                compressed,
                decoded,
                quin_scratch,
                left_rows,
            )?;
            state.left_count = page.returned;
            state.left_scan = page.next_cursor.unwrap_or_default();
            state.left_exhausted = page.next_cursor.is_none();
            state.right_scan = Q42RangeSparqlCursor::default();
            state.right_count = 0;
            state.right_index = 0;
            state.right_active = state.left_count > 0;
            state.left_index = state.left_count;
        }
    }

    /// Execute one bounded page of a two-pattern **block-nested** join across a
    /// manifest-backed Q42 snapshot (`O(B_L × B_R)` right-volume scans).
    pub fn execute_range_volume_set_nested_loop_join_page_into<
        S: crate::q42_volume::Q42RangeSource,
    >(
        volumes: &crate::q42_volume::Q42RangeVolumeSet<S>,
        plan: Q42RangeNestedLoopJoinPlan,
        ctx: &SparqlQueryContext,
        state: &mut Q42RangeVolumeSetNestedLoopJoinState,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        left_rows: &mut [BindingRow],
        right_rows: &mut [BindingRow],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeNestedLoopJoinPage, String> {
        if quin_scratch.is_empty()
            || left_rows.len() < quin_scratch.len()
            || right_rows.len() < quin_scratch.len()
            || out.len() < quin_scratch.len()
        {
            return Err(
                "range nested-loop join requires row buffers at least as large as Quin scratch"
                    .to_string(),
            );
        }
        let mut returned = 0usize;
        loop {
            if returned == out.len() {
                return Ok(Q42RangeNestedLoopJoinPage {
                    returned,
                    done: false,
                });
            }
            while state.left_index < state.left_count {
                let left = &left_rows[state.left_index];
                while state.right_index < state.right_count {
                    let right = &right_rows[state.right_index];
                    state.right_index += 1;
                    if let Some(joined) = rows_compatible_and_merge(left, right) {
                        out[returned] = joined;
                        returned += 1;
                        if returned == out.len() {
                            return Ok(Q42RangeNestedLoopJoinPage {
                                returned,
                                done: false,
                            });
                        }
                    }
                }
                state.left_index += 1;
                state.right_index = 0;
            }
            if state.left_count > 0 && state.right_active {
                state.left_index = 0;
                state.right_index = 0;
                let probe_seed = if state.left_count == 1 {
                    &left_rows[0]
                } else {
                    &BindingRow::default()
                };
                let page = execute_range_volume_set_triple_page_into(
                    volumes,
                    plan.right.subject,
                    plan.right.predicate,
                    plan.right.object,
                    None,
                    ctx,
                    probe_seed,
                    state.right_scan,
                    compressed,
                    decoded,
                    quin_scratch,
                    right_rows,
                )?;
                state.right_count = page.returned;
                state.right_scan = page.next_cursor.unwrap_or_default();
                state.right_active = page.next_cursor.is_some();
                if state.right_count == 0 {
                    state.left_index = state.left_count;
                }
                continue;
            }
            if state.left_exhausted {
                state.left_count = 0;
                state.right_count = 0;
                return Ok(Q42RangeNestedLoopJoinPage {
                    returned,
                    done: true,
                });
            }
            let page = execute_range_volume_set_triple_page_into(
                volumes,
                plan.left.subject,
                plan.left.predicate,
                plan.left.object,
                None,
                ctx,
                &BindingRow::default(),
                state.left_scan,
                compressed,
                decoded,
                quin_scratch,
                left_rows,
            )?;
            state.left_count = page.returned;
            state.left_scan = page.next_cursor.unwrap_or_default();
            state.left_exhausted = page.next_cursor.is_none();
            state.right_scan = Q42RangeVolumeSetSparqlCursor::default();
            state.right_count = 0;
            state.right_index = 0;
            state.right_active = state.left_count > 0;
            state.left_index = state.left_count;
        }
    }

    impl Q42RangeTripleSelectPlan {
        /// Build a range triple-scan plan; requires a non-empty
        /// execution plan with a valid root operator.
        pub fn from_execution_plan(plan: &ExecutionPlan) -> Result<Self, String> {
            if plan.operator_count == 0
                || plan.root_operator as usize >= plan.operator_count as usize
            {
                return Err("range SPARQL requires a non-empty execution plan".to_string());
            }
            let mut operator = plan.root_operator;
            let mut projection = [0; MAX_VARIABLES];
            let mut projection_count = 0;
            let mut filters = [0; 8];
            let mut filter_count = 0usize;
            let mut limit = u64::MAX;
            let mut offset = 0;
            loop {
                match plan.operators[operator as usize].operator_type {
                PhysicalOperatorType::Project { input, vars, var_count } => {
                    if projection_count != 0 { return Err("range SPARQL does not support nested projections".to_string()); }
                    projection = vars;
                    projection_count = var_count;
                    operator = input;
                }
                PhysicalOperatorType::Limit { input, limit: configured, offset: configured_offset } => {
                    if limit != u64::MAX || offset != 0 { return Err("range SPARQL does not support nested limits".to_string()); }
                    limit = configured;
                    offset = configured_offset;
                    operator = input;
                }
                PhysicalOperatorType::Filter { input, expression } => {
                    if filter_count == filters.len() {
                        return Err("range SPARQL supports at most eight stacked FILTER operators".to_string());
                    }
                    filters[filter_count] = expression;
                    filter_count += 1;
                    operator = input;
                }
                PhysicalOperatorType::TripleScan { subject, predicate, object } => {
                    return Ok(Self { subject, predicate, object, projection, projection_count, filters, filter_count: filter_count as u8, limit, offset });
                }
                _ => return Err("range SPARQL currently supports one TripleScan with optional PROJECT and LIMIT/OFFSET".to_string()),
            }
            }
        }
    }

    /// Execute one bounded page of a simple SELECT/ASK physical plan.
    pub fn execute_range_triple_select_page_into<S: crate::q42_volume::Q42RangeSource>(
        volume: &crate::q42_volume::Q42RangeVolume<S>,
        plan: Q42RangeTripleSelectPlan,
        ctx: &SparqlQueryContext,
        cursor: Q42RangeTripleSelectCursor,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeTripleSelectPage, String> {
        execute_range_triple_select_page_with_resolver_into(
            volume,
            plan,
            ctx,
            None,
            cursor,
            compressed,
            decoded,
            quin_scratch,
            out,
        )
    }

    /// Execute one bounded page of a simple SELECT/ASK physical plan with an
    /// optional [`crate::sparql_ast::TextResolver`] so string/regex/geo FILTER
    /// expressions can resolve terms directly from the memory-mapped Q42LEX.
    pub fn execute_range_triple_select_page_with_resolver_into<
        S: crate::q42_volume::Q42RangeSource,
    >(
        volume: &crate::q42_volume::Q42RangeVolume<S>,
        plan: Q42RangeTripleSelectPlan,
        ctx: &SparqlQueryContext,
        resolver: Option<crate::sparql_ast::TextResolver<'_>>,
        cursor: Q42RangeTripleSelectCursor,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeTripleSelectPage, String> {
        let source_page = execute_range_triple_page_into(
            volume,
            plan.subject,
            plan.predicate,
            plan.object,
            None,
            ctx,
            &BindingRow::default(),
            cursor.scan,
            compressed,
            decoded,
            quin_scratch,
            out,
        )?;
        let mut returned = 0usize;
        let mut skipped = cursor.skipped;
        let mut emitted = cursor.emitted;
        for index in 0..source_page.returned {
            let mut accepted = true;
            for filter in plan.filters.iter().take(plan.filter_count as usize) {
                if !matches!(
                    ExpressionEvaluator::evaluate_with_resolver(
                        *filter,
                        ctx,
                        &out[index],
                        resolver
                    ),
                    Ok(EvalResult::Boolean(true))
                ) {
                    accepted = false;
                    break;
                }
            }
            if !accepted {
                continue;
            }
            if skipped < plan.offset {
                skipped += 1;
                continue;
            }
            if emitted >= plan.limit {
                return Ok(Q42RangeTripleSelectPage {
                    returned,
                    next_cursor: None,
                });
            }
            let mut row = out[index];
            if plan.projection_count != 0 {
                let mut projected = BindingRow::default();
                for variable in plan.projection.iter().take(plan.projection_count as usize) {
                    if let Some(value) = row.get(*variable) {
                        projected.set(*variable, value);
                    }
                }
                row = projected;
            }
            out[returned] = row;
            returned += 1;
            emitted += 1;
        }
        Ok(Q42RangeTripleSelectPage {
            returned,
            next_cursor: if emitted >= plan.limit {
                None
            } else {
                source_page
                    .next_cursor
                    .map(|scan| Q42RangeTripleSelectCursor {
                        scan,
                        skipped,
                        emitted,
                    })
            },
        })
    }

    /// Execute one bounded page of the same simple SELECT/ASK plan across a
    /// front-manifested logical Q42 root.
    pub fn execute_range_volume_set_triple_select_page_into<
        S: crate::q42_volume::Q42RangeSource,
    >(
        volumes: &crate::q42_volume::Q42RangeVolumeSet<S>,
        plan: Q42RangeTripleSelectPlan,
        ctx: &SparqlQueryContext,
        cursor: Q42RangeVolumeSetTripleSelectCursor,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeVolumeSetTripleSelectPage, String> {
        let source_page = execute_range_volume_set_triple_page_into(
            volumes,
            plan.subject,
            plan.predicate,
            plan.object,
            None,
            ctx,
            &BindingRow::default(),
            cursor.scan,
            compressed,
            decoded,
            quin_scratch,
            out,
        )?;
        let mut returned = 0usize;
        let mut skipped = cursor.skipped;
        let mut emitted = cursor.emitted;
        for index in 0..source_page.returned {
            let mut accepted = true;
            for filter in plan.filters.iter().take(plan.filter_count as usize) {
                if !matches!(
                    ExpressionEvaluator::evaluate(*filter, ctx, &out[index]),
                    Ok(EvalResult::Boolean(true))
                ) {
                    accepted = false;
                    break;
                }
            }
            if !accepted {
                continue;
            }
            if skipped < plan.offset {
                skipped += 1;
                continue;
            }
            if emitted >= plan.limit {
                return Ok(Q42RangeVolumeSetTripleSelectPage {
                    returned,
                    next_cursor: None,
                });
            }
            let mut row = out[index];
            if plan.projection_count != 0 {
                let mut projected = BindingRow::default();
                for variable in plan.projection.iter().take(plan.projection_count as usize) {
                    if let Some(value) = row.get(*variable) {
                        projected.set(*variable, value);
                    }
                }
                row = projected;
            }
            out[returned] = row;
            returned += 1;
            emitted += 1;
        }
        Ok(Q42RangeVolumeSetTripleSelectPage {
            returned,
            next_cursor: if emitted >= plan.limit {
                None
            } else {
                source_page
                    .next_cursor
                    .map(|scan| Q42RangeVolumeSetTripleSelectCursor {
                        scan,
                        skipped,
                        emitted,
                    })
            },
        })
    }

    /// Execute one physical page of a SPARQL triple pattern against a Q42 range
    /// source.  Constants and already-bound variables become on-disk filters; a
    /// bound object selects BIDX pruning automatically. `quin_scratch` and `out`
    /// are caller-owned, maintaining the zero-heap query kernel contract.
    pub fn execute_range_triple_page_into<S: crate::q42_volume::Q42RangeSource>(
        volume: &crate::q42_volume::Q42RangeVolume<S>,
        subject: u64,
        predicate: u64,
        object: u64,
        context: Option<u64>,
        ctx: &SparqlQueryContext,
        input: &BindingRow,
        cursor: Q42RangeSparqlCursor,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeSparqlPage, String> {
        if quin_scratch.is_empty() || out.is_empty() {
            return Err("range SPARQL page requires non-empty Quin and row buffers".to_string());
        }
        let bound = |term: u64| match term_is_var(term, ctx) {
            Some(variable) => input.get(variable),
            None => Some(term),
        };
        let pattern = crate::q42_volume::Q42RangeQueryPattern {
            subject: bound(subject),
            predicate: bound(predicate),
            object: bound(object),
            context,
        };
        let page = volume
            .execute_query_page_into(
                crate::q42_volume::Q42RangeQueryPlan::for_pattern(pattern),
                cursor.scan,
                compressed,
                decoded,
                quin_scratch,
            )
            .map_err(|error| format!("range Q42 triple scan: {error}"))?;
        let mut returned = 0usize;
        for quin in &quin_scratch[..page.returned] {
            let mut row = *input;
            if !bind_var(&mut row, subject, quin.subject, ctx)
                || !bind_var(&mut row, predicate, quin.predicate, ctx)
                || !bind_var(&mut row, object, quin.object, ctx)
            {
                continue;
            }
            if returned == out.len() {
                return Err(
                    "range SPARQL row buffer is smaller than Quin scratch buffer".to_string(),
                );
            }
            out[returned] = row;
            returned += 1;
        }
        Ok(Q42RangeSparqlPage {
            returned,
            next_cursor: page.next_cursor.map(|scan| Q42RangeSparqlCursor { scan }),
        })
    }

    /// The logical-volume counterpart of [`execute_range_triple_page_into`]. It
    /// preserves exactly the same SPARQL binding semantics while the root manifest
    /// prunes child segments before each range-backed SuperBlock scan.
    pub fn execute_range_volume_set_triple_page_into<S: crate::q42_volume::Q42RangeSource>(
        volumes: &crate::q42_volume::Q42RangeVolumeSet<S>,
        subject: u64,
        predicate: u64,
        object: u64,
        context: Option<u64>,
        ctx: &SparqlQueryContext,
        input: &BindingRow,
        cursor: Q42RangeVolumeSetSparqlCursor,
        compressed: &mut [u8],
        decoded: &mut [u8],
        quin_scratch: &mut [NQuin],
        out: &mut [BindingRow],
    ) -> Result<Q42RangeVolumeSetSparqlPage, String> {
        if quin_scratch.is_empty() || out.is_empty() {
            return Err("range SPARQL page requires non-empty Quin and row buffers".to_string());
        }
        let bound = |term: u64| match term_is_var(term, ctx) {
            Some(variable) => input.get(variable),
            None => Some(term),
        };
        let page = volumes
            .execute_query_page_into(
                crate::q42_volume::Q42RangeQueryPlan::for_pattern(
                    crate::q42_volume::Q42RangeQueryPattern {
                        subject: bound(subject),
                        predicate: bound(predicate),
                        object: bound(object),
                        context,
                    },
                ),
                cursor.scan,
                compressed,
                decoded,
                quin_scratch,
            )
            .map_err(|error| format!("range Q42 volume-set triple scan: {error}"))?;
        let mut returned = 0usize;
        for quin in &quin_scratch[..page.returned] {
            let mut row = *input;
            if !bind_var(&mut row, subject, quin.subject, ctx)
                || !bind_var(&mut row, predicate, quin.predicate, ctx)
                || !bind_var(&mut row, object, quin.object, ctx)
            {
                continue;
            }
            if returned == out.len() {
                return Err(
                    "range SPARQL row buffer is smaller than Quin scratch buffer".to_string(),
                );
            }
            out[returned] = row;
            returned += 1;
        }
        Ok(Q42RangeVolumeSetSparqlPage {
            returned,
            next_cursor: page
                .next_cursor
                .map(|scan| Q42RangeVolumeSetSparqlCursor { scan }),
        })
    }
} // range_q42_exec — native mmap/HTTP range SPARQL; not on wasm32.

#[cfg(not(target_arch = "wasm32"))]
pub use range_q42_exec::*;

/// Resolve a term id to a `VariableId` when it names a query
/// variable; `None` for constants.
#[inline]
fn term_is_var(term: u64, ctx: &SparqlQueryContext) -> Option<VariableId> {
    let id = term as usize;
    if id < ctx.variable_count {
        Some(term as VariableId)
    } else {
        None
    }
}

/// Bind `value` into `row` when `term` is a variable; verify
/// equality when it's a constant. `false` on binding conflict.
#[inline]
fn bind_var(row: &mut BindingRow, term: u64, value: u64, ctx: &SparqlQueryContext) -> bool {
    if let Some(var) = term_is_var(term, ctx) {
        match row.get(var) {
            Some(bound) if bound != value => false,
            _ => {
                row.set(var, value);
                true
            }
        }
    } else {
        term == value
    }
}

/// Query executor
#[derive(Clone, Copy)]
enum ExecutorIndex<'a> {
    Owned(&'a QuinIndex),
    Borrowed(&'a QuinIndexRef<'a>),
}

impl<'a> ExecutorIndex<'a> {
    #[inline]
    fn rows_by_subject(self, s: u64) -> &'a [usize] {
        match self {
            Self::Owned(i) => i.rows_by_subject(s),
            Self::Borrowed(i) => i.rows_by_subject(s),
        }
    }

    #[inline]
    fn rows_by_predicate(self, p: u64) -> &'a [usize] {
        match self {
            Self::Owned(i) => i.rows_by_predicate(p),
            Self::Borrowed(i) => i.rows_by_predicate(p),
        }
    }

    #[inline]
    fn rows_by_object(self, o: u64) -> &'a [usize] {
        match self {
            Self::Owned(i) => i.rows_by_object(o),
            Self::Borrowed(i) => i.rows_by_object(o),
        }
    }
}

pub struct QueryExecutor<'a> {
    pub quins: &'a [NQuin],
    /// Optional text resolver for literal-text functions (`geof:*`, …).
    resolver: Option<crate::sparql_ast::TextResolver<'a>>,
    /// Optional CSR + FxHash inverted index accelerating scans and DESCRIBE.
    index: Option<ExecutorIndex<'a>>,
}

impl<'a> QueryExecutor<'a> {
    /// Executor over an in-memory Quin slice.
    pub fn new(quins: &'a [NQuin]) -> Self {
        Self {
            quins,
            resolver: None,
            index: None,
        }
    }

    /// Executor over an in-memory Quin slice accelerated by an owned [`QuinIndex`].
    pub fn with_index(quins: &'a [NQuin], index: &'a QuinIndex) -> Self {
        Self {
            quins,
            resolver: None,
            index: Some(ExecutorIndex::Owned(index)),
        }
    }

    /// Executor backed by a zero-copy borrowed [`QuinIndexRef`].
    pub fn with_index_ref(index: &'a QuinIndexRef<'a>) -> Self {
        Self {
            quins: index.quins(),
            resolver: None,
            index: Some(ExecutorIndex::Borrowed(index)),
        }
    }

    /// Executor with a text resolver, enabling `geof:*`/text extension functions.
    pub fn with_resolver(
        quins: &'a [NQuin],
        resolver: crate::sparql_ast::TextResolver<'a>,
    ) -> Self {
        Self {
            quins,
            resolver: Some(resolver),
            index: None,
        }
    }

    /// Executor with both text resolver and [`QuinIndex`].
    pub fn with_resolver_and_index(
        quins: &'a [NQuin],
        resolver: crate::sparql_ast::TextResolver<'a>,
        index: &'a QuinIndex,
    ) -> Self {
        Self {
            quins,
            resolver: Some(resolver),
            index: Some(ExecutorIndex::Owned(index)),
        }
    }

    /// Execute a query plan and return results
    pub fn execute(
        &self,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
    ) -> Result<Vec<BindingRow>, String> {
        if plan.operator_count == 0 {
            return Err("Empty execution plan".to_string());
        }
        let mut results = Vec::new();
        let mut row = BindingRow::new();

        if self.execute_operator(plan.root_operator, plan, ctx, &mut row, &mut results)? {
            return Ok(results);
        }

        Ok(results)
    }

    /// Execute ASK query
    pub fn execute_ask(
        &self,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
    ) -> Result<bool, String> {
        let mut results = Vec::new();
        let mut row = BindingRow::new();

        self.execute_operator(plan.root_operator, plan, ctx, &mut row, &mut results)?;

        Ok(!results.is_empty())
    }

    /// Collect the concrete triple patterns of a CONSTRUCT template into `out`
    /// as `(subject, predicate, object)` term triples (each field still a
    /// variable id or a constant hash). A template is either a single `Triple`
    /// or a `Group` of triples; any non-triple child is ignored (a CONSTRUCT
    /// template is a basic graph pattern, so only triples are meaningful).
    fn collect_template_triples(
        pattern_id: PatternId,
        ctx: &SparqlQueryContext,
        out: &mut Vec<(u64, u64, u64)>,
    ) {
        match ctx.patterns.get(pattern_id as usize) {
            Some(Pattern::Triple {
                subject,
                predicate,
                object,
            }) => out.push((*subject, *predicate, *object)),
            Some(Pattern::Group { start_idx, len }) => {
                for i in *start_idx..(*start_idx + *len) {
                    Self::collect_template_triples(i, ctx, out);
                }
            }
            _ => {}
        }
    }

    /// Execute a CONSTRUCT query: evaluate the WHERE pattern, then instantiate
    /// the template for every solution. The returned rows are the constructed
    /// triples themselves — variable slot 0 = subject, 1 = predicate, 2 = object
    /// — which is exactly what the N-Triples/XML/JSON graph serialisers read.
    ///
    /// A template triple is emitted only when all three of its terms are bound
    /// (SPARQL 1.1 §16.2.1: a template instantiation with an unbound term
    /// produces no triple). Duplicate triples are collapsed.
    pub fn execute_construct(
        &self,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        template_pattern: PatternId,
    ) -> Result<Vec<BindingRow>, String> {
        let solutions = self.execute(plan, ctx)?;

        let mut templates: Vec<(u64, u64, u64)> = Vec::new();
        Self::collect_template_triples(template_pattern, ctx, &mut templates);

        let resolve = |term: u64, row: &BindingRow| -> Option<u64> {
            match term_is_var(term, ctx) {
                Some(var) => row.get(var), // unbound → None → triple skipped
                None => Some(term),        // constant term
            }
        };

        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for sol in &solutions {
            for &(s, p, o) in &templates {
                let (sv, pv, ov) = match (resolve(s, sol), resolve(p, sol), resolve(o, sol)) {
                    (Some(sv), Some(pv), Some(ov)) => (sv, pv, ov),
                    _ => continue,
                };
                if seen.insert((sv, pv, ov)) {
                    let mut row = BindingRow::new();
                    row.set(0, sv);
                    row.set(1, pv);
                    row.set(2, ov);
                    out.push(row);
                }
            }
        }
        Ok(out)
    }

    /// Execute a DESCRIBE query: build the set of resources to describe (each
    /// `vars_or_ids` entry is a constant IRI, or a variable bound by the WHERE
    /// pattern; `DESCRIBE *` with a WHERE describes every value bound in the
    /// solutions), then emit a Concise Bounded Description — every stored quin
    /// whose subject is a described resource. Rows carry the triple in slots
    /// 0/1/2, matching the graph serialisers. Duplicate triples are collapsed.
    pub fn execute_describe(
        &self,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        describe: &DescribeQuery,
    ) -> Result<Vec<BindingRow>, String> {
        // WHERE solutions are only needed (and only valid) when a pattern exists
        // — a bare `DESCRIBE <iri>` has an empty plan.
        let solutions = if describe.root_pattern.is_some() {
            self.execute(plan, ctx)?
        } else {
            Vec::new()
        };

        let mut seen_resources: HashSet<u64, FxBuildHasher> = HashSet::default();
        let mut resources: Vec<u64> = Vec::new();
        let mut add = |r: u64| {
            if seen_resources.insert(r) {
                resources.push(r);
            }
        };

        if describe.var_count == 0 {
            for sol in &solutions {
                for var in 0..ctx.variable_count as VariableId {
                    if let Some(v) = sol.get(var) {
                        add(v);
                    }
                }
            }
        } else {
            for i in 0..describe.var_count as usize {
                let term = describe.vars_or_ids[i];
                match term_is_var(term, ctx) {
                    Some(var) => {
                        for sol in &solutions {
                            if let Some(v) = sol.get(var) {
                                add(v);
                            }
                        }
                    }
                    None => add(term),
                }
            }
        }

        let mut seen: HashSet<(u64, u64, u64), FxBuildHasher> = HashSet::default();
        let mut out = Vec::new();
        if let Some(idx) = self.index {
            for &r in &resources {
                for &qi in idx.rows_by_subject(r) {
                    let q = self.quins[qi];
                    if seen.insert((q.subject, q.predicate, q.object)) {
                        let mut row = BindingRow::new();
                        row.set(0, q.subject);
                        row.set(1, q.predicate);
                        row.set(2, q.object);
                        out.push(row);
                    }
                }
            }
        } else {
            for q in self.quins {
                if seen_resources.contains(&q.subject)
                    && seen.insert((q.subject, q.predicate, q.object))
                {
                    let mut row = BindingRow::new();
                    row.set(0, q.subject);
                    row.set(1, q.predicate);
                    row.set(2, q.object);
                    out.push(row);
                }
            }
        }
        Ok(out)
    }

    /// Dispatch one plan operator: scans, joins, filters, and
    /// solution modifiers. Returns `false` when the operator yields
    /// no rows.
    fn execute_operator(
        &self,
        op_id: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        self.execute_operator_capped(op_id, plan, ctx, row, results, None)
    }

    fn execute_operator_capped(
        &self,
        op_id: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let operator = plan
            .operators
            .get(op_id as usize)
            .ok_or("Operator ID out of bounds")?;

        match operator.operator_type {
            PhysicalOperatorType::SubjectScan { subject } => {
                self.execute_subject_scan(subject, ctx, row, results, row_cap)
            }
            PhysicalOperatorType::PredicateScan { predicate } => {
                self.execute_predicate_scan(predicate, ctx, row, results, row_cap)
            }
            PhysicalOperatorType::ObjectScan { object } => {
                self.execute_object_scan(object, ctx, row, results, row_cap)
            }
            PhysicalOperatorType::TripleScan {
                subject,
                predicate,
                object,
            } => self.execute_triple_scan(subject, predicate, object, ctx, row, results, row_cap),
            PhysicalOperatorType::HashJoin {
                left,
                right,
                join_var,
            } => self.execute_hash_join(left, right, join_var, plan, ctx, row, results, row_cap),
            PhysicalOperatorType::NestedLoopJoin {
                left,
                right,
                join_var,
            } => self.execute_nested_loop_join(
                left, right, join_var, plan, ctx, row, results, row_cap,
            ),
            PhysicalOperatorType::Filter { input, expression } => {
                self.execute_filter(input, expression, plan, ctx, row, results, row_cap)
            }
            PhysicalOperatorType::Bind {
                input,
                var,
                expression,
            } => self.execute_bind(input, var, expression, plan, ctx, row, results, row_cap),
            PhysicalOperatorType::Project {
                input,
                vars,
                var_count,
            } => self.execute_project(input, vars, var_count, plan, ctx, row, results, row_cap),
            PhysicalOperatorType::Limit {
                input,
                limit,
                offset,
            } => self.execute_limit(input, limit, offset, plan, ctx, row, results),
            PhysicalOperatorType::Sort {
                input,
                order_by,
                order_count,
                ascending,
            } => self.execute_sort(
                input,
                &order_by,
                order_count,
                &ascending,
                plan,
                ctx,
                row,
                results,
            ),
            PhysicalOperatorType::Union { left, right } => {
                self.execute_union(left, right, plan, ctx, row, results)
            }
            PhysicalOperatorType::Optional { left, right } => {
                self.execute_optional(left, right, plan, ctx, row, results)
            }
            PhysicalOperatorType::AntiJoin { left, right } => {
                self.execute_anti_join(left, right, plan, ctx, row, results)
            }
            PhysicalOperatorType::Distinct { input } => {
                self.execute_distinct(input, plan, ctx, row, results)
            }
            PhysicalOperatorType::SubSelect { query_id } => {
                self.execute_sub_select(query_id, ctx, row, results)
            }
            PhysicalOperatorType::GroupBy {
                input,
                group_vars,
                group_var_count,
                aggregates,
                aggregate_count,
            } => self.execute_group_by(
                input,
                group_vars,
                group_var_count,
                aggregates,
                aggregate_count,
                plan,
                ctx,
                row,
                results,
            ),
            PhysicalOperatorType::Having { input, expression } => {
                self.execute_having(input, expression, plan, ctx, row, results)
            }
            PhysicalOperatorType::PropertyPath {
                subject,
                path_id,
                object,
            } => self.execute_property_path(subject, path_id, object, ctx, row, results),
            PhysicalOperatorType::Graph {
                graph_var_or_id,
                inner,
            } => self.execute_graph(graph_var_or_id, inner, plan, ctx, row, results),
            PhysicalOperatorType::Service {
                endpoint_did_id,
                inner_pattern,
            } => self.execute_service(endpoint_did_id, inner_pattern, plan, ctx, row, results),
            PhysicalOperatorType::AsOf {
                input,
                timestamp_ms,
                mode,
            } => self.execute_as_of(input, timestamp_ms, mode, plan, ctx, row, results),
            PhysicalOperatorType::StarTripleScan {
                inner_subject,
                inner_predicate,
                inner_object,
                outer_predicate,
                outer_object,
            } => self.execute_star_triple_scan(
                inner_subject,
                inner_predicate,
                inner_object,
                outer_predicate,
                outer_object,
                ctx,
                row,
                results,
            ),
        }
    }

    #[inline]
    fn cap_reached(results: &[BindingRow], start_len: usize, row_cap: Option<usize>) -> bool {
        row_cap.is_some_and(|cap| results.len() - start_len >= cap)
    }

    #[inline]
    fn effective_bound(term: u64, ctx: &SparqlQueryContext, row: &BindingRow) -> Option<u64> {
        match term_is_var(term, ctx) {
            Some(v) => row.get(v),
            None => Some(term),
        }
    }

    /// Scan quins by subject term (index-accelerated when `QuinIndex` is attached).
    fn execute_subject_scan(
        &self,
        subject: u64,
        _ctx: &SparqlQueryContext,
        _row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        if let Some(idx) = self.index {
            for &qi in idx.rows_by_subject(subject) {
                if Self::cap_reached(results, start_len, row_cap) {
                    break;
                }
                let quin = self.quins[qi];
                let mut new_row = BindingRow::new();
                new_row.slots[0] = Some(quin.subject);
                new_row.slots[1] = Some(quin.predicate);
                new_row.slots[2] = Some(quin.object);
                results.push(new_row);
            }
        } else {
            for quin in self.quins {
                if quin.subject == subject {
                    if Self::cap_reached(results, start_len, row_cap) {
                        break;
                    }
                    let mut new_row = BindingRow::new();
                    new_row.slots[0] = Some(quin.subject);
                    new_row.slots[1] = Some(quin.predicate);
                    new_row.slots[2] = Some(quin.object);
                    results.push(new_row);
                }
            }
        }
        Ok(results.len() > start_len)
    }

    /// Scan quins by predicate term (index-accelerated when `QuinIndex` is attached).
    fn execute_predicate_scan(
        &self,
        predicate: u64,
        _ctx: &SparqlQueryContext,
        _row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        if let Some(idx) = self.index {
            for &qi in idx.rows_by_predicate(predicate) {
                if Self::cap_reached(results, start_len, row_cap) {
                    break;
                }
                let quin = self.quins[qi];
                let mut new_row = BindingRow::new();
                new_row.slots[0] = Some(quin.subject);
                new_row.slots[1] = Some(quin.predicate);
                new_row.slots[2] = Some(quin.object);
                results.push(new_row);
            }
        } else {
            for quin in self.quins {
                if quin.predicate == predicate {
                    if Self::cap_reached(results, start_len, row_cap) {
                        break;
                    }
                    let mut new_row = BindingRow::new();
                    new_row.slots[0] = Some(quin.subject);
                    new_row.slots[1] = Some(quin.predicate);
                    new_row.slots[2] = Some(quin.object);
                    results.push(new_row);
                }
            }
        }
        Ok(results.len() > start_len)
    }

    /// Scan quins by object term (index-accelerated when `QuinIndex` is attached).
    fn execute_object_scan(
        &self,
        object: u64,
        _ctx: &SparqlQueryContext,
        _row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        if let Some(idx) = self.index {
            for &qi in idx.rows_by_object(object) {
                if Self::cap_reached(results, start_len, row_cap) {
                    break;
                }
                let quin = self.quins[qi];
                let mut new_row = BindingRow::new();
                new_row.slots[0] = Some(quin.subject);
                new_row.slots[1] = Some(quin.predicate);
                new_row.slots[2] = Some(quin.object);
                results.push(new_row);
            }
        } else {
            for quin in self.quins {
                if quin.object == object {
                    if Self::cap_reached(results, start_len, row_cap) {
                        break;
                    }
                    let mut new_row = BindingRow::new();
                    new_row.slots[0] = Some(quin.subject);
                    new_row.slots[1] = Some(quin.predicate);
                    new_row.slots[2] = Some(quin.object);
                    results.push(new_row);
                }
            }
        }
        Ok(results.len() > start_len)
    }

    /// Full triple-pattern scan picking the most selective CSR column when indexed,
    /// honouring `row_cap` pushdown for `LIMIT`/`OFFSET`.
    #[allow(clippy::too_many_arguments)]
    fn execute_triple_scan(
        &self,
        subject: u64,
        predicate: u64,
        object: u64,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        if let Some(idx) = self.index {
            let mut best: Option<&[usize]> = None;
            if let Some(s) = Self::effective_bound(subject, ctx, row) {
                best = Some(idx.rows_by_subject(s));
            }
            if let Some(p) = Self::effective_bound(predicate, ctx, row) {
                let rows = idx.rows_by_predicate(p);
                if best.is_none_or(|b| rows.len() < b.len()) {
                    best = Some(rows);
                }
            }
            if let Some(o) = Self::effective_bound(object, ctx, row) {
                let rows = idx.rows_by_object(o);
                if best.is_none_or(|b| rows.len() < b.len()) {
                    best = Some(rows);
                }
            }
            if let Some(candidates) = best {
                for &qi in candidates {
                    if Self::cap_reached(results, start_len, row_cap) {
                        break;
                    }
                    let quin = &self.quins[qi];
                    let mut candidate = *row;
                    if !bind_var(&mut candidate, subject, quin.subject, ctx)
                        || !bind_var(&mut candidate, predicate, quin.predicate, ctx)
                        || !bind_var(&mut candidate, object, quin.object, ctx)
                    {
                        continue;
                    }
                    results.push(candidate);
                }
                return Ok(results.len() > start_len);
            }
        }
        for quin in self.quins {
            if Self::cap_reached(results, start_len, row_cap) {
                break;
            }
            let mut candidate = *row;
            if !bind_var(&mut candidate, subject, quin.subject, ctx)
                || !bind_var(&mut candidate, predicate, quin.predicate, ctx)
                || !bind_var(&mut candidate, object, quin.object, ctx)
            {
                continue;
            }
            results.push(candidate);
        }
        Ok(results.len() > start_len)
    }

    /// Build a one-shot `FxHashMap<virtual_id, [s, p, o]>` (preserving first-match semantics).
    fn build_star_component_map(&self) -> FxHashMap<u64, [u64; 3]> {
        let mut map: FxHashMap<u64, [u64; 3]> =
            FxHashMap::with_capacity_and_hasher(self.quins.len(), FxBuildHasher::default());
        for quin in self.quins {
            let vid = generate_embedded_triple_id(quin.subject, quin.predicate, quin.object);
            map.entry(vid)
                .or_insert([quin.subject, quin.predicate, quin.object]);
        }
        map
    }

    /// RDF-Star triple scan using a lazy one-shot `FxHashMap` (O(N), eliminating O(N²)).
    #[allow(clippy::too_many_arguments)]
    fn execute_star_triple_scan(
        &self,
        inner_subject: u64,
        inner_predicate: u64,
        inner_object: u64,
        outer_predicate: u64,
        outer_object: u64,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let mut star_map: Option<FxHashMap<u64, [u64; 3]>> = None;
        for quin in self.quins {
            if !is_virtual_id(quin.subject) {
                continue;
            }
            let mut candidate = *row;
            if !bind_var(&mut candidate, outer_predicate, quin.predicate, ctx) {
                continue;
            }
            if !bind_var(&mut candidate, outer_object, quin.object, ctx) {
                continue;
            }

            if let (Some(s), Some(p), Some(o)) = (
                term_is_var(inner_subject, ctx),
                term_is_var(inner_predicate, ctx),
                term_is_var(inner_object, ctx),
            ) {
                let map = star_map.get_or_insert_with(|| self.build_star_component_map());
                if let Some(&components) = map.get(&quin.subject) {
                    candidate.set(s, components[0]);
                    candidate.set(p, components[1]);
                    candidate.set(o, components[2]);
                    results.push(candidate);
                }
            } else {
                let expected_vid = generate_embedded_triple_id(
                    if term_is_var(inner_subject, ctx).is_some() {
                        0
                    } else {
                        inner_subject
                    },
                    if term_is_var(inner_predicate, ctx).is_some() {
                        0
                    } else {
                        inner_predicate
                    },
                    if term_is_var(inner_object, ctx).is_some() {
                        0
                    } else {
                        inner_object
                    },
                );
                if quin.subject == expected_vid
                    && bind_var(&mut candidate, outer_predicate, quin.predicate, ctx)
                    && bind_var(&mut candidate, outer_object, quin.object, ctx)
                {
                    results.push(candidate);
                }
            }
        }
        Ok(!results.is_empty())
    }

    /// True open-addressed FxHash join built on the smaller input side (`O(|L| + |R|)` expected),
    /// handling unbound join keys explicitly and honouring `row_cap` pushdown.
    #[allow(clippy::too_many_arguments)]
    fn execute_hash_join(
        &self,
        left: OperatorId,
        right: OperatorId,
        join_var: VariableId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        _row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        let mut left_results = Vec::new();
        let mut left_row = BindingRow::new();
        self.execute_operator(left, plan, ctx, &mut left_row, &mut left_results)?;
        if left_results.is_empty() {
            return Ok(false);
        }

        let mut right_results = Vec::new();
        let mut right_row = BindingRow::new();
        self.execute_operator(right, plan, ctx, &mut right_row, &mut right_results)?;
        if right_results.is_empty() {
            return Ok(false);
        }

        let (build, probe) = if left_results.len() <= right_results.len() {
            (&left_results, &right_results)
        } else {
            (&right_results, &left_results)
        };
        let jv = join_var as usize;
        let cap = (build.len().saturating_mul(2)).max(16).next_power_of_two();
        let mask = cap - 1;
        let mut table = vec![u32::MAX; cap];
        let mut build_unbound: Vec<u32> = Vec::new();

        for (idx, b_row) in build.iter().enumerate() {
            if let Some(key) = b_row.slots[jv] {
                let mut b = fx_hash_u64(key) & mask;
                while table[b] != u32::MAX {
                    b = (b + 1) & mask;
                }
                table[b] = idx as u32;
            } else {
                build_unbound.push(idx as u32);
            }
        }

        let emit = |a: &BindingRow, b: &BindingRow, out: &mut Vec<BindingRow>| {
            for k in 0..MAX_BINDINGS {
                if let (Some(x), Some(y)) = (a.slots[k], b.slots[k]) {
                    if x != y {
                        return;
                    }
                }
            }
            let mut joined = BindingRow::new();
            for k in 0..MAX_BINDINGS {
                joined.slots[k] = a.slots[k].or(b.slots[k]);
            }
            out.push(joined);
        };

        'probe: for p_row in probe {
            if let Some(key) = p_row.slots[jv] {
                let mut b = fx_hash_u64(key) & mask;
                while table[b] != u32::MAX {
                    let b_row = &build[table[b] as usize];
                    if b_row.slots[jv] == Some(key) {
                        emit(b_row, p_row, results);
                        if Self::cap_reached(results, start_len, row_cap) {
                            break 'probe;
                        }
                    }
                    b = (b + 1) & mask;
                }
                for &ui in &build_unbound {
                    emit(&build[ui as usize], p_row, results);
                    if Self::cap_reached(results, start_len, row_cap) {
                        break 'probe;
                    }
                }
            } else {
                for b_row in build {
                    emit(b_row, p_row, results);
                    if Self::cap_reached(results, start_len, row_cap) {
                        break 'probe;
                    }
                }
            }
        }

        Ok(results.len() > start_len)
    }

    /// Nested-loop join — compatible cross-product with `row_cap` pushdown.
    #[allow(clippy::too_many_arguments)]
    fn execute_nested_loop_join(
        &self,
        left: OperatorId,
        right: OperatorId,
        _join_var: VariableId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        _row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        let mut left_results = Vec::new();
        let mut left_row = BindingRow::new();
        self.execute_operator(left, plan, ctx, &mut left_row, &mut left_results)?;
        if left_results.is_empty() {
            return Ok(false);
        }

        let mut right_results = Vec::new();
        let mut right_row = BindingRow::new();
        self.execute_operator(right, plan, ctx, &mut right_row, &mut right_results)?;
        if right_results.is_empty() {
            return Ok(false);
        }

        'outer: for l in &left_results {
            for r in &right_results {
                let mut compatible = true;
                for i in 0..MAX_BINDINGS {
                    if let (Some(a), Some(b)) = (l.slots[i], r.slots[i]) {
                        if a != b {
                            compatible = false;
                            break;
                        }
                    }
                }

                if compatible {
                    let mut joined = BindingRow::new();
                    for i in 0..MAX_BINDINGS {
                        joined.slots[i] = l.slots[i].or(r.slots[i]);
                    }
                    results.push(joined);
                    if Self::cap_reached(results, start_len, row_cap) {
                        break 'outer;
                    }
                }
            }
        }

        Ok(results.len() > start_len)
    }

    /// FILTER — evaluate the expression per row, stopping early when `row_cap` is hit.
    #[allow(clippy::too_many_arguments)]
    fn execute_filter(
        &self,
        input: OperatorId,
        expression: ExpressionId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        let mut input_results = Vec::new();
        self.execute_operator(input, plan, ctx, row, &mut input_results)?;

        for input_row in input_results {
            if Self::cap_reached(results, start_len, row_cap) {
                break;
            }
            if self.eval_filter_bool(expression, ctx, &input_row)? {
                results.push(input_row);
            }
        }

        Ok(results.len() > start_len)
    }

    /// True iff the expression subtree contains an `EXISTS`/`NOT EXISTS` node
    /// (walking the boolean-combinator arms only — enough to route `&&`/`||`/`!`
    /// through `eval_filter_bool`; an EXISTS anywhere else falls through to the
    /// value evaluator, which rejects it honestly).
    fn expr_contains_exists(expr_id: ExpressionId, ctx: &SparqlQueryContext) -> bool {
        match ctx.expressions.get(expr_id as usize) {
            Some(Expression::Exists { .. }) => true,
            Some(Expression::UnaryOp { expr, .. }) => Self::expr_contains_exists(*expr, ctx),
            Some(Expression::BinaryOp { left, right, .. }) => {
                Self::expr_contains_exists(*left, ctx) || Self::expr_contains_exists(*right, ctx)
            }
            _ => false,
        }
    }

    /// Evaluate `EXISTS { pattern }` for the current row: plan the inner group,
    /// execute it seeded with the row's bindings (pre-bound variables act as the
    /// SPARQL substitution μ), and report whether ≥1 solution exists.
    fn eval_exists(
        &self,
        pattern: PatternId,
        ctx: &SparqlQueryContext,
        row: &BindingRow,
    ) -> Result<bool, String> {
        let mut sub_plan = ExecutionPlan::new();
        let op = QueryPlanner::plan_pattern(pattern, ctx, &mut sub_plan)?;
        sub_plan.root_operator = op;
        let mut seed = *row;
        let mut local = Vec::new();
        self.execute_operator(op, &sub_plan, ctx, &mut seed, &mut local)?;
        Ok(!local.is_empty())
    }

    /// Evaluate a FILTER/HAVING constraint to a boolean, resolving `EXISTS`/`NOT
    /// EXISTS` (which need graph access) at the top level and within `&&`/`||`/`!`
    /// combinators, and delegating everything else to the value evaluator.
    fn eval_filter_bool(
        &self,
        expr_id: ExpressionId,
        ctx: &SparqlQueryContext,
        row: &BindingRow,
    ) -> Result<bool, String> {
        let expr = *ctx
            .expressions
            .get(expr_id as usize)
            .ok_or("Expression ID out of bounds")?;
        match expr {
            Expression::Exists { pattern, negated } => {
                Ok(self.eval_exists(pattern, ctx, row)? ^ negated)
            }
            Expression::UnaryOp {
                op: UnaryOp::Not,
                expr,
            } if Self::expr_contains_exists(expr, ctx) => {
                Ok(!self.eval_filter_bool(expr, ctx, row)?)
            }
            Expression::BinaryOp {
                op: BinaryOp::And,
                left,
                right,
            } if Self::expr_contains_exists(left, ctx)
                || Self::expr_contains_exists(right, ctx) =>
            {
                Ok(self.eval_filter_bool(left, ctx, row)?
                    && self.eval_filter_bool(right, ctx, row)?)
            }
            Expression::BinaryOp {
                op: BinaryOp::Or,
                left,
                right,
            } if Self::expr_contains_exists(left, ctx)
                || Self::expr_contains_exists(right, ctx) =>
            {
                Ok(self.eval_filter_bool(left, ctx, row)?
                    || self.eval_filter_bool(right, ctx, row)?)
            }
            _ => {
                let r =
                    ExpressionEvaluator::evaluate_with_resolver(expr_id, ctx, row, self.resolver)?;
                Ok(r.as_bool())
            }
        }
    }

    /// BIND — evaluate the expression and assign it to the target variable slot in each row.
    #[allow(clippy::too_many_arguments)]
    fn execute_bind(
        &self,
        input: OperatorId,
        var: VariableId,
        expression: ExpressionId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let mut input_results = Vec::new();
        self.execute_operator_capped(input, plan, ctx, row, &mut input_results, row_cap)?;

        for mut input_row in input_results {
            match ExpressionEvaluator::evaluate_with_resolver(
                expression,
                ctx,
                &input_row,
                self.resolver,
            ) {
                Ok(EvalResult::Numeric(n)) | Ok(EvalResult::Iri(n)) | Ok(EvalResult::String(n)) => {
                    input_row.set(var, n);
                }
                Ok(EvalResult::Boolean(b)) => {
                    input_row.set(var, b as u64);
                }
                Ok(EvalResult::Float(f)) => {
                    input_row.set(var, f.to_bits());
                }
                Err(_) => {}
            }
            results.push(input_row);
        }

        Ok(!results.is_empty())
    }

    /// PROJECT — keep only the listed variable slots in each row, forwarding `row_cap`.
    #[allow(clippy::too_many_arguments)]
    fn execute_project(
        &self,
        input: OperatorId,
        vars: [VariableId; MAX_VARIABLES],
        var_count: u8,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
        row_cap: Option<usize>,
    ) -> Result<bool, String> {
        let mut input_results = Vec::new();
        self.execute_operator_capped(input, plan, ctx, row, &mut input_results, row_cap)?;
        for in_row in input_results {
            let mut projected = BindingRow::new();
            for &v in vars.iter().take(var_count as usize) {
                if let Some(val) = in_row.get(v) {
                    projected.set(v, val);
                }
            }
            results.push(projected);
        }
        Ok(!results.is_empty())
    }

    /// LIMIT/OFFSET — push `offset + limit` cap down into non-blocking upstream operators.
    fn execute_limit(
        &self,
        input: OperatorId,
        limit: u64,
        offset: u64,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let start = offset as usize;
        let row_cap = if limit == u64::MAX {
            None
        } else {
            Some(start.saturating_add(limit as usize))
        };
        let mut all_results = Vec::new();
        self.execute_operator_capped(input, plan, ctx, row, &mut all_results, row_cap)?;

        let end = match row_cap {
            None => all_results.len(),
            Some(cap) => cap.min(all_results.len()),
        };

        if start < all_results.len() {
            results.extend_from_slice(&all_results[start..end]);
        }

        Ok(!results.is_empty())
    }

    /// ORDER BY — sort rows on the sort-key slots (stable,
    /// deterministic tie-break).
    fn execute_sort(
        &self,
        input: OperatorId,
        order_by: &[ExpressionId; MAX_ORDER_CONDITIONS],
        order_count: u8,
        ascending: &[bool; MAX_ORDER_CONDITIONS],
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        self.execute_operator(input, plan, ctx, row, results)?;

        // Sort in-place using the order_by expressions
        let slice = &mut results[start_len..];

        slice.sort_unstable_by(|a, b| {
            for i in 0..order_count as usize {
                let expr = order_by[i];
                let asc = ascending[i];

                let val_a =
                    ExpressionEvaluator::evaluate_with_resolver(expr, ctx, a, self.resolver)
                        .unwrap_or(crate::sparql_filter::EvalResult::Numeric(0));
                let val_b =
                    ExpressionEvaluator::evaluate_with_resolver(expr, ctx, b, self.resolver)
                        .unwrap_or(crate::sparql_filter::EvalResult::Numeric(0));

                let cmp = val_a.total_cmp(&val_b);
                if cmp != std::cmp::Ordering::Equal {
                    return if asc { cmp } else { cmp.reverse() };
                }
            }
            std::cmp::Ordering::Equal
        });

        Ok(!results.is_empty())
    }

    /// UNION — concatenate both operands' result rows.
    fn execute_union(
        &self,
        left: OperatorId,
        right: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let _start_len = results.len();

        // Execute left
        self.execute_operator(left, plan, ctx, row, results)?;

        // Execute right
        self.execute_operator(right, plan, ctx, row, results)?;

        // SPARQL UNION is a multiset union (bag union), so no deduplication is needed.

        Ok(!results.is_empty())
    }

    /// OPTIONAL / left join — emit left rows with right-side
    /// bindings where they join, unbound otherwise.
    fn execute_optional(
        &self,
        left: OperatorId,
        right: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        // Execute left pattern
        let mut left_results = Vec::new();
        let mut right_results = Vec::new();
        self.execute_operator(left, plan, ctx, row, &mut left_results)?;

        // For each left result, try to execute right pattern
        for left_result in left_results {
            right_results.clear();
            let mut right_row = left_result; // Copy left bindings
            let right_matched =
                self.execute_operator(right, plan, ctx, &mut right_row, &mut right_results)?;

            if right_matched && !right_results.is_empty() {
                // Right pattern matched - combine bindings
                results.extend_from_slice(&right_results);
            } else {
                // Right pattern didn't match - keep left result with NULL for right variables
                results.push(left_result);
            }
        }

        Ok(!results.is_empty())
    }

    /// SPARQL 1.1 MINUS (anti-join). Both sides are evaluated; a left solution
    /// is removed iff some right solution is **compatible** with it AND the two
    /// **share at least one bound variable** (the domain-intersection rule that
    /// distinguishes MINUS from NOT EXISTS — MINUS over disjoint domains removes
    /// nothing).
    fn execute_anti_join(
        &self,
        left: OperatorId,
        right: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let mut left_results = Vec::new();
        self.execute_operator(left, plan, ctx, row, &mut left_results)?;

        // The right side is evaluated independently (fresh bindings).
        let mut right_results = Vec::new();
        let mut right_row = BindingRow::new();
        self.execute_operator(right, plan, ctx, &mut right_row, &mut right_results)?;

        for l in left_results {
            let excluded = right_results.iter().any(|r| {
                let mut compatible = true;
                let mut shares = false;
                for k in 0..MAX_BINDINGS {
                    if let (Some(a), Some(b)) = (l.slots[k], r.slots[k]) {
                        shares = true;
                        if a != b {
                            compatible = false;
                            break;
                        }
                    }
                }
                compatible && shares
            });
            if !excluded {
                results.push(l);
            }
        }

        Ok(!results.is_empty())
    }

    /// Execute a sub-`SELECT`: evaluate the stored subquery independently, then
    /// join each of its projected solutions with the current bindings on shared
    /// variables (a solution incompatible on any shared, differently-bound
    /// variable is dropped). Only the sub-select's projected variables are
    /// visible here — its internal variables were removed by its own projection.
    fn execute_sub_select(
        &self,
        query_id: u16,
        ctx: &SparqlQueryContext,
        row: &BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let subquery = *ctx
            .subqueries
            .get(query_id as usize)
            .ok_or("Subquery ID out of bounds")?;
        let sub_plan = QueryPlanner::plan(&subquery, ctx)?;
        let sub_rows = self.execute(&sub_plan, ctx)?;

        for sub_row in sub_rows {
            let mut merged = *row;
            let mut compatible = true;
            for var in 0..ctx.variable_count as VariableId {
                if let Some(v) = sub_row.get(var) {
                    match merged.get(var) {
                        Some(existing) if existing != v => {
                            compatible = false;
                            break;
                        }
                        _ => merged.set(var, v),
                    }
                }
            }
            if compatible {
                results.push(merged);
            }
        }
        Ok(!results.is_empty())
    }

    /// DISTINCT — deduplicate rows by bound-slot equality.
    fn execute_distinct(
        &self,
        input: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let start_len = results.len();
        self.execute_operator(input, plan, ctx, row, results)?;

        let slice = &mut results[start_len..];
        slice.sort_unstable();

        if results.len() > start_len {
            let mut write_idx = start_len + 1;
            for read_idx in (start_len + 1)..results.len() {
                if results[read_idx] != results[write_idx - 1] {
                    results[write_idx] = results[read_idx];
                    write_idx += 1;
                }
            }
            results.truncate(write_idx);
        }

        Ok(!results.is_empty())
    }

    /// GROUP BY — partition rows by key slots and evaluate
    /// aggregates per group.
    fn execute_group_by(
        &self,
        input: OperatorId,
        group_vars: [VariableId; MAX_VARIABLES],
        group_var_count: u8,
        aggregates: [crate::sparql_planner::AggregateSpec; 16],
        aggregate_count: u8,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let mut all_results = Vec::new();
        self.execute_operator(input, plan, ctx, row, &mut all_results)?;

        // Group results by group variables
        let mut agg_ctx = AggregationContext::new(&aggregates, aggregate_count);

        for result in &all_results {
            let mut key = GroupKey::new();
            for i in 0..group_var_count as usize {
                let var_id = group_vars[i];
                if let Some(value) = result.get(var_id) {
                    key.set(var_id, value);
                }
            }

            let group_idx = agg_ctx.find_or_create_group(key)?;
            agg_ctx.add_values_to_group(group_idx, result);
        }

        // Convert groups to binding rows
        for i in 0..agg_ctx.group_count as usize {
            let (key, accumulators) = &agg_ctx.groups[i];
            let mut result_row = BindingRow::new();
            for j in 0..key.var_count as usize {
                result_row.slots[j] = Some(key.values[j]);
            }

            // Write aggregate results to output variables
            for j in 0..aggregate_count as usize {
                if let Some(result_val) = accumulators[j].get_result() {
                    let out_var = aggregates[j].output_var;
                    result_row.slots[out_var as usize] = Some(result_val);
                }
            }
            results.push(result_row);
        }

        Ok(!results.is_empty())
    }

    /// HAVING — filter grouped rows by the post-aggregation
    /// expression.
    fn execute_having(
        &self,
        input: OperatorId,
        expression: ExpressionId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let mut all_results = Vec::new();
        self.execute_operator(input, plan, ctx, row, &mut all_results)?;

        // Filter results based on HAVING expression (EXISTS-aware, like FILTER).
        for result in all_results {
            if self.eval_filter_bool(expression, ctx, &result)? {
                results.push(result);
            }
        }

        Ok(!results.is_empty())
    }

    /// Property-path traversal — sequence/alternative/one-or-more
    /// over the quin graph (bounded visited set).
    fn execute_property_path(
        &self,
        subject: u64,
        path_id: PathId,
        object: u64,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let path = ctx
            .paths
            .get(path_id as usize)
            .ok_or("Path ID out of bounds")?;

        match path {
            crate::sparql_ast::Path::Predicate(pred) => {
                // Simple predicate - same as triple scan
                self.execute_triple_scan(subject, *pred, object, ctx, row, results, None)
            }
            crate::sparql_ast::Path::Inverse(inner_id) => {
                // Inverse - swap subject and object
                self.execute_property_path(object, *inner_id, subject, ctx, row, results)
            }
            crate::sparql_ast::Path::Sequence { left, right } => {
                // Sequence - execute left then right
                let mut intermediate_results = Vec::new();
                self.execute_property_path(subject, *left, 0, ctx, row, &mut intermediate_results)?;

                for inter_result in intermediate_results {
                    let intermediate_val = inter_result.slots[0].unwrap_or(0);
                    self.execute_property_path(
                        intermediate_val,
                        *right,
                        object,
                        ctx,
                        row,
                        results,
                    )?;
                }
                Ok(!results.is_empty())
            }
            crate::sparql_ast::Path::Alternative { left, right } => {
                // Alternation - execute left OR right
                let mut left_results = Vec::new();
                let mut right_results = Vec::new();

                self.execute_property_path(subject, *left, object, ctx, row, &mut left_results)?;
                self.execute_property_path(subject, *right, object, ctx, row, &mut right_results)?;

                results.extend_from_slice(&left_results);
                results.extend_from_slice(&right_results);
                Ok(!results.is_empty())
            }
            crate::sparql_ast::Path::ZeroOrMore(inner_id) => {
                // Kleene star `*`: the FULL reflexive-transitive closure of the inner
                // path from `subject`, computed as a cycle-safe fixpoint (not a fixed
                // hop limit). `subject` itself matches the zero-length path.
                let mut reached = self.path_transitive_hops(subject, *inner_id, ctx, row)?;
                reached.insert(subject);
                Self::emit_path_nodes(reached, object, results);
                Ok(!results.is_empty())
            }
            crate::sparql_ast::Path::OneOrMore(inner_id) => {
                // `+`: the FULL (non-reflexive) transitive closure of the inner path from
                // `subject`, cycle-safe. `subject` is included only if a cycle reaches it
                // back via ≥1 hop.
                let reached = self.path_transitive_hops(subject, *inner_id, ctx, row)?;
                Self::emit_path_nodes(reached, object, results);
                Ok(!results.is_empty())
            }
            crate::sparql_ast::Path::ZeroOrOne(inner_id) => {
                // Zero or one - either direct or via path
                // Direct match
                if subject == object {
                    let mut direct_row = BindingRow::new();
                    direct_row.slots[0] = Some(subject);
                    results.push(direct_row);
                }

                // Via path
                self.execute_property_path(subject, *inner_id, object, ctx, row, results)
            }
        }
    }

    /// Nodes reachable from `subject` via **one or more** applications of the inner
    /// property path — the full transitive closure, made cycle-safe by expanding each
    /// node at most once. Replaces the former fixed "up to 3 hops" truncation, which
    /// silently returned incomplete results for longer paths.
    fn path_transitive_hops(
        &self,
        subject: u64,
        path_id: PathId,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
    ) -> Result<std::collections::HashSet<u64>, String> {
        use std::collections::HashSet;
        let mut reached: HashSet<u64> = HashSet::new();
        let mut expanded: HashSet<u64> = HashSet::new();
        let mut frontier: Vec<u64> = vec![subject];
        while let Some(node) = frontier.pop() {
            if !expanded.insert(node) {
                continue; // cycle guard: expand each node's out-edges at most once
            }
            let mut hops = Vec::new();
            self.execute_property_path(node, path_id, 0, ctx, row, &mut hops)?;
            for hop in hops {
                let next = hop.slots[0].unwrap_or(0);
                reached.insert(next);
                frontier.push(next);
            }
        }
        Ok(reached)
    }

    /// Emit a one-binding row (slot 0 = node) for each reachable node matching `object`
    /// (`object == 0` = unbound → emit all).
    fn emit_path_nodes(
        nodes: impl IntoIterator<Item = u64>,
        object: u64,
        results: &mut Vec<BindingRow>,
    ) {
        for node in nodes {
            if object == 0 || node == object {
                let mut r = BindingRow::new();
                r.slots[0] = Some(node);
                results.push(r);
            }
        }
    }

    /// GRAPH — execute the inner pattern constrained to the named
    /// graph's context field.
    fn execute_graph(
        &self,
        graph_var_or_id: u64,
        inner: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        // GRAPH ?g { … } — the graph term is a variable. Enumerate every named
        // graph (distinct non-default context), evaluate the inner pattern within
        // it, and bind ?g to that graph IRI on each resulting solution.
        if let Some(graph_var) = term_is_var(graph_var_or_id, ctx) {
            let mut seen_ctx: HashSet<u64, FxBuildHasher> = HashSet::default();
            let mut contexts: Vec<u64> = Vec::new();
            for q in self.quins {
                if q.context != 0 && seen_ctx.insert(q.context) {
                    contexts.push(q.context);
                }
            }

            let mut matched = false;
            for gctx in contexts {
                let graph_quins = crate::query_engine::filter_by_context(self.quins, gctx);
                if graph_quins.is_empty() {
                    continue;
                }
                let temp_executor = QueryExecutor {
                    quins: &graph_quins,
                    resolver: self.resolver,
                    index: None,
                };
                let mut seed = *row;
                seed.set(graph_var, gctx);
                let mut local = Vec::new();
                if temp_executor.execute_operator(inner, plan, ctx, &mut seed, &mut local)? {
                    matched = true;
                }
                for mut r in local {
                    r.set(graph_var, gctx);
                    results.push(r);
                }
            }
            return Ok(matched);
        }

        let graph_id = graph_var_or_id;
        let graph_quins = crate::query_engine::filter_by_context(self.quins, graph_id);
        if graph_quins.is_empty() {
            return Ok(false);
        }

        let temp_executor = QueryExecutor {
            quins: &graph_quins,
            resolver: self.resolver,
            index: None,
        };
        temp_executor.execute_operator(inner, plan, ctx, row, results)
    }

    /// SERVICE — execute federated SPARQL pattern.
    ///
    /// Validates the endpoint DID. If the endpoint targets the local node context,
    /// it evaluates against local quins. For remote endpoints, it fails closed with an
    /// honest error unless dispatched through a configured `FederatedQueryHandler`.
    fn execute_service(
        &self,
        endpoint_did_id: u64,
        inner: OperatorId,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        // Check if DID has 0x8 prefix (identity recognition)
        let is_did = (endpoint_did_id & 0x8000_0000_0000_0000) != 0;

        if !is_did {
            return Err("Invalid DID: missing 0x8 prefix".to_string());
        }

        // Check if endpoint is local node selfhood / default graph context
        let is_local = endpoint_did_id == 0x8000_0000_0000_0000
            || self
                .quins
                .first()
                .is_some_and(|q| q.context == (endpoint_did_id & 0x7FFF_FFFF_FFFF_FFFF));

        if is_local {
            self.execute_operator(inner, plan, ctx, row, results)
        } else {
            Err(format!(
                "SPARQL SERVICE federation to remote endpoint DID 0x{:016x} is not wired to local executor (fails closed; use FederatedQueryHandler with configured endpoint URL)",
                endpoint_did_id
            ))
        }
    }

    /// AS OF / AT TIME — execute the inner pattern, then keep rows
    /// whose subject satisfies the PROV-O temporal constraint at
    /// `timestamp_ms` (open-world: unannotated subjects pass).
    fn execute_as_of(
        &self,
        input: OperatorId,
        timestamp_ms: u64,
        mode: TemporalMode,
        plan: &ExecutionPlan,
        ctx: &SparqlQueryContext,
        row: &mut BindingRow,
        results: &mut Vec<BindingRow>,
    ) -> Result<bool, String> {
        let mut inner_results = Vec::new();
        self.execute_operator(input, plan, ctx, row, &mut inner_results)?;

        for candidate in inner_results {
            let subject_opt = candidate.slots.iter().find_map(|s| *s);
            let passes = if let Some(subject) = subject_opt {
                self.check_temporal_constraint(subject, timestamp_ms, mode)
            } else {
                true
            };
            if passes {
                results.push(candidate);
            }
        }
        Ok(!results.is_empty())
    }

    /// Check whether `subject` satisfies the temporal constraint at `timestamp_ms`.
    ///
    /// Queries T_CONTEXT PROV-O quins for the subject.  Open-world assumption: if no
    /// temporal annotation is present, the quin is included.
    fn check_temporal_constraint(
        &self,
        subject: u64,
        timestamp_ms: u64,
        mode: TemporalMode,
    ) -> bool {
        use crate::kml_bridge::T_CONTEXT;
        use crate::sparql_filter::prov_predicates;

        match mode {
            TemporalMode::AsOf => {
                let gen_time = self
                    .quins
                    .iter()
                    .find(|q| {
                        q.subject == subject
                            && q.predicate == prov_predicates::GENERATED_AT_TIME
                            && q.context == T_CONTEXT
                    })
                    .map(|q| q.object);
                gen_time.map(|t| t <= timestamp_ms).unwrap_or(true)
            }
            TemporalMode::AtTime => {
                let start = self
                    .quins
                    .iter()
                    .find(|q| {
                        q.subject == subject
                            && q.predicate == prov_predicates::STARTED_AT_TIME
                            && q.context == T_CONTEXT
                    })
                    .map(|q| q.object);
                let end = self
                    .quins
                    .iter()
                    .find(|q| {
                        q.subject == subject
                            && q.predicate == prov_predicates::ENDED_AT_TIME
                            && q.context == T_CONTEXT
                    })
                    .map(|q| q.object);
                start.map(|t| t <= timestamp_ms).unwrap_or(true)
                    && end.map(|t| timestamp_ms <= t).unwrap_or(true)
            }
        }
    }
}

/// Unpack an embedded triple and map its components to variable indices in a BindingRow.
pub fn unpack_virtual_triple(
    virtual_id: u64,
    lexicon: &crate::q42_lex::Q42LexMmap<'_>,
    row: &mut crate::sparql_ast::BindingRow,
    s_var_idx: Option<u8>,
    p_var_idx: Option<u8>,
    o_var_idx: Option<u8>,
) -> Result<(), String> {
    if let Some([s_id, p_id, o_id]) = lexicon.lookup_embedded_triple(virtual_id) {
        if let Some(s_idx) = s_var_idx {
            row.slots[s_idx as usize] = Some(s_id);
        }
        if let Some(p_idx) = p_var_idx {
            row.slots[p_idx as usize] = Some(p_id);
        }
        if let Some(o_idx) = o_var_idx {
            row.slots[o_idx as usize] = Some(o_id);
        }
        Ok(())
    } else {
        Err("Virtual ID not found in lexicon or invalid".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_executor_creation() {
        let quins = vec![];
        let executor = QueryExecutor::new(&quins);
        assert_eq!(executor.quins.len(), 0);
    }

    #[test]
    fn test_execute_empty_plan() {
        let quins = vec![];
        let executor = QueryExecutor::new(&quins);
        let plan = ExecutionPlan::new();
        let ctx = SparqlQueryContext::new();

        let result = executor.execute(&plan, &ctx);
        // Should fail because root operator is invalid
        assert!(result.is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn range_triple_page_uses_q42_bidx_without_resident_graph() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("range.q42");
        let quin = NQuin {
            subject: 101,
            predicate: 202,
            object: 303,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        crate::q42_volume::write_unified_volume(
            &path,
            &std::collections::HashMap::new(),
            &[(quin.object, quin.object)],
            &[vec![quin]],
        )
        .unwrap();
        let source = crate::q42_volume::LocalFileRangeSource::open(&path).unwrap();
        let volume = crate::q42_volume::Q42RangeVolume::open(source).unwrap();
        let context = SparqlQueryContext::new();
        let mut compressed = [0u8; crate::q42_volume::MAX_COMPRESSED_SUPERBLOCK_SIZE];
        let mut decoded = [0u8; crate::q42_volume::SUPERBLOCK_SIZE];
        let mut quins = [NQuin::default(); 1];
        let mut rows = [BindingRow::default(); 1];
        let page = execute_range_triple_page_into(
            &volume,
            quin.subject,
            quin.predicate,
            quin.object,
            None,
            &context,
            &BindingRow::default(),
            Q42RangeSparqlCursor::default(),
            &mut compressed,
            &mut decoded,
            &mut quins,
            &mut rows,
        )
        .unwrap();
        assert_eq!(page.returned, 1);
        assert_eq!(rows[0].slots[0], None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn range_nested_loop_join_resumes_without_a_resident_graph() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("range-join.q42");
        let left = NQuin {
            subject: 10,
            predicate: 20,
            object: 30,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        let right = NQuin {
            subject: 30,
            predicate: 40,
            object: 50,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        crate::q42_volume::write_unified_volume(
            &path,
            &std::collections::HashMap::new(),
            &[(left.object, right.object)],
            &[vec![left, right]],
        )
        .unwrap();
        let source = crate::q42_volume::LocalFileRangeSource::open(&path).unwrap();
        let volume = crate::q42_volume::Q42RangeVolume::open(source).unwrap();
        let mut context = SparqlQueryContext::new();
        context.variable_count = 1;
        let plan = Q42RangeNestedLoopJoinPlan {
            left: Q42RangeTriplePattern {
                subject: left.subject,
                predicate: left.predicate,
                object: 0,
            },
            right: Q42RangeTriplePattern {
                subject: 0,
                predicate: right.predicate,
                object: right.object,
            },
        };
        let mut compressed = [0u8; crate::q42_volume::MAX_COMPRESSED_SUPERBLOCK_SIZE];
        let mut decoded = [0u8; crate::q42_volume::SUPERBLOCK_SIZE];
        let mut quins = [NQuin::default(); 1];
        let mut left_rows = [BindingRow::default(); 1];
        let mut right_rows = [BindingRow::default(); 1];
        let mut out = [BindingRow::default(); 1];
        let mut state = Q42RangeNestedLoopJoinState::default();

        let first = execute_range_nested_loop_join_page_into(
            &volume,
            plan,
            &context,
            &mut state,
            &mut compressed,
            &mut decoded,
            &mut quins,
            &mut left_rows,
            &mut right_rows,
            &mut out,
        )
        .unwrap();
        assert_eq!(first.returned, 1);
        assert_eq!(out[0].slots[0], Some(right.subject));
        assert!(!first.done);

        let final_page = execute_range_nested_loop_join_page_into(
            &volume,
            plan,
            &context,
            &mut state,
            &mut compressed,
            &mut decoded,
            &mut quins,
            &mut left_rows,
            &mut right_rows,
            &mut out,
        )
        .unwrap();
        assert_eq!(final_page.returned, 0);
        assert!(final_page.done);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn range_volume_set_nested_loop_join_scans_manifest_children() {
        let dir = tempfile::TempDir::new().unwrap();
        let child_path = dir.path().join("child.q42");
        let root_path = dir.path().join("root.q42");
        let left = NQuin {
            subject: 10,
            predicate: 20,
            object: 30,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        let right = NQuin {
            subject: 30,
            predicate: 40,
            object: 50,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        crate::q42_volume::write_unified_volume(
            &child_path,
            &std::collections::HashMap::new(),
            &[(left.object, right.object)],
            &[vec![left, right]],
        )
        .unwrap();
        let manifest = crate::q42_volume::Q42VolumeManifest {
            generation: 1,
            segments: vec![crate::q42_volume::Q42VolumeManifest::segment_from_file(
                &child_path,
                "child.q42".to_string(),
            )
            .unwrap()],
            lexicon_segments: Vec::new(),
        };
        crate::q42_volume::write_volume_root(&root_path, &manifest).unwrap();
        let root_source = crate::q42_volume::LocalFileRangeSource::open(&root_path).unwrap();
        let root = crate::q42_volume::Q42RangeVolume::open(root_source).unwrap();
        let factory = |entry: &crate::q42_volume::Q42VolumeSegment| {
            crate::q42_volume::LocalFileRangeSource::open(&dir.path().join(&entry.locator))
        };
        let volumes = crate::q42_volume::Q42RangeVolumeSet::open_root(&root, &factory).unwrap();
        let mut context = SparqlQueryContext::new();
        context.variable_count = 1;
        let plan = Q42RangeNestedLoopJoinPlan {
            left: Q42RangeTriplePattern {
                subject: left.subject,
                predicate: left.predicate,
                object: 0,
            },
            right: Q42RangeTriplePattern {
                subject: 0,
                predicate: right.predicate,
                object: right.object,
            },
        };
        let mut compressed = [0u8; crate::q42_volume::MAX_COMPRESSED_SUPERBLOCK_SIZE];
        let mut decoded = [0u8; crate::q42_volume::SUPERBLOCK_SIZE];
        let mut quins = [NQuin::default(); 1];
        let mut left_rows = [BindingRow::default(); 1];
        let mut right_rows = [BindingRow::default(); 1];
        let mut out = [BindingRow::default(); 1];
        let mut state = Q42RangeVolumeSetNestedLoopJoinState::default();
        let page = execute_range_volume_set_nested_loop_join_page_into(
            &volumes,
            plan,
            &context,
            &mut state,
            &mut compressed,
            &mut decoded,
            &mut quins,
            &mut left_rows,
            &mut right_rows,
            &mut out,
        )
        .unwrap();
        assert_eq!(page.returned, 1);
        assert_eq!(out[0].slots[0], Some(right.subject));
    }

    #[test]
    fn indexed_executor_hash_join_star_describe_and_limit_pushdown() {
        let p_type = 1001u64;
        let p_link = 1002u64;
        let p_score = 1003u64;
        let p_note = 1004u64;
        let mut quins = Vec::new();
        for i in 0..200u64 {
            let s = 10_000 + i;
            let o = 20_000 + i;
            let mut q1 = NQuin {
                subject: s,
                predicate: p_link,
                object: o,
                context: 0,
                metadata: 0,
                parity: 0,
            };
            q1.recalculate_parity();
            quins.push(q1);
            if i < 40 {
                let mut q2 = NQuin {
                    subject: o,
                    predicate: p_score,
                    object: i * 10,
                    context: 0,
                    metadata: 0,
                    parity: 0,
                };
                q2.recalculate_parity();
                quins.push(q2);
            }
            let mut q3 = NQuin {
                subject: s,
                predicate: p_type,
                object: 999,
                context: 0,
                metadata: 0,
                parity: 0,
            };
            q3.recalculate_parity();
            quins.push(q3);
        }
        // Add RDF-Star annotations referencing the first 32 links.
        for i in 0..32u64 {
            let vid = generate_embedded_triple_id(10_000 + i, p_link, 20_000 + i);
            let mut qs = NQuin {
                subject: vid,
                predicate: p_note,
                object: 500 + i,
                context: 0,
                metadata: 0,
                parity: 0,
            };
            qs.recalculate_parity();
            quins.push(qs);
        }

        let owned_idx = QuinIndex::from_slice(&quins);
        let borrowed_idx = QuinIndexRef::from_slice(&quins);
        let ex_plain = QueryExecutor::new(&quins);
        let ex_owned = QueryExecutor::with_index(&quins, &owned_idx);
        let ex_ref = QueryExecutor::with_index_ref(&borrowed_idx);

        // 1. Asymmetric HashJoin (?s p_link ?o) ⋈ (?o p_score ?v) on var 1 (?o).
        let mut ctx = SparqlQueryContext::new();
        ctx.variable_count = 3;
        let mut plan = ExecutionPlan::new();
        let l = plan
            .add_operator(
                PhysicalOperatorType::TripleScan {
                    subject: 0,
                    predicate: p_link,
                    object: 1,
                },
                0,
            )
            .unwrap();
        let r = plan
            .add_operator(
                PhysicalOperatorType::TripleScan {
                    subject: 1,
                    predicate: p_score,
                    object: 2,
                },
                0,
            )
            .unwrap();
        let hj = plan
            .add_operator(
                PhysicalOperatorType::HashJoin {
                    left: l,
                    right: r,
                    join_var: 1,
                },
                0,
            )
            .unwrap();
        plan.root_operator = hj;
        let mut r_plain = ex_plain.execute(&plan, &ctx).unwrap();
        let mut r_owned = ex_owned.execute(&plan, &ctx).unwrap();
        let mut r_ref = ex_ref.execute(&plan, &ctx).unwrap();
        r_plain.sort_unstable();
        r_owned.sort_unstable();
        r_ref.sort_unstable();
        assert_eq!(r_plain.len(), 40);
        assert_eq!(r_owned, r_plain);
        assert_eq!(r_ref, r_plain);

        // 2. LIMIT/OFFSET pushdown over Project(TripleScan).
        let mut lim_plan = ExecutionPlan::new();
        let scan = lim_plan
            .add_operator(
                PhysicalOperatorType::TripleScan {
                    subject: 0,
                    predicate: p_link,
                    object: 1,
                },
                0,
            )
            .unwrap();
        let mut vars = [0u8; MAX_VARIABLES];
        vars[0] = 0;
        let proj = lim_plan
            .add_operator(
                PhysicalOperatorType::Project {
                    input: scan,
                    vars,
                    var_count: 1,
                },
                0,
            )
            .unwrap();
        lim_plan.root_operator = lim_plan
            .add_operator(
                PhysicalOperatorType::Limit {
                    input: proj,
                    limit: 5,
                    offset: 10,
                },
                0,
            )
            .unwrap();
        let lim_rows = ex_ref.execute(&lim_plan, &ctx).unwrap();
        assert_eq!(lim_rows.len(), 5);
        assert_eq!(lim_rows[0].slots[0], Some(10_010));
        assert_eq!(lim_rows[4].slots[0], Some(10_014));

        // 3. RDF-Star all-var inner triple scan uses one-shot FxHashMap.
        let mut s_ctx = SparqlQueryContext::new();
        s_ctx.variable_count = 4;
        let mut s_plan = ExecutionPlan::new();
        s_plan.root_operator = s_plan
            .add_operator(
                PhysicalOperatorType::StarTripleScan {
                    inner_subject: 0,
                    inner_predicate: 1,
                    inner_object: 2,
                    outer_predicate: p_note,
                    outer_object: 3,
                },
                0,
            )
            .unwrap();
        let star_rows = ex_owned.execute(&s_plan, &s_ctx).unwrap();
        assert_eq!(star_rows.len(), 32);

        // 4. DESCRIBE uses FxHashSet + index subject lookup (O(R + output)).
        let mut describe = DescribeQuery {
            vars_or_ids: [0u64; MAX_VARIABLES],
            var_count: 3,
            root_pattern: None,
        };
        describe.vars_or_ids[0] = 10_005;
        describe.vars_or_ids[1] = 10_006;
        describe.vars_or_ids[2] = 10_005; // duplicate collapsed via FxHashSet
        let d_plain = ex_plain.execute_describe(&ExecutionPlan::new(), &ctx, &describe).unwrap();
        let d_idx = ex_ref.execute_describe(&ExecutionPlan::new(), &ctx, &describe).unwrap();
        assert_eq!(d_plain.len(), 4);
        assert_eq!(d_idx, d_plain);

        // 5. HashJoin handles unbound join_var rows cleanly without dropping matches.
        let mut u_left = NQuin {
            subject: 1,
            predicate: p_link,
            object: 777,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        u_left.recalculate_parity();
        let mut u_right = NQuin {
            subject: 777,
            predicate: p_score,
            object: 888,
            context: 0,
            metadata: 0,
            parity: 0,
        };
        u_right.recalculate_parity();
        let u_quins = [u_left, u_right];
        let mut u_ctx = SparqlQueryContext::new();
        u_ctx.variable_count = 4; // var 3 is unbound in both sides
        let mut u_plan = ExecutionPlan::new();
        let ul = u_plan
            .add_operator(
                PhysicalOperatorType::TripleScan {
                    subject: 0,
                    predicate: p_link,
                    object: 1,
                },
                0,
            )
            .unwrap();
        let ur = u_plan
            .add_operator(
                PhysicalOperatorType::TripleScan {
                    subject: 1,
                    predicate: p_score,
                    object: 2,
                },
                0,
            )
            .unwrap();
        u_plan.root_operator = u_plan
            .add_operator(
                PhysicalOperatorType::HashJoin {
                    left: ul,
                    right: ur,
                    join_var: 3, // unbound on both sides!
                },
                0,
            )
            .unwrap();
        let u_rows = QueryExecutor::new(&u_quins).execute(&u_plan, &u_ctx).unwrap();
        assert_eq!(u_rows.len(), 1);
        assert_eq!(u_rows[0].slots[1], Some(777));
    }

    #[cfg(not(target_arch = "wasm32"))]
    struct CountingRangeSource {
        inner: crate::q42_volume::LocalFileRangeSource,
        reads: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl crate::q42_volume::Q42RangeSource for CountingRangeSource {
        fn length(&self) -> std::io::Result<u64> {
            self.inner.length()
        }

        fn read_range_into(
            &self,
            range: crate::q42_volume::Q42ByteRange,
            out: &mut [u8],
        ) -> std::io::Result<()> {
            self.reads
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.inner.read_range_into(range, out)
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn range_block_nested_join_beats_single_row_rescan_and_matches_hash_join() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("block-join.q42");
        let p_left = 200u64;
        let p_right = 400u64;
        let mut left_block = Vec::new();
        let mut right_block = Vec::new();
        for i in 0..48u64 {
            left_block.push(NQuin {
                subject: 1_000 + i,
                predicate: p_left,
                object: 5_000 + i,
                context: 0,
                metadata: 0,
                parity: 0,
            });
            right_block.push(NQuin {
                subject: 5_000 + i,
                predicate: p_right,
                object: 9_000 + i,
                context: 0,
                metadata: 0,
                parity: 0,
            });
        }
        crate::q42_volume::write_unified_volume(
            &path,
            &std::collections::HashMap::new(),
            &[(5_000, 5_047), (9_000, 9_047)],
            &[left_block, right_block],
        )
        .unwrap();

        let mut ctx = SparqlQueryContext::new();
        ctx.variable_count = 3; // ?s=0, ?mid=1, ?end=2
        let plan = Q42RangeNestedLoopJoinPlan {
            left: Q42RangeTriplePattern {
                subject: 0,
                predicate: p_left,
                object: 1,
            },
            right: Q42RangeTriplePattern {
                subject: 1,
                predicate: p_right,
                object: 2,
            },
        };

        let run_block = |batch: usize| -> (Vec<BindingRow>, usize) {
            let reads = Arc::new(AtomicUsize::new(0));
            let src = CountingRangeSource {
                inner: crate::q42_volume::LocalFileRangeSource::open(&path).unwrap(),
                reads: Arc::clone(&reads),
            };
            let vol = crate::q42_volume::Q42RangeVolume::open(src).unwrap();
            let mut compressed = [0u8; crate::q42_volume::MAX_COMPRESSED_SUPERBLOCK_SIZE];
            let mut decoded = [0u8; crate::q42_volume::SUPERBLOCK_SIZE];
            let mut qbuf = vec![NQuin::default(); batch];
            let mut lrows = vec![BindingRow::default(); batch];
            let mut rrows = vec![BindingRow::default(); batch];
            let mut out = vec![BindingRow::default(); batch.max(64)];
            let mut state = Q42RangeNestedLoopJoinState::default();
            let mut collected = Vec::new();
            loop {
                let page = execute_range_nested_loop_join_page_into(
                    &vol,
                    plan,
                    &ctx,
                    &mut state,
                    &mut compressed,
                    &mut decoded,
                    &mut qbuf,
                    &mut lrows,
                    &mut rrows,
                    &mut out,
                )
                .unwrap();
                collected.extend_from_slice(&out[..page.returned]);
                if page.done {
                    break;
                }
            }
            collected.sort_unstable();
            (collected, reads.load(Ordering::Relaxed))
        };

        let (rows_single, reads_single) = run_block(1);
        let (rows_block, reads_block) = run_block(64);
        assert_eq!(rows_block.len(), 48);
        assert_eq!(rows_block, rows_single);
        assert!(
            reads_block * 10 < reads_single,
            "block-nested join must avoid per-left-row right-volume rescans: block={reads_block}, single={reads_single}"
        );

        // Verify parity with range_hash_join.
        let reads_hj = Arc::new(AtomicUsize::new(0));
        let src_hj = CountingRangeSource {
            inner: crate::q42_volume::LocalFileRangeSource::open(&path).unwrap(),
            reads: Arc::clone(&reads_hj),
        };
        let vol_hj = crate::q42_volume::Q42RangeVolume::open(src_hj).unwrap();
        let hj_plan = crate::sparql_library::range_hash_join::Q42RangeHashJoinPlan {
            left: plan.left,
            right: plan.right,
            join_var: 1,
            projection: [0; MAX_VARIABLES],
            projection_count: 0,
            filters: [0; 8],
            filter_count: 0,
            limit: u64::MAX,
            offset: 0,
        };
        let mut table =
            vec![crate::sparql_library::range_hash_join::Q42RangeHashJoinSlot::default(); 128];
        let mut compressed = [0u8; crate::q42_volume::MAX_COMPRESSED_SUPERBLOCK_SIZE];
        let mut decoded = [0u8; crate::q42_volume::SUPERBLOCK_SIZE];
        let mut qbuf = vec![NQuin::default(); 64];
        let mut probe_rows = vec![BindingRow::default(); 64];
        let mut join_out = vec![BindingRow::default(); 64];
        let mut out = vec![BindingRow::default(); 64];
        let mut state = crate::sparql_library::range_hash_join::Q42RangeHashJoinState::default();
        let mut hj_rows = Vec::new();
        loop {
            let page =
                crate::sparql_library::range_hash_join::execute_range_hash_join_page_into(
                    &vol_hj,
                    hj_plan,
                    &ctx,
                    &mut state,
                    &mut table,
                    &mut compressed,
                    &mut decoded,
                    &mut qbuf,
                    &mut probe_rows,
                    &mut join_out,
                    &mut out,
                )
                .unwrap();
            hj_rows.extend_from_slice(&out[..page.returned]);
            if page.done {
                break;
            }
        }
        hj_rows.sort_unstable();
        let reads_hj_count = reads_hj.load(Ordering::Relaxed);
        eprintln!(
            "range_join read_range_into counts: single={reads_single}, block={reads_block}, hash={reads_hj_count}"
        );
        assert_eq!(hj_rows, rows_block);
        assert!(
            reads_hj_count * 10 < reads_single,
            "range hash join must avoid per-left-row right-volume rescans: hash={reads_hj_count}, single={reads_single}"
        );
    }
}
