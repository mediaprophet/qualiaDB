//! AST → bytecode compiler.
//!
//! Compiles a checked `vibe::ast::Program` into a `Chunk`. The
//! compiler walks each function body and top-level statement, emitting
//! stack-based opcodes. Local variables are assigned slot indices; string
//! and IRI literals are interned into the constant pool.
//!
//! ## Compilation model
//!
//! - Each user function gets a `FuncMeta` entry and a code region.
//! - Top-level statements are emitted into a preamble that runs before
//!   any function call.
//! - Control flow uses forward/backward jumps with patching.
//! - `return` emits `Op::Return`; falling off the end of a function emits
//!   `Op::ReturnNull`.

use crate::ast::*;
use crate::bytecode::op::{Chunk, FuncMeta, Op};
use std::collections::HashMap;

/// Compiler error.
#[derive(Debug, Clone, PartialEq)]
pub enum CompileError {
    /// Too many constants in the pool.
    TooManyConstants,
    /// Too many local variable slots.
    TooManyLocals,
    /// Too many functions.
    TooManyFunctions,
    /// Code segment exceeds 64 KiB.
    CodeTooLarge,
    /// Feature not yet supported in bytecode.
    Unsupported(&'static str),
    /// A `break`/`continue` appeared outside a loop.
    BreakOutsideLoop,
    /// A `continue` appeared outside a loop.
    ContinueOutsideLoop,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyConstants => write!(f, "bytecode: too many constants (>65535)"),
            Self::TooManyLocals => write!(f, "bytecode: too many locals (>65535)"),
            Self::TooManyFunctions => write!(f, "bytecode: too many functions (>65535)"),
            Self::CodeTooLarge => write!(f, "bytecode: code segment exceeds 64 KiB"),
            Self::Unsupported(what) => write!(f, "bytecode: unsupported feature: {what}"),
            Self::BreakOutsideLoop => write!(f, "bytecode: break outside loop"),
            Self::ContinueOutsideLoop => write!(f, "bytecode: continue outside loop"),
        }
    }
}

impl std::error::Error for CompileError {}

/// A pending jump that needs its target patched once the destination offset is known.
struct PendingJump {
    /// Offset of the u16 operand in `code` that needs patching.
    operand_offset: usize,
}

/// Loop context for break/continue patching.
struct LoopCtx {
    /// Pending `JumpIfFalse` operands for `continue` (jump to loop start).
    continues: Vec<PendingJump>,
    /// Pending `Jump` operands for `break` (jump to loop end).
    breaks: Vec<PendingJump>,
}

/// The compiler state.
struct Compiler {
    chunk: Chunk,
    /// Current scope's variable name → slot index (relative to current frame).
    scopes: Vec<HashMap<String, u16>>,
    /// Loop stack for break/continue.
    loops: Vec<LoopCtx>,
    /// Map from function name → index in `chunk.functions`.
    func_indices: HashMap<String, u16>,
    /// User-defined enum declarations (for variant construction/matching).
    enums: HashMap<String, EnumDecl>,
    /// Base offset for the current function's locals.
    /// Top-level preamble uses 0; each function uses 1.
    local_base: u16,
    /// Next local slot for the current frame.
    next_local: u16,
    aliases: HashMap<String, String>,
}

impl Compiler {
    fn new() -> Self {
        Self {
            chunk: Chunk::new(),
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
            func_indices: HashMap::new(),
            enums: HashMap::new(),
            local_base: 0,
            next_local: 0,
            aliases: HashMap::new(),
        }
    }

    fn current_scope(&mut self) -> &mut HashMap<String, u16> {
        self.scopes.last_mut().expect("scope stack")
    }

    fn lookup(&self, name: &str) -> Option<u16> {
        for scope in self.scopes.iter().rev() {
            if let Some(&slot) = scope.get(name) {
                return Some(slot);
            }
        }
        None
    }

    fn declare_var(&mut self, name: &str) -> Result<u16, CompileError> {
        let slot = self.next_local;
        if slot as usize >= crate::bytecode::op::MAX_LOCALS {
            return Err(CompileError::TooManyLocals);
        }
        self.current_scope().insert(name.to_string(), slot);
        self.next_local += 1;
        // Track the maximum number of locals needed for the top-level preamble.
        if self.local_base == 0 && slot >= self.chunk.top_locals {
            self.chunk.top_locals = slot + 1;
        }
        Ok(slot)
    }

    fn add_string(&mut self, s: &str) -> Result<u16, CompileError> {
        if self.chunk.constants.len() >= crate::bytecode::op::MAX_CONSTANTS {
            return Err(CompileError::TooManyConstants);
        }
        Ok(self.chunk.add_string(s))
    }

    fn add_iri(&mut self, s: &str) -> Result<u16, CompileError> {
        if self.chunk.constants.len() >= crate::bytecode::op::MAX_CONSTANTS {
            return Err(CompileError::TooManyConstants);
        }
        Ok(self.chunk.add_iri(s))
    }

    fn check_code_size(&self) -> Result<(), CompileError> {
        if self.chunk.code.len() >= crate::bytecode::op::MAX_CODE {
            Err(CompileError::CodeTooLarge)
        } else {
            Ok(())
        }
    }

    fn emit_op(&mut self, op: Op) -> Result<(), CompileError> {
        self.chunk.emit_op(op);
        self.check_code_size()
    }

    fn emit_u16(&mut self, v: u16) -> Result<(), CompileError> {
        self.chunk.emit_u16(v);
        self.check_code_size()
    }

    fn emit_u8(&mut self, v: u8) -> Result<(), CompileError> {
        self.chunk.emit_u8(v);
        self.check_code_size()
    }

    fn emit_i64(&mut self, v: i64) -> Result<(), CompileError> {
        self.chunk.emit_i64(v);
        self.check_code_size()
    }

    fn emit_u64(&mut self, v: u64) -> Result<(), CompileError> {
        self.chunk.emit_u64(v);
        self.check_code_size()
    }

    /// Reserve a u16 operand placeholder, returning the offset for later patching.
    fn emit_placeholder(&mut self) -> Result<usize, CompileError> {
        let off = self.chunk.code.len();
        self.chunk.emit_u16(0);
        self.check_code_size()?;
        Ok(off)
    }

    fn patch(&mut self, operand_offset: usize, target: u16) {
        self.chunk.patch_u16(operand_offset, target);
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    // ── Expression compilation ───────────────────────────────────

    fn compile_expr(&mut self, e: &Expr) -> Result<(), CompileError> {
        match &e.kind {
            ExprKind::Literal(lit) => self.compile_literal(lit),
            ExprKind::Ident(name) => {
                if name == "None" {
                    let enum_idx = self.add_string("Option")?;
                    let var_idx = self.add_string("None")?;
                    self.emit_op(Op::MakeVariant)?;
                    self.emit_u16(enum_idx)?;
                    self.emit_u16(var_idx)?;
                    return self.emit_u8(0);
                }
                if let Some(slot) = self.lookup(name) {
                    self.emit_op(Op::LoadVar)?;
                    self.emit_u16(slot)?;
                } else {
                    // Unresolved identifier — emit as a string for host dispatch
                    // to resolve (e.g. module function names like `math.sqrt`).
                    let idx = self.add_string(name)?;
                    self.emit_op(Op::PushString)?;
                    self.emit_u16(idx)?;
                }
                Ok(())
            }
            ExprKind::QueryVar(name) => {
                let idx = self.add_string(&format!("?{name}"))?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(idx)
            }
            ExprKind::Iri(iri) => {
                let idx = self.add_iri(iri)?;
                self.emit_op(Op::PushIri)?;
                self.emit_u16(idx)
            }
            ExprKind::Prefixed(prefix, local) => {
                let idx = self.add_iri(&format!("{prefix}:{local}"))?;
                self.emit_op(Op::PushIri)?;
                self.emit_u16(idx)
            }
            ExprKind::Blank(label) => {
                let idx = self.add_string(&format!("_:{label}"))?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(idx)
            }
            ExprKind::Binary { op, left, right } => self.compile_binary(op, left, right),
            ExprKind::IfElse {
                cond,
                then_value,
                else_value,
            } => {
                // cond; JumpIfFalse else; then; Jump end; else: else_value; end:
                // Each path pushes exactly one value, so stack depth at the
                // merge point is identical on both paths.
                self.compile_expr(cond)?;
                self.emit_op(Op::JumpIfFalse)?;
                let else_jump = self.emit_placeholder()?;
                self.compile_expr(then_value)?;
                self.emit_op(Op::Jump)?;
                let end_jump = self.emit_placeholder()?;
                let else_start = self.chunk.current_offset();
                self.patch(else_jump, else_start);
                self.compile_expr(else_value)?;
                let end = self.chunk.current_offset();
                self.patch(end_jump, end);
                Ok(())
            }
            ExprKind::Unary { op, expr } => self.compile_unary(op, expr),
            ExprKind::Await(inner) => {
                // Literal await is identity. Dynamic tasks need the admitted AST
                // Engine context that this VM profile does not carry.
                if !matches!(&inner.kind, ExprKind::Literal(_)) {
                    return Err(CompileError::Unsupported(
                        "dynamic await requires the admitted AST task runtime",
                    ));
                }
                self.compile_expr(inner)
            }
            ExprKind::Member { recv, name } => {
                if let ExprKind::Ident(enum_name) = &recv.kind {
                    if self.lookup(enum_name).is_none() {
                        if enum_name == "Option" && name == "None" {
                            let enum_idx = self.add_string("Option")?;
                            let var_idx = self.add_string("None")?;
                            self.emit_op(Op::MakeVariant)?;
                            self.emit_u16(enum_idx)?;
                            self.emit_u16(var_idx)?;
                            return self.emit_u8(0);
                        }
                        if let Some(enum_decl) = self.enums.get(enum_name).cloned() {
                            if enum_decl
                                .variants
                                .iter()
                                .any(|v| v.name == *name && v.payload.is_empty())
                            {
                                let enum_idx = self.add_string(enum_name)?;
                                let var_idx = self.add_string(name)?;
                                self.emit_op(Op::MakeVariant)?;
                                self.emit_u16(enum_idx)?;
                                self.emit_u16(var_idx)?;
                                return self.emit_u8(0);
                            }
                        }
                    }
                }
                self.compile_expr(recv)?;
                let idx = self.add_string(name)?;
                self.emit_op(Op::GetMember)?;
                self.emit_u16(idx)
            }
            ExprKind::Call { callee, args } => self.compile_call(callee, args),
            ExprKind::Index { recv, index } => {
                self.compile_expr(recv)?;
                self.compile_expr(index)?;
                self.emit_op(Op::GetIndex)
            }
            ExprKind::Try(inner) => {
                self.compile_expr(inner)?;
                self.emit_op(Op::TryUnwrap)?;
                let catch_off = self.emit_placeholder()?;
                // Patch catch to the instruction immediately after TryUnwrap so
                // Op::TryUnwrap propagates `Err(...)` as E600, matching AST `eval_expr`.
                let after = self.chunk.current_offset();
                self.patch(catch_off, after);
                Ok(())
            }
            ExprKind::List(elements) => {
                if elements.len() > u16::MAX as usize {
                    return Err(CompileError::CodeTooLarge);
                }
                for el in elements {
                    self.compile_expr(el)?;
                }
                self.emit_op(Op::MakeList)?;
                self.emit_u16(elements.len() as u16)
            }
            ExprKind::Record(fields) => {
                if fields.len() > u16::MAX as usize {
                    return Err(CompileError::CodeTooLarge);
                }
                for na in fields {
                    let key_idx = self.add_string(&na.name)?;
                    self.emit_op(Op::PushString)?;
                    self.emit_u16(key_idx)?;
                    self.compile_expr(&na.value)?;
                }
                self.emit_op(Op::MakeRecord)?;
                self.emit_u16(fields.len() as u16)
            }
            ExprKind::Pipe { left, right } => match &right.kind {
                ExprKind::Call { callee, args } => {
                    let mut all_args = vec![crate::ast::Arg::Pos((**left).clone())];
                    all_args.extend(args.iter().cloned());
                    self.compile_call(callee, &all_args)
                }
                _ => {
                    let all_args = vec![crate::ast::Arg::Pos((**left).clone())];
                    self.compile_call(right, &all_args)
                }
            },
            ExprKind::Interpolate(parts) => {
                if parts.is_empty() {
                    let idx = self.add_string("")?;
                    self.emit_op(Op::PushString)?;
                    self.emit_u16(idx)?;
                    return Ok(());
                }
                for (i, p) in parts.iter().enumerate() {
                    self.compile_expr(p)?;
                    if i > 0 {
                        self.emit_op(Op::Add)?;
                    }
                }
                Ok(())
            }
            ExprKind::GraphQuery { .. } | ExprKind::ModalLogic { .. } => {
                Err(CompileError::Unsupported(
                    "graph query / modal logic in pure bytecode VM; use AST evaluator",
                ))
            }
            ExprKind::Lambda { .. } => Err(CompileError::Unsupported(
                "lambda in bytecode VM; use AST evaluator",
            )),
            ExprKind::Tween { .. } => Err(CompileError::Unsupported(
                "tween in bytecode VM; use AST evaluator",
            )),
            ExprKind::Triple { .. } | ExprKind::Reified { .. } => Err(CompileError::Unsupported(
                "triple/reified terms in bytecode",
            )),
        }
    }

    fn compile_literal(&mut self, lit: &Literal) -> Result<(), CompileError> {
        match lit {
            Literal::Null => self.emit_op(Op::PushNull),
            Literal::Bool(b) => {
                self.emit_op(Op::PushBool)?;
                self.emit_u8(if *b { 1 } else { 0 })
            }
            Literal::Int(v) => {
                self.emit_op(Op::PushInt)?;
                self.emit_i64(*v)
            }
            Literal::UInt(v) => {
                self.emit_op(Op::PushUInt)?;
                self.emit_u64(*v)
            }
            Literal::Float(bits) => {
                self.emit_op(Op::PushFloat)?;
                self.emit_u64(*bits)
            }
            Literal::Quantity { value, unit } => {
                let idx = self.add_string(unit)?;
                self.emit_op(Op::PushQuantity)?;
                self.emit_u64(*value)?;
                self.emit_u16(idx)
            }
            Literal::String(s) => {
                let idx = self.add_string(s)?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(idx)
            }
            Literal::Color(c) => {
                let hex = format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a);
                let space_k = self.add_string("space")?;
                let srgb_v = self.add_string("srgb")?;
                let r_k = self.add_string("r")?;
                let g_k = self.add_string("g")?;
                let b_k = self.add_string("b")?;
                let a_k = self.add_string("a")?;
                let hex_k = self.add_string("hex")?;
                let hex_v = self.add_string(&hex)?;

                self.emit_op(Op::PushString)?;
                self.emit_u16(space_k)?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(srgb_v)?;

                for (key_idx, comp) in [(r_k, c.r), (g_k, c.g), (b_k, c.b), (a_k, c.a)] {
                    self.emit_op(Op::PushString)?;
                    self.emit_u16(key_idx)?;
                    self.emit_op(Op::PushUInt)?;
                    self.emit_u64(comp as u64)?;
                }

                self.emit_op(Op::PushString)?;
                self.emit_u16(hex_k)?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(hex_v)?;

                self.emit_op(Op::MakeRecord)?;
                self.emit_u16(6)
            }
        }
    }

    fn compile_binary(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<(), CompileError> {
        match op {
            BinOp::And => {
                // Short-circuit: if left is false, push false and skip right.
                self.compile_expr(left)?;
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::JumpIfFalse)?;
                let skip = self.emit_placeholder()?;
                // If we didn't jump, pop the duplicated false, eval right.
                self.emit_op(Op::Pop)?;
                self.compile_expr(right)?;
                let after = self.chunk.current_offset();
                self.patch(skip, after);
                Ok(())
            }
            BinOp::Or => {
                // Short-circuit: if left is true, push true and skip right.
                self.compile_expr(left)?;
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::JumpIfTrue)?;
                let skip = self.emit_placeholder()?;
                self.emit_op(Op::Pop)?;
                self.compile_expr(right)?;
                let after = self.chunk.current_offset();
                self.patch(skip, after);
                Ok(())
            }
            _ => {
                self.compile_expr(left)?;
                self.compile_expr(right)?;
                let bc_op = match op {
                    BinOp::Add => Op::Add,
                    BinOp::Sub => Op::Sub,
                    BinOp::Mul => Op::Mul,
                    BinOp::Div => Op::Div,
                    BinOp::Rem => Op::Rem,
                    BinOp::Eq => Op::Eq,
                    BinOp::Ne => Op::Ne,
                    BinOp::Lt => Op::Lt,
                    BinOp::Le => Op::Le,
                    BinOp::Gt => Op::Gt,
                    BinOp::Ge => Op::Ge,
                    BinOp::And | BinOp::Or => unreachable!(),
                };
                self.emit_op(bc_op)
            }
        }
    }

    fn compile_unary(&mut self, op: &UnOp, expr: &Expr) -> Result<(), CompileError> {
        self.compile_expr(expr)?;
        match op {
            UnOp::Neg => self.emit_op(Op::Neg),
            UnOp::Not => self.emit_op(Op::Not),
            UnOp::Plus => Ok(()), // no-op
        }
    }

    fn compile_call(&mut self, callee: &Expr, args: &[Arg]) -> Result<(), CompileError> {
        if super::task_admission::scoped_callee(callee, &self.aliases) {
            return Err(CompileError::Unsupported(
                "scoped task operation requires the admitted AST task runtime",
            ));
        }
        // Determine if this is a builtin constructor, enum variant, user function, or host call.
        let callee_name = callee.ident_name();

        let mut pos_args = Vec::new();
        let mut named_args = Vec::new();
        for arg in args {
            match arg {
                Arg::Pos(e) => pos_args.push(e),
                Arg::Named(na) => named_args.push(na),
            }
        }
        if pos_args.len() > u8::MAX as usize || named_args.len() > u8::MAX as usize {
            return Err(CompileError::Unsupported("more than 255 call arguments"));
        }

        // Builtin Result / Option constructors matching AST `eval/call.rs`.
        if let Some(name @ ("Ok" | "Err" | "Some")) = callee_name {
            if !named_args.is_empty() {
                return Err(CompileError::Unsupported(
                    "named arguments to builtin constructor",
                ));
            }
            if let Some(first) = pos_args.first() {
                self.compile_expr(first)?;
            } else {
                self.emit_op(Op::PushNull)?;
            }
            return match name {
                "Ok" => self.emit_op(Op::MakeOk),
                "Err" => self.emit_op(Op::MakeErr),
                _ => {
                    let enum_idx = self.add_string("Option")?;
                    let var_idx = self.add_string("Some")?;
                    self.emit_op(Op::MakeVariant)?;
                    self.emit_u16(enum_idx)?;
                    self.emit_u16(var_idx)?;
                    self.emit_u8(1)
                }
            };
        }

        // Builtin `Option.Some(x)` / `Option.None()` variant construction.
        if let ExprKind::Member { recv, name: variant_name } = &callee.kind {
            if let ExprKind::Ident(enum_name) = &recv.kind {
                if enum_name == "Option" && self.lookup(enum_name).is_none() {
                    if !named_args.is_empty() {
                        return Err(CompileError::Unsupported(
                            "named arguments to Option variant constructor",
                        ));
                    }
                    if variant_name == "Some" {
                        if let Some(first) = pos_args.first() {
                            self.compile_expr(first)?;
                        } else {
                            self.emit_op(Op::PushNull)?;
                        }
                        let enum_idx = self.add_string("Option")?;
                        let var_idx = self.add_string("Some")?;
                        self.emit_op(Op::MakeVariant)?;
                        self.emit_u16(enum_idx)?;
                        self.emit_u16(var_idx)?;
                        return self.emit_u8(1);
                    }
                    if variant_name == "None" && pos_args.is_empty() {
                        let enum_idx = self.add_string("Option")?;
                        let var_idx = self.add_string("None")?;
                        self.emit_op(Op::MakeVariant)?;
                        self.emit_u16(enum_idx)?;
                        self.emit_u16(var_idx)?;
                        return self.emit_u8(0);
                    }
                }
            }
        }

        // Enum variant construction (`EnumName.Variant(args)`).
        if let ExprKind::Member { recv, name: variant_name } = &callee.kind {
            if let ExprKind::Ident(enum_name) = &recv.kind {
                if let Some(enum_decl) = self.enums.get(enum_name).cloned() {
                    if enum_decl.variants.iter().any(|v| v.name == *variant_name) {
                        if !named_args.is_empty() {
                            return Err(CompileError::Unsupported(
                                "named arguments to enum variant constructor",
                            ));
                        }
                        let enum_idx = self.add_string(enum_name)?;
                        let var_idx = self.add_string(variant_name)?;
                        for e in &pos_args {
                            self.compile_expr(e)?;
                        }
                        self.emit_op(Op::MakeVariant)?;
                        self.emit_u16(enum_idx)?;
                        self.emit_u16(var_idx)?;
                        return self.emit_u8(pos_args.len() as u8);
                    }
                }
            }
        }

        // Check if it's a user-defined function.
        if let Some(name) = callee_name {
            if let Some(&fn_idx) = self.func_indices.get(name) {
                if !named_args.is_empty() {
                    return Err(CompileError::Unsupported(
                        "named arguments to user function in bytecode",
                    ));
                }
                for e in &pos_args {
                    self.compile_expr(e)?;
                }
                self.emit_op(Op::CallUser)?;
                self.emit_u16(fn_idx)?;
                self.emit_u8(pos_args.len() as u8)?;
                return Ok(());
            }
        }

        // Otherwise, treat as a host/extension call. The callee path is a string constant.
        // Supports both 2-level (`math.sqrt`, `mech.verlet_step`) and 3-level (`mech.kinematics.verlet_step`) paths.
        let static_member_path;
        let path = if let Some(name) = callee_name {
            name
        } else if let ExprKind::Member { recv, name } = &callee.kind {
            match &recv.kind {
                ExprKind::Ident(namespace) => {
                    if self.lookup(namespace).is_some() {
                        return Err(CompileError::Unsupported(
                            "dynamic member callee; use the AST evaluator",
                        ));
                    }
                    let namespace = self
                        .aliases
                        .get(namespace)
                        .map(String::as_str)
                        .unwrap_or(namespace);
                    static_member_path = format!("{namespace}.{name}");
                    &static_member_path
                }
                ExprKind::Member {
                    recv: inner_recv,
                    name: sub_name,
                } => {
                    let ExprKind::Ident(namespace) = &inner_recv.kind else {
                        return Err(CompileError::Unsupported(
                            "dynamic host callee; use the AST evaluator",
                        ));
                    };
                    if self.lookup(namespace).is_some() {
                        return Err(CompileError::Unsupported(
                            "dynamic member callee; use the AST evaluator",
                        ));
                    }
                    let namespace = self
                        .aliases
                        .get(namespace)
                        .map(String::as_str)
                        .unwrap_or(namespace);
                    static_member_path = format!("{namespace}.{sub_name}.{name}");
                    &static_member_path
                }
                _ => {
                    return Err(CompileError::Unsupported(
                        "dynamic host callee; use the AST evaluator",
                    ))
                }
            }
        } else {
            return Err(CompileError::Unsupported(
                "dynamic host callee; use the AST evaluator",
            ));
        };

        let path_idx = self.add_string(path)?;
        for e in &pos_args {
            self.compile_expr(e)?;
        }
        if named_args.is_empty() {
            self.emit_op(Op::CallHost)?;
            self.emit_u16(path_idx)?;
            self.emit_u8(pos_args.len() as u8)
        } else {
            for na in &named_args {
                let key_idx = self.add_string(&na.name)?;
                self.emit_op(Op::PushString)?;
                self.emit_u16(key_idx)?;
                self.compile_expr(&na.value)?;
            }
            self.emit_op(Op::CallHostNamed)?;
            self.emit_u16(path_idx)?;
            self.emit_u8(pos_args.len() as u8)?;
            self.emit_u8(named_args.len() as u8)
        }
    }

    // ── Statement compilation ────────────────────────────────────

    fn compile_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Let { name, value, .. } => {
                if let Some(v) = value {
                    self.compile_expr(v)?;
                } else {
                    self.emit_op(Op::PushNull)?;
                }
                let slot = self.declare_var(name)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(slot)
            }
            Stmt::LetPat { pattern, value, .. } => {
                if let Pattern::Ident(name) = pattern {
                    self.compile_expr(value)?;
                    let slot = self.declare_var(name)?;
                    self.emit_op(Op::StoreVar)?;
                    self.emit_u16(slot)
                } else {
                    self.compile_expr(value)?;
                    self.emit_op(Op::Dup)?;
                    self.compile_pattern_check(pattern)?;
                    self.emit_op(Op::JumpIfFalse)?;
                    let fail_jump = self.emit_placeholder()?;
                    self.compile_pattern_bind(pattern)?;
                    self.emit_op(Op::Pop)?;
                    self.emit_op(Op::Jump)?;
                    let done_jump = self.emit_placeholder()?;
                    let fail_off = self.chunk.current_offset();
                    self.patch(fail_jump, fail_off);
                    self.emit_op(Op::Pop)?;
                    self.emit_op(Op::TrapMatch)?;
                    let done_off = self.chunk.current_offset();
                    self.patch(done_jump, done_off);
                    Ok(())
                }
            }
            Stmt::Assign { target, value, .. } => {
                // Only simple variable assignment supported in 0.1 bytecode.
                if let Some(name) = target.ident_name() {
                    if let Some(slot) = self.lookup(name) {
                        self.compile_expr(value)?;
                        self.emit_op(Op::StoreVar)?;
                        self.emit_u16(slot)?;
                        Ok(())
                    } else {
                        Err(CompileError::Unsupported(
                            "assignment to undeclared variable",
                        ))
                    }
                } else {
                    Err(CompileError::Unsupported("compound assignment target"))
                }
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.compile_expr(cond)?;
                self.emit_op(Op::JumpIfFalse)?;
                let else_jump = self.emit_placeholder()?;
                self.compile_block(then_block)?;
                if let Some(else_stmt) = else_block {
                    // Jump over the else branch.
                    self.emit_op(Op::Jump)?;
                    let end_jump = self.emit_placeholder()?;
                    // Patch else_jump to here.
                    let else_start = self.chunk.current_offset();
                    self.patch(else_jump, else_start);
                    self.compile_stmt(else_stmt)?;
                    let end = self.chunk.current_offset();
                    self.patch(end_jump, end);
                } else {
                    let end = self.chunk.current_offset();
                    self.patch(else_jump, end);
                }
                Ok(())
            }
            Stmt::For {
                name, iter, body, ..
            } => {
                // For loop: validate and measure list length via Op::ListLen,
                // then iterate index 0..len so `null` elements do not terminate early.
                self.push_scope();
                let list_slot = self.declare_var("__for_list")?;
                let len_slot = self.declare_var("__for_len")?;
                let idx_slot = self.declare_var("__for_idx")?;
                let elem_slot = self.declare_var(name)?;

                // Evaluate iterator list, extract its length, and store both.
                self.compile_expr(iter)?;
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::ListLen)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(len_slot)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(list_slot)?;

                // Initialize index to 0.
                self.emit_op(Op::PushInt)?;
                self.emit_i64(0)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(idx_slot)?;

                let loop_start = self.chunk.current_offset();

                // Compare idx < len.
                self.emit_op(Op::LoadVar)?;
                self.emit_u16(idx_slot)?;
                self.emit_op(Op::LoadVar)?;
                self.emit_u16(len_slot)?;
                self.emit_op(Op::Lt)?;
                self.emit_op(Op::JumpIfFalse)?;
                let end_jump = self.emit_placeholder()?;

                // Load list[idx] and bind to loop variable.
                self.emit_op(Op::LoadVar)?;
                self.emit_u16(list_slot)?;
                self.emit_op(Op::LoadVar)?;
                self.emit_u16(idx_slot)?;
                self.emit_op(Op::GetIndex)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(elem_slot)?;

                // Compile body.
                self.loops.push(LoopCtx {
                    continues: Vec::new(),
                    breaks: Vec::new(),
                });
                self.compile_block(body)?;
                let loop_ctx = self.loops.pop().unwrap();

                // Patch continues to jump here (before index increment).
                let continue_target = self.chunk.current_offset();
                for pj in &loop_ctx.continues {
                    self.patch(pj.operand_offset, continue_target);
                }

                // Increment index.
                self.emit_op(Op::LoadVar)?;
                self.emit_u16(idx_slot)?;
                self.emit_op(Op::PushInt)?;
                self.emit_i64(1)?;
                self.emit_op(Op::Add)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(idx_slot)?;

                // Jump back to loop start.
                self.emit_op(Op::Jump)?;
                self.emit_u16(loop_start)?;

                // Loop end — patch end_jump and breaks.
                let loop_end = self.chunk.current_offset();
                self.patch(end_jump, loop_end);
                for pj in &loop_ctx.breaks {
                    self.patch(pj.operand_offset, loop_end);
                }

                self.pop_scope();
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                let loop_start = self.chunk.current_offset();
                self.compile_expr(cond)?;
                self.emit_op(Op::JumpIfFalse)?;
                let end_jump = self.emit_placeholder()?;

                self.loops.push(LoopCtx {
                    continues: Vec::new(),
                    breaks: Vec::new(),
                });
                self.compile_block(body)?;
                let loop_ctx = self.loops.pop().unwrap();

                // Patch continues to loop start.
                for pj in &loop_ctx.continues {
                    self.patch(pj.operand_offset, loop_start);
                }

                // Jump back to condition.
                self.emit_op(Op::Jump)?;
                self.emit_u16(loop_start)?;

                let loop_end = self.chunk.current_offset();
                self.patch(end_jump, loop_end);
                for pj in &loop_ctx.breaks {
                    self.patch(pj.operand_offset, loop_end);
                }
                Ok(())
            }
            Stmt::Match {
                scrutinee, arms, ..
            } => {
                // Match: compile scrutinee, then a chain of equality checks.
                self.compile_expr(scrutinee)?;
                let mut end_jumps: Vec<usize> = Vec::new();

                for arm in arms {
                    // Duplicate scrutinee for comparison.
                    self.emit_op(Op::Dup)?;
                    self.compile_pattern_check(&arm.pattern)?;
                    self.emit_op(Op::JumpIfFalse)?;
                    let next_jump = self.emit_placeholder()?;

                    // Pattern matched — bind pattern variables from scrutinee before popping it.
                    self.push_scope();
                    self.compile_pattern_bind(&arm.pattern)?;
                    self.emit_op(Op::Pop)?;
                    // Compile arm body.
                    match &arm.body {
                        ArmBody::Block(b) => self.compile_block(b)?,
                        ArmBody::Expr(e) => self.compile_expr(e)?,
                    }
                    self.pop_scope();
                    // Jump to end.
                    self.emit_op(Op::Jump)?;
                    let end_jump = self.emit_placeholder()?;
                    end_jumps.push(end_jump);

                    // Patch next_jump to here.
                    let next = self.chunk.current_offset();
                    self.patch(next_jump, next);
                }

                // No arm matched — pop scrutinee, push null.
                self.emit_op(Op::Pop)?;
                self.emit_op(Op::PushNull)?;

                let end = self.chunk.current_offset();
                for ej in &end_jumps {
                    self.patch(*ej, end);
                }
                Ok(())
            }
            Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    self.compile_expr(v)?;
                    self.emit_op(Op::Return)
                } else {
                    self.emit_op(Op::ReturnNull)
                }
            }
            Stmt::Yield { .. } => Err(CompileError::Unsupported(
                "yield statement requires the AST evaluator",
            )),
            Stmt::Transaction { .. } => Err(CompileError::Unsupported(
                "transaction block requires the AST evaluator",
            )),
            Stmt::Effect { expr, .. } => {
                self.compile_expr(expr)?;
                self.emit_op(Op::Effect)
            }
            Stmt::Expr { expr, .. } => self.compile_expr(expr),
            Stmt::Block(b) => self.compile_block(b),
        }
    }

    /// Compile a pattern check — pushes a boolean indicating whether the
    /// stack-top value matches the pattern, consuming the tested value.
    fn compile_pattern_check(&mut self, pat: &Pattern) -> Result<(), CompileError> {
        match pat {
            Pattern::Wildcard | Pattern::Ident(_) => {
                self.emit_op(Op::Pop)?;
                self.emit_op(Op::PushBool)?;
                self.emit_u8(1)
            }
            Pattern::Literal(lit) => {
                self.compile_literal(lit)?;
                self.emit_op(Op::Eq)
            }
            Pattern::None => self.compile_variant_pattern_check("Option", "None", &[]),
            Pattern::Some(inner) => {
                self.compile_variant_pattern_check("Option", "Some", std::slice::from_ref(inner.as_ref()))
            }
            Pattern::Ok(inner) => self.compile_wrapped_pattern_check(Op::IsOk, Op::UnwrapOk, inner),
            Pattern::Err(inner) => {
                self.compile_wrapped_pattern_check(Op::IsErr, Op::UnwrapErr, inner)
            }
            Pattern::Record(fields) => self.compile_record_pattern_check(fields),
            Pattern::List(elements) => self.compile_list_pattern_check(elements),
            Pattern::Constructor { name, args } => {
                if matches!(name.as_str(), "vec2" | "vec3" | "vec4" | "mat3" | "mat4") {
                    self.compile_list_pattern_check(args)
                } else {
                    self.emit_op(Op::Pop)?;
                    self.emit_op(Op::PushBool)?;
                    self.emit_u8(0)
                }
            }
            Pattern::Variant {
                enum_name,
                variant_name,
                args,
            } => self.compile_variant_pattern_check(enum_name, variant_name, args),
        }
    }

    fn compile_wrapped_pattern_check(
        &mut self,
        tag_op: Op,
        unwrap_op: Op,
        inner: &Pattern,
    ) -> Result<(), CompileError> {
        self.emit_op(Op::Dup)?;
        self.emit_op(tag_op)?;
        self.emit_op(Op::JumpIfFalse)?;
        let fail_jump = self.emit_placeholder()?;
        self.emit_op(unwrap_op)?;
        self.compile_pattern_check(inner)?;
        self.emit_op(Op::Jump)?;
        let done_jump = self.emit_placeholder()?;
        let fail_off = self.chunk.current_offset();
        self.patch(fail_jump, fail_off);
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(0)?;
        let done_off = self.chunk.current_offset();
        self.patch(done_jump, done_off);
        Ok(())
    }

    fn compile_list_pattern_check(&mut self, elements: &[Pattern]) -> Result<(), CompileError> {
        if elements.len() > u16::MAX as usize {
            return Err(CompileError::CodeTooLarge);
        }
        let mut fail_jumps = Vec::with_capacity(elements.len() + 1);
        self.emit_op(Op::Dup)?;
        self.emit_op(Op::IsListLen)?;
        self.emit_u16(elements.len() as u16)?;
        self.emit_op(Op::JumpIfFalse)?;
        fail_jumps.push(self.emit_placeholder()?);
        for (i, pat) in elements.iter().enumerate() {
            self.emit_op(Op::Dup)?;
            self.emit_op(Op::PushInt)?;
            self.emit_i64(i as i64)?;
            self.emit_op(Op::GetIndex)?;
            self.compile_pattern_check(pat)?;
            self.emit_op(Op::JumpIfFalse)?;
            fail_jumps.push(self.emit_placeholder()?);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(1)?;
        self.emit_op(Op::Jump)?;
        let done_jump = self.emit_placeholder()?;
        let fail_off = self.chunk.current_offset();
        for fj in fail_jumps {
            self.patch(fj, fail_off);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(0)?;
        let done_off = self.chunk.current_offset();
        self.patch(done_jump, done_off);
        Ok(())
    }

    fn compile_record_pattern_check(
        &mut self,
        fields: &[(String, Pattern)],
    ) -> Result<(), CompileError> {
        let mut fail_jumps = Vec::with_capacity(fields.len() * 2 + 1);
        self.emit_op(Op::Dup)?;
        self.emit_op(Op::IsRecord)?;
        self.emit_op(Op::JumpIfFalse)?;
        fail_jumps.push(self.emit_placeholder()?);
        for (key, pat) in fields {
            let key_idx = self.add_string(key)?;
            self.emit_op(Op::Dup)?;
            self.emit_op(Op::HasMember)?;
            self.emit_u16(key_idx)?;
            self.emit_op(Op::JumpIfFalse)?;
            fail_jumps.push(self.emit_placeholder()?);
            self.emit_op(Op::Dup)?;
            self.emit_op(Op::GetMember)?;
            self.emit_u16(key_idx)?;
            self.compile_pattern_check(pat)?;
            self.emit_op(Op::JumpIfFalse)?;
            fail_jumps.push(self.emit_placeholder()?);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(1)?;
        self.emit_op(Op::Jump)?;
        let done_jump = self.emit_placeholder()?;
        let fail_off = self.chunk.current_offset();
        for fj in fail_jumps {
            self.patch(fj, fail_off);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(0)?;
        let done_off = self.chunk.current_offset();
        self.patch(done_jump, done_off);
        Ok(())
    }

    fn compile_variant_pattern_check(
        &mut self,
        enum_name: &str,
        variant_name: &str,
        args: &[Pattern],
    ) -> Result<(), CompileError> {
        if args.len() > u8::MAX as usize {
            return Err(CompileError::CodeTooLarge);
        }
        let enum_idx = self.add_string(enum_name)?;
        let var_idx = self.add_string(variant_name)?;
        let mut fail_jumps = Vec::with_capacity(args.len() + 1);
        self.emit_op(Op::Dup)?;
        self.emit_op(Op::IsVariant)?;
        self.emit_u16(enum_idx)?;
        self.emit_u16(var_idx)?;
        self.emit_u8(args.len() as u8)?;
        self.emit_op(Op::JumpIfFalse)?;
        fail_jumps.push(self.emit_placeholder()?);
        for (i, pat) in args.iter().enumerate() {
            self.emit_op(Op::Dup)?;
            self.emit_op(Op::GetVariantField)?;
            self.emit_u8(i as u8)?;
            self.compile_pattern_check(pat)?;
            self.emit_op(Op::JumpIfFalse)?;
            fail_jumps.push(self.emit_placeholder()?);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(1)?;
        self.emit_op(Op::Jump)?;
        let done_jump = self.emit_placeholder()?;
        let fail_off = self.chunk.current_offset();
        for fj in fail_jumps {
            self.patch(fj, fail_off);
        }
        self.emit_op(Op::Pop)?;
        self.emit_op(Op::PushBool)?;
        self.emit_u8(0)?;
        let done_off = self.chunk.current_offset();
        self.patch(done_jump, done_off);
        Ok(())
    }

    /// Bind pattern variables to the value on top of the stack.
    /// Preserves the matched value on top of the stack for caller cleanup.
    fn compile_pattern_bind(&mut self, pat: &Pattern) -> Result<(), CompileError> {
        match pat {
            Pattern::Ident(name) => {
                self.emit_op(Op::Dup)?;
                let slot = self.declare_var(name)?;
                self.emit_op(Op::StoreVar)?;
                self.emit_u16(slot)
            }
            Pattern::Wildcard | Pattern::Literal(_) | Pattern::None => Ok(()),
            Pattern::Some(inner) => {
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::GetVariantField)?;
                self.emit_u8(0)?;
                self.compile_pattern_bind(inner)?;
                self.emit_op(Op::Pop)
            }
            Pattern::Ok(inner) => {
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::UnwrapOk)?;
                self.compile_pattern_bind(inner)?;
                self.emit_op(Op::Pop)
            }
            Pattern::Err(inner) => {
                self.emit_op(Op::Dup)?;
                self.emit_op(Op::UnwrapErr)?;
                self.compile_pattern_bind(inner)?;
                self.emit_op(Op::Pop)
            }
            Pattern::Record(fields) => {
                for (key, p) in fields {
                    let key_idx = self.add_string(key)?;
                    self.emit_op(Op::Dup)?;
                    self.emit_op(Op::GetMember)?;
                    self.emit_u16(key_idx)?;
                    self.compile_pattern_bind(p)?;
                    self.emit_op(Op::Pop)?;
                }
                Ok(())
            }
            Pattern::List(elements) | Pattern::Constructor { args: elements, .. } => {
                for (i, p) in elements.iter().enumerate() {
                    self.emit_op(Op::Dup)?;
                    self.emit_op(Op::PushInt)?;
                    self.emit_i64(i as i64)?;
                    self.emit_op(Op::GetIndex)?;
                    self.compile_pattern_bind(p)?;
                    self.emit_op(Op::Pop)?;
                }
                Ok(())
            }
            Pattern::Variant { args, .. } => {
                for (i, p) in args.iter().enumerate() {
                    self.emit_op(Op::Dup)?;
                    self.emit_op(Op::GetVariantField)?;
                    self.emit_u8(i as u8)?;
                    self.compile_pattern_bind(p)?;
                    self.emit_op(Op::Pop)?;
                }
                Ok(())
            }
        }
    }

    fn compile_block(&mut self, block: &Block) -> Result<(), CompileError> {
        self.push_scope();
        for stmt in &block.stmts {
            self.compile_stmt(stmt)?;
        }
        self.pop_scope();
        Ok(())
    }

    // ── Function compilation ─────────────────────────────────────

    fn compile_function(
        &mut self,
        fd: &FunctionDecl,
        func_iter: usize,
    ) -> Result<(), CompileError> {
        let code_offset = self.chunk.current_offset();

        // Reset local counter and scope frame for this function.
        // Each function has its own local slot space starting at 0.
        let saved_next_local = self.next_local;
        let saved_local_base = self.local_base;
        let saved_scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        self.next_local = 0;
        self.local_base = 1;

        for p in &fd.params {
            self.declare_var(&p.name)?;
        }

        // Compile body first so every local declared inside the function
        // (including loop/match temporaries) is included in `local_count`.
        let compile_res = self.compile_block(&fd.body);
        let local_count = self.next_local;

        self.scopes = saved_scopes;
        self.local_base = saved_local_base;
        self.next_local = saved_next_local;
        compile_res?;

        // Every forward edge patched to the function's current end needs a real
        // landing instruction, even when a branch ends in Return. A raw last byte
        // may also be an operand rather than an opcode. Explicit returns bypass
        // this harmless fallback; fallthrough cannot enter the next function.
        self.emit_op(Op::ReturnNull)?;

        // Parse budget steps if present.
        let budget_steps = fd
            .budget
            .iter()
            .find(|a| a.name == "steps")
            .and_then(|a| match &a.value.kind {
                ExprKind::Literal(Literal::UInt(n)) => Some(*n),
                ExprKind::Literal(Literal::Int(n)) if *n >= 0 => Some(*n as u64),
                _ => None,
            })
            .unwrap_or(0);

        // Record/update function metadata.
        self.chunk.functions[func_iter].code_offset = code_offset;
        self.chunk.functions[func_iter].local_count = local_count;
        self.chunk.functions[func_iter].budget_steps = budget_steps;

        Ok(())
    }

    // ── Program compilation ──────────────────────────────────────

    fn compile_program(&mut self, program: &Program) -> Result<&Chunk, CompileError> {
        for req in &program.requires {
            if req.id.trim().is_empty() {
                return Err(CompileError::Unsupported(
                    "empty capability requirement in bytecode program",
                ));
            }
        }
        for import in &program.imports {
            let namespace = import
                .path
                .strip_prefix("vibe:0.1/")
                .unwrap_or(&import.path);
            self.aliases.insert(
                import.alias.as_deref().unwrap_or(namespace).to_string(),
                namespace.to_string(),
            );
        }
        // First pass: register enums and all function names so calls can resolve
        // even if a function is called before its definition.
        for item in &program.items {
            match item {
                Item::Enum(ed) => {
                    self.enums.insert(ed.name.clone(), ed.clone());
                }
                Item::Function(fd) => {
                    if fd.params.len() > u8::MAX as usize {
                        return Err(CompileError::Unsupported(
                            "more than 255 function parameters",
                        ));
                    }
                    if self.chunk.functions.len() >= crate::bytecode::op::MAX_FUNCTIONS {
                        return Err(CompileError::TooManyFunctions);
                    }
                    let idx = self.chunk.functions.len() as u16;
                    self.func_indices.insert(fd.name.clone(), idx);
                    // Reserve a FuncMeta slot — we'll fill it in the third pass.
                    self.chunk.functions.push(FuncMeta {
                        name: fd.name.clone(),
                        param_count: fd.params.len() as u8,
                        local_count: 0,
                        code_offset: 0, // placeholder
                        budget_steps: 0,
                    });
                }
                _ => {}
            }
        }

        // Second pass: compile top-level statements and functions.
        // Top-level statements go into the preamble (before function code).
        // Functions are compiled after.

        // First, compile top-level statements (consts, top-level stmts).
        for item in &program.items {
            match item {
                Item::Const(cd) => {
                    self.compile_expr(&cd.value)?;
                    let slot = self.declare_var(&cd.name)?;
                    self.emit_op(Op::StoreVar)?;
                    self.emit_u16(slot)?;
                }
                Item::Cell(cd) => {
                    self.compile_expr(&cd.expr)?;
                    let slot = self.declare_var(&cd.name)?;
                    self.emit_op(Op::StoreVar)?;
                    self.emit_u16(slot)?;
                }
                Item::Statement(stmt) => {
                    self.compile_stmt(stmt)?;
                }
                Item::Function(_) | Item::Enum(_) => {}
                Item::Hook(_)
                | Item::Field(_)
                | Item::Material(_)
                | Item::Law(_)
                | Item::Present(_)
                | Item::Bind(_)
                | Item::Direction(_)
                | Item::Cohort(_)
                | Item::WindField(_) => {
                    return Err(CompileError::Unsupported(
                        "hooks/fields/materials/laws/present/bind/puppeteer require the AST evaluator",
                    ));
                }
            }
        }

        // Emit Halt after the preamble.
        self.emit_op(Op::Halt)?;

        // Now compile functions, updating their code_offset.
        let mut func_iter = 0;
        for item in &program.items {
            if let Item::Function(fd) = item {
                self.compile_function(fd, func_iter)?;
                func_iter += 1;
            }
        }

        Ok(&self.chunk)
    }
}

/// Compile a full `Program` AST into a `Chunk`.
pub fn compile(program: &Program) -> Result<Chunk, CompileError> {
    let mut compiler = Compiler::new();
    let chunk = compiler.compile_program(program)?;
    super::task_admission::validate(chunk).map_err(|_| {
        CompileError::Unsupported("bytecode runtime admission failed; use the AST evaluator")
    })?;
    Ok(chunk.clone())
}

/// Compile a single expression (for cell bodies) into a `Chunk`.
/// The chunk's preamble evaluates the expression and returns it.
pub fn compile_expr(expr: &Expr) -> Result<Chunk, CompileError> {
    let mut compiler = Compiler::new();
    compiler.compile_expr(expr)?;
    compiler.emit_op(Op::Return)?;
    super::task_admission::validate(&compiler.chunk).map_err(|_| {
        CompileError::Unsupported("bytecode runtime admission failed; use the AST evaluator")
    })?;
    Ok(compiler.chunk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::op::Const;
    use crate::parse::parse_program;

    fn compile_src(src: &str) -> Result<Chunk, CompileError> {
        let prog = parse_program(src).expect("parse should succeed");
        compile(&prog)
    }

    #[test]
    fn compile_simple_arithmetic() {
        // Cell expression: 1 + 2 * 3
        let chunk = compile_expr(&crate::parse::parse_cell("= 1 + 2 * 3").expect("parse"))
            .expect("compile");
        // Should contain: PushInt(1), PushInt(2), PushInt(3), Mul, Add, Return
        assert!(chunk.code.contains(&(Op::PushInt as u8)));
        assert!(chunk.code.contains(&(Op::Mul as u8)));
        assert!(chunk.code.contains(&(Op::Add as u8)));
        assert_eq!(*chunk.code.last().unwrap(), Op::Return as u8);
    }

    #[test]
    fn compile_let_and_return() {
        let src = "fn add(a: i64, b: i64) -> i64 { let s = a + b; return s; }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::StoreVar as u8)));
        assert!(chunk.code.contains(&(Op::Return as u8)));
        assert_eq!(chunk.functions.len(), 1);
        assert_eq!(chunk.functions[0].name, "add");
        assert_eq!(chunk.functions[0].param_count, 2);
    }

    #[test]
    fn compile_if_else() {
        let src = "fn f(x: i64) -> i64 { if x > 0 { return 1; } else { return 0; } }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::JumpIfFalse as u8)));
        assert!(chunk.code.contains(&(Op::Jump as u8)));
    }

    #[test]
    fn compile_while_loop() {
        let src =
            "fn f() budget(steps: 100) -> i64 { let i = 0; while i < 10 { i = i + 1; } return i; }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::JumpIfFalse as u8)));
        assert!(chunk.code.contains(&(Op::Jump as u8)));
        assert_eq!(chunk.functions[0].budget_steps, 100);
    }

    #[test]
    fn compile_list_literal() {
        let chunk = compile_expr(&crate::parse::parse_cell("= [1, 2, 3]").expect("parse"))
            .expect("compile");
        assert!(chunk.code.contains(&(Op::MakeList as u8)));
    }

    #[test]
    fn compile_record_literal() {
        let chunk = compile_expr(&crate::parse::parse_cell("= { x: 1, y: 2 }").expect("parse"))
            .expect("compile");
        assert!(chunk.code.contains(&(Op::MakeRecord as u8)));
    }

    #[test]
    fn compile_string_constant_dedup() {
        let chunk = compile_expr(&crate::parse::parse_cell(r#"= "hello""#).expect("parse"))
            .expect("compile");
        assert!(!chunk.constants.is_empty());
        if let Some(Const::String(s)) = chunk.constants.first() {
            assert_eq!(s, "hello");
        } else {
            panic!("expected string constant");
        }
    }

    #[test]
    fn compile_function_call() {
        let src =
            "fn double(x: i64) -> i64 { return x + x; } fn main() -> i64 { return double(5); }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::CallUser as u8)));
        assert_eq!(chunk.functions.len(), 2);
    }

    #[test]
    fn compile_host_call() {
        let src = "fn f() -> f64 { return math.sqrt(16.0); }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::CallHost as u8)));
    }

    #[test]
    fn compile_for_loop() {
        let src = "fn f() budget(steps: 100) -> i64 { let s = 0; for x in [1, 2, 3] { s = s + x; } return s; }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::GetIndex as u8)));
        assert!(chunk.code.contains(&(Op::Jump as u8)));
    }

    #[test]
    fn compile_logical_and() {
        let chunk = compile_expr(&crate::parse::parse_cell("= true && false").expect("parse"))
            .expect("compile");
        assert!(chunk.code.contains(&(Op::Dup as u8)));
        assert!(chunk.code.contains(&(Op::JumpIfFalse as u8)));
    }

    #[test]
    fn compile_match() {
        let src = "fn f(x: i64) -> i64 { match x { 1 => { return 10; } _ => { return 0; } } }";
        let chunk = compile_src(src).expect("compile");
        assert!(chunk.code.contains(&(Op::Eq as u8)));
        assert!(chunk.code.contains(&(Op::JumpIfFalse as u8)));
    }

    #[test]
    fn compile_quantity_keeps_unit_opcode() {
        let chunk =
            compile_expr(&crate::parse::parse_cell("= 500ms").expect("parse")).expect("compile");
        assert!(
            chunk.code.contains(&(Op::PushQuantity as u8)),
            "quantity literal must emit PushQuantity, not a bare float"
        );
        let has_unit = chunk.constants.iter().any(|c| match c {
            Const::String(s) => s == "ms",
            _ => false,
        });
        assert!(has_unit, "unit string must stay in the constant pool");
    }
}
