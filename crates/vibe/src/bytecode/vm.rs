//! Stack-based virtual machine for `vibe-bc-0.1` bytecode.
//!
//! Executes a compiled `Chunk` by walking the code segment, maintaining a
//! value stack, and dispatching opcodes. Host capability calls are routed
//! through the `Host` trait, same as the AST interpreter.

use crate::bind::Host;
use crate::budget::Budget;
use crate::bytecode::op::{Chunk, Op};
use crate::bytecode::task_admission::VerifiedChunk;
use crate::error::{DiagCode, Diagnostic};
use crate::extension_registry::{
    route_call, CallExecutionContext, DispatchOutcome, ExtensionRegistry, PreparedCallCache,
    RegistryRef,
};
use crate::span::Span;
use crate::value::{EnumValue, Value};
use std::collections::BTreeMap;
use vibescript_abi::{q_hash_str, ExecutionMode, SentinelPolicyGate};

/// VM execution error.
#[derive(Debug, Clone, PartialEq)]
pub enum VmError {
    /// A `Diagnostic` from the VibeScript error system.
    Diagnostic(Diagnostic),
    /// Stack underflow (not enough values on the stack).
    StackUnderflow,
    /// Stack overflow (too many values on the stack).
    StackOverflow,
    /// Invalid opcode byte.
    InvalidOpcode(u8),
    /// Code pointer out of bounds.
    CodeOutOfBounds,
    /// Invalid constant index.
    InvalidConstant(u16),
    /// Invalid function index.
    InvalidFunction(u16),
    /// Invalid local variable slot.
    InvalidLocal(u16),
    /// Division by zero.
    DivisionByZero,
    /// Budget exhausted.
    BudgetExhausted,
    /// Type mismatch at runtime.
    TypeMismatch(&'static str),
    /// No return value on the stack when one was expected.
    NoReturnValue,
    /// User call depth exceeded the deterministic VM limit.
    CallDepthExceeded,
}

impl std::fmt::Display for VmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(d) => write!(f, "{d}"),
            Self::StackUnderflow => write!(f, "vm: stack underflow"),
            Self::StackOverflow => write!(f, "vm: stack overflow"),
            Self::InvalidOpcode(b) => write!(f, "vm: invalid opcode 0x{b:02X}"),
            Self::CodeOutOfBounds => write!(f, "vm: code pointer out of bounds"),
            Self::InvalidConstant(i) => write!(f, "vm: invalid constant index {i}"),
            Self::InvalidFunction(i) => write!(f, "vm: invalid function index {i}"),
            Self::InvalidLocal(i) => write!(f, "vm: invalid local slot {i}"),
            Self::DivisionByZero => write!(f, "vm: division by zero"),
            Self::BudgetExhausted => write!(f, "vm: budget exhausted"),
            Self::TypeMismatch(what) => write!(f, "vm: type mismatch: {what}"),
            Self::NoReturnValue => write!(f, "vm: no return value"),
            Self::CallDepthExceeded => write!(f, "vm: call depth exceeded"),
        }
    }
}

impl std::error::Error for VmError {}

impl From<Diagnostic> for VmError {
    fn from(d: Diagnostic) -> Self {
        Self::Diagnostic(d)
    }
}

const MAX_STACK: usize = 16_384;
/// Deterministic upper bound on nested user function calls.
pub const MAX_CALL_DEPTH: usize = 1024;
const INLINE_HOST_ARGS: usize = 8;

/// The virtual machine.
pub struct Vm<'a, H: Host> {
    chunk: &'a Chunk,
    verified: Option<VerifiedChunk<'a>>,
    host: &'a mut H,
    budget: Budget,
    /// Shared value stack holding frame locals and operand values.
    stack: Vec<Value>,
    /// Iterative call frames indexed by `base_sp` offsets into `stack`.
    frames: Vec<CallFrame>,
    /// Generational extension registry (`Stage S6`), lazily copy-on-write from `builtin_providers()`.
    extension_registry: RegistryRef<'a>,
    /// Zero-heap prepared call handle cache (`Stage S6`).
    prepared_cache: PreparedCallCache,
    /// Active extension execution context.
    call_context: CallExecutionContext,
    /// Optional Sentinel policy gate for governed/simulated execution modes.
    sentinel_gate: Option<&'a mut dyn SentinelPolicyGate>,
    /// Most recent extension `DispatchOutcome` (receipt + audit `NQuin48`s).
    last_extension_outcome: Option<DispatchOutcome>,
}

/// An iterative call frame backed by a slice of `Vm::stack`.
struct CallFrame {
    /// Code offset (return address) in the caller.
    return_pc: usize,
    /// Stack index where slot 0 of this frame's locals resides.
    base_sp: usize,
    /// Number of local slots owned by this frame.
    local_count: usize,
}

impl<'a, H: Host> Vm<'a, H> {
    /// Create a new VM for executing the given chunk (validates lazily once).
    pub fn new(chunk: &'a Chunk, host: &'a mut H, budget: Budget) -> Self {
        Self {
            chunk,
            verified: None,
            host,
            budget,
            stack: Vec::with_capacity(256),
            frames: Vec::new(),
            extension_registry: RegistryRef::shared_builtin(),
            prepared_cache: PreparedCallCache::new(),
            call_context: CallExecutionContext {
                actor_did_hash: q_hash_str("did:q42:local_vm"),
                context_world_hash: 1,
                lamport_timestamp: 1,
                mode: ExecutionMode::StandaloneDeveloper,
            },
            sentinel_gate: None,
            last_extension_outcome: None,
        }
    }

    /// Create a new VM from an already-admitted [`VerifiedChunk`], skipping re-validation.
    pub fn from_verified(verified: VerifiedChunk<'a>, host: &'a mut H, budget: Budget) -> Self {
        let mut vm = Self::new(verified.chunk(), host, budget);
        vm.verified = Some(verified);
        vm
    }

    /// Configures governed extension execution (`CallExecutionContext` + optional `SentinelPolicyGate`).
    pub fn with_extension_governance(
        mut self,
        call_context: CallExecutionContext,
        sentinel_gate: Option<&'a mut dyn SentinelPolicyGate>,
    ) -> Self {
        self.call_context = call_context;
        self.sentinel_gate = sentinel_gate;
        self
    }

    /// Reference to the VM's `ExtensionRegistry`.
    #[inline]
    pub fn extension_registry(&self) -> &ExtensionRegistry<'a> {
        self.extension_registry.as_registry()
    }

    /// Mutable reference to the VM's `ExtensionRegistry` (clones cached built-ins on first mutation).
    #[inline]
    pub fn extension_registry_mut(&mut self) -> &mut ExtensionRegistry<'a> {
        self.extension_registry.make_mut()
    }

    /// Returns the most recent extension `DispatchOutcome` (receipt + audit `NQuin48`s), if any.
    pub fn last_extension_outcome(&self) -> Option<&DispatchOutcome> {
        self.last_extension_outcome.as_ref()
    }

    #[inline]
    fn ensure_verified(&mut self) -> Result<VerifiedChunk<'a>, VmError> {
        if let Some(v) = self.verified {
            return Ok(v);
        }
        let v = VerifiedChunk::new(self.chunk)?;
        self.verified = Some(v);
        Ok(v)
    }

    /// Execute the chunk's top-level preamble and return the last value on the stack.
    pub fn run(&mut self) -> Result<Value, VmError> {
        let verified = self.ensure_verified()?;
        let entry_depth = self.frames.len();
        let entry_sp = self.stack.len();
        let top_locals = self.chunk.top_locals as usize;
        let frame_end = entry_sp
            .checked_add(top_locals)
            .ok_or(VmError::StackOverflow)?;
        if frame_end > MAX_STACK {
            return Err(VmError::StackOverflow);
        }
        self.stack.resize(frame_end, Value::Null);
        self.frames.push(CallFrame {
            return_pc: usize::MAX,
            base_sp: entry_sp,
            local_count: top_locals,
        });
        let res = self.exec_loop(0, entry_depth, true, verified);
        self.frames.truncate(entry_depth);
        self.stack.truncate(entry_sp);
        res
    }

    /// Execute a specific user function by index with the given arguments.
    pub fn call_function(&mut self, fn_idx: u16, args: &[Value]) -> Result<Value, VmError> {
        let verified = self.ensure_verified()?;
        let entry_depth = self.frames.len();
        let entry_sp = self.stack.len();
        if entry_depth >= MAX_CALL_DEPTH {
            return Err(VmError::CallDepthExceeded);
        }
        let (param_count, local_count, code_offset, budget_steps) = {
            let meta = self
                .chunk
                .functions
                .get(fn_idx as usize)
                .ok_or(VmError::InvalidFunction(fn_idx))?;
            (
                meta.param_count as usize,
                meta.local_count as usize,
                meta.code_offset as usize,
                meta.budget_steps,
            )
        };

        if budget_steps > 0 {
            self.budget.steps_left = self.budget.steps_left.min(budget_steps);
        }

        let frame_end = entry_sp
            .checked_add(local_count)
            .ok_or(VmError::StackOverflow)?;
        if frame_end > MAX_STACK {
            return Err(VmError::StackOverflow);
        }
        let keep = args.len().min(param_count).min(local_count);
        for arg in &args[..keep] {
            self.stack.push(arg.clone());
        }
        self.stack.resize(frame_end, Value::Null);
        self.frames.push(CallFrame {
            return_pc: usize::MAX,
            base_sp: entry_sp,
            local_count,
        });

        let res = self.exec_loop(code_offset, entry_depth, false, verified);
        self.frames.truncate(entry_depth);
        self.stack.truncate(entry_sp);
        res
    }

    fn exec_loop(
        &mut self,
        mut pc: usize,
        entry_depth: usize,
        top_level: bool,
        verified: VerifiedChunk<'a>,
    ) -> Result<Value, VmError> {
        loop {
            self.budget.tick(Span::new(0, 0)).map_err(VmError::from)?;
            let op_byte = self.read_u8(&mut pc)?;
            let op = Op::from_byte(op_byte).ok_or(VmError::InvalidOpcode(op_byte))?;

            match op {
                Op::CallUser => {
                    let fn_idx = self.read_u16(&mut pc)?;
                    let argc = self.read_u8(&mut pc)? as usize;
                    self.push_user_frame(fn_idx, argc, &mut pc)?;
                }
                Op::Return => {
                    let is_entry = self.frames.len() == entry_depth + 1;
                    if is_entry && top_level {
                        let base = self.operand_base();
                        return Ok(if self.stack.len() > base {
                            self.stack.pop().unwrap_or(Value::Null)
                        } else {
                            Value::Null
                        });
                    }
                    let ret_val = self.pop()?;
                    let frame = self.frames.pop().ok_or(VmError::StackUnderflow)?;
                    self.stack.truncate(frame.base_sp);
                    if is_entry {
                        return Ok(ret_val);
                    }
                    pc = frame.return_pc;
                    self.push(ret_val)?;
                }
                Op::ReturnNull => {
                    let is_entry = self.frames.len() == entry_depth + 1;
                    let frame = self.frames.pop().ok_or(VmError::StackUnderflow)?;
                    self.stack.truncate(frame.base_sp);
                    if is_entry {
                        return Ok(Value::Null);
                    }
                    pc = frame.return_pc;
                    self.push(Value::Null)?;
                }
                Op::Halt if top_level && self.frames.len() == entry_depth + 1 => {
                    let base = self.operand_base();
                    return Ok(if self.stack.len() > base {
                        self.stack.pop().unwrap_or(Value::Null)
                    } else {
                        Value::Null
                    });
                }
                Op::TryUnwrap => {
                    let catch_off = self.read_u16(&mut pc)? as usize;
                    let popped = self.pop()?;
                    let early = match popped {
                        Value::Ok(inner) => {
                            self.push(*inner)?;
                            None
                        }
                        Value::Err(err_val) => Some(Value::Err(err_val)),
                        other => {
                            if let Some(inner) = other.as_option_some() {
                                self.push(inner.clone())?;
                                None
                            } else if other.is_option_none() {
                                Some(Value::option_none())
                            } else {
                                self.push(other)?;
                                None
                            }
                        }
                    };
                    if let Some(prop_val) = early {
                        if catch_off != pc {
                            self.push(prop_val)?;
                            pc = catch_off;
                        } else if !top_level || self.frames.len() > entry_depth + 1 {
                            let is_entry = self.frames.len() == entry_depth + 1;
                            let frame = self.frames.pop().ok_or(VmError::StackUnderflow)?;
                            self.stack.truncate(frame.base_sp);
                            if is_entry {
                                return Ok(prop_val);
                            }
                            pc = frame.return_pc;
                            self.push(prop_val)?;
                        } else {
                            let msg = match &prop_val {
                                Value::Err(e) => format!("? on Err: {e:?}"),
                                _ => "? on None".to_string(),
                            };
                            return Err(VmError::Diagnostic(Diagnostic::new(
                                DiagCode::E600,
                                Span::new(0, 0),
                                msg,
                            )));
                        }
                    }
                }
                _ => self.exec_op(op, &mut pc, verified)?,
            }
        }
    }

    fn exec_op(
        &mut self,
        op: Op,
        pc: &mut usize,
        verified: VerifiedChunk<'a>,
    ) -> Result<(), VmError> {
        match op {
            Op::PushNull => self.push(Value::Null),
            Op::PushBool => {
                let b = self.read_u8(pc)?;
                self.push(Value::Bool(b != 0))
            }
            Op::PushInt => {
                let v = self.read_i64(pc)?;
                self.push(Value::I64(v))
            }
            Op::PushUInt => {
                let v = self.read_u64(pc)?;
                self.push(Value::U64(v))
            }
            Op::PushFloat => {
                let bits = self.read_u64(pc)?;
                self.push(Value::F64(f64::from_bits(bits)))
            }
            Op::PushQuantity => {
                let bits = self.read_u64(pc)?;
                let idx = self.read_u16(pc)?;
                let unit = verified.get_string_const_ref(idx)?.to_owned();
                self.push(Value::quantity(crate::value::Quantity {
                    value: f64::from_bits(bits),
                    unit,
                }))
            }
            Op::PushString => {
                let idx = self.read_u16(pc)?;
                let s = verified.get_string_const_ref(idx)?.to_owned();
                self.push(Value::String(s))
            }
            Op::PushIri => {
                let idx = self.read_u16(pc)?;
                let s = verified.get_iri_const_ref(idx)?.to_owned();
                self.push(Value::Iri(s))
            }
            Op::LoadVar => {
                let slot = self.read_u16(pc)?;
                let v = self.load_local(slot)?;
                self.push(v)
            }
            Op::StoreVar => {
                let slot = self.read_u16(pc)?;
                let v = self.pop()?;
                self.store_local(slot, v)
            }
            Op::Pop => {
                self.pop()?;
                Ok(())
            }
            Op::Dup => {
                let v = self.peek()?.clone();
                self.push(v)
            }

            // Arithmetic
            Op::Add => self.binop_checked(Op::Add),
            Op::Sub => self.binop_checked(Op::Sub),
            Op::Mul => self.binop_checked(Op::Mul),
            Op::Div => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.div_op(a, b)
            }
            Op::Rem => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.rem_op(a, b)
            }
            Op::Neg => {
                let a = self.pop()?;
                match a {
                    Value::I64(v) => {
                        let neg = v.checked_neg().ok_or_else(|| {
                            VmError::Diagnostic(Diagnostic::new(
                                DiagCode::E600,
                                Span::new(0, 0),
                                "integer overflow",
                            ))
                        })?;
                        self.push(Value::I64(neg))
                    }
                    Value::U64(v) => {
                        if v == 0 {
                            self.push(Value::U64(0))
                        } else {
                            Err(VmError::Diagnostic(Diagnostic::new(
                                DiagCode::E600,
                                Span::new(0, 0),
                                "integer underflow",
                            )))
                        }
                    }
                    Value::F64(v) => self.push(Value::F64(-v)),
                    Value::Quantity(q) => self.push(Value::quantity(crate::value::Quantity {
                        value: -q.value,
                        unit: q.unit,
                    })),
                    _ => Err(VmError::TypeMismatch("neg")),
                }
            }
            Op::Not => {
                let a = self.pop()?;
                self.push(Value::Bool(!a.is_truthy()))
            }

            // Comparison
            Op::Eq => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Bool(a == b))
            }
            Op::Ne => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Bool(a != b))
            }
            Op::Lt => self.cmp_op(|o| o == std::cmp::Ordering::Less),
            Op::Le => self.cmp_op(|o| o != std::cmp::Ordering::Greater),
            Op::Gt => self.cmp_op(|o| o == std::cmp::Ordering::Greater),
            Op::Ge => self.cmp_op(|o| o != std::cmp::Ordering::Less),
            Op::And => {
                let b = self.pop()?;
                let a = self.pop()?;
                match (a, b) {
                    (Value::Bool(x), Value::Bool(y)) => self.push(Value::Bool(x && y)),
                    _ => Err(VmError::TypeMismatch("and")),
                }
            }
            Op::Or => {
                let b = self.pop()?;
                let a = self.pop()?;
                match (a, b) {
                    (Value::Bool(x), Value::Bool(y)) => self.push(Value::Bool(x || y)),
                    _ => Err(VmError::TypeMismatch("or")),
                }
            }

            // Control flow
            Op::Jump => {
                let target = self.read_u16(pc)? as usize;
                *pc = target;
                Ok(())
            }
            Op::JumpIfFalse => {
                let target = self.read_u16(pc)? as usize;
                let cond = self.pop()?;
                // Same truthiness as the tree-walking interpreter.
                let is_false = !cond.is_truthy();
                if is_false {
                    *pc = target;
                }
                Ok(())
            }
            Op::JumpIfTrue => {
                let target = self.read_u16(pc)? as usize;
                let cond = self.pop()?;
                let is_true = cond.is_truthy();
                if is_true {
                    *pc = target;
                }
                Ok(())
            }

            // Calls
            Op::CallHost => {
                let path_idx = self.read_u16(pc)?;
                let argc = self.read_u8(pc)? as usize;
                self.call_host(verified, path_idx, argc, 0)
            }
            Op::CallHostNamed => {
                let path_idx = self.read_u16(pc)?;
                let pos_argc = self.read_u8(pc)? as usize;
                let named_pairs = self.read_u8(pc)? as usize;
                self.call_host(verified, path_idx, pos_argc, named_pairs)
            }
            Op::CallUser => Err(VmError::InvalidOpcode(Op::CallUser as u8)),
            Op::Return => {
                // Handled in exec_loop.
                Ok(())
            }
            Op::ReturnNull => Ok(()),

            // Data structures
            Op::MakeList => {
                let count = self.read_u16(pc)? as usize;
                self.budget
                    .charge(24 + count as u64 * 16, Span::new(0, 0))
                    .map_err(VmError::from)?;
                let mut elements = Vec::with_capacity(count);
                for _ in 0..count {
                    elements.push(self.pop()?);
                }
                elements.reverse();
                self.push(Value::List(elements))
            }
            Op::MakeRecord => {
                let count = self.read_u16(pc)? as usize;
                self.budget
                    .charge(24 + count as u64 * 32, Span::new(0, 0))
                    .map_err(VmError::from)?;
                let mut fields: BTreeMap<String, Value> = BTreeMap::new();
                for _ in 0..count {
                    let val = self.pop()?;
                    let key = self.pop()?;
                    if let Value::String(k) = key {
                        fields.insert(k, val);
                    } else {
                        return Err(VmError::TypeMismatch("record key"));
                    }
                }
                self.push(Value::Record(fields))
            }
            Op::GetMember => {
                let name_idx = self.read_u16(pc)?;
                let name = verified.get_string_const_ref(name_idx)?;
                let recv = self.pop()?;
                match recv {
                    Value::Record(fields) => {
                        if let Some(v) = fields.get(name) {
                            self.push(v.clone())
                        } else if name == "len" || name == "length" {
                            self.push(Value::F64(fields.len() as f64))
                        } else {
                            self.push(Value::Null)
                        }
                    }
                    Value::List(xs) if name == "len" || name == "length" => {
                        self.push(Value::F64(xs.len() as f64))
                    }
                    Value::String(s) if name == "len" || name == "length" => {
                        self.push(Value::F64(s.len() as f64))
                    }
                    _ => Err(VmError::TypeMismatch("member access on non-record")),
                }
            }
            Op::GetIndex => {
                let index = self.pop()?;
                let recv = self.pop()?;
                let raw_idx = match &index {
                    Value::U64(u) if *u > i64::MAX as u64 => None,
                    _ => Some(index.as_i64().unwrap_or(0)),
                };
                match recv {
                    Value::List(items) => {
                        let len = items.len() as i64;
                        if let Some(raw) = raw_idx {
                            let resolved = if raw < 0 { len + raw } else { raw };
                            if resolved >= 0 && resolved < len {
                                return self.push(items[resolved as usize].clone());
                            }
                        }
                        Err(VmError::Diagnostic(Diagnostic::new(
                            DiagCode::E600,
                            Span::new(0, 0),
                            "index out of range",
                        )))
                    }
                    Value::String(s) => {
                        let graphemes = crate::stdlib_v2::split_graphemes(&s);
                        let len = graphemes.len() as i64;
                        if let Some(raw) = raw_idx {
                            let resolved = if raw < 0 { len + raw } else { raw };
                            if resolved >= 0 && resolved < len {
                                return self.push(Value::String(graphemes[resolved as usize].clone()));
                            }
                        }
                        Err(VmError::Diagnostic(Diagnostic::new(
                            DiagCode::E600,
                            Span::new(0, 0),
                            "string grapheme index out of range",
                        )))
                    }
                    _ => Err(VmError::Diagnostic(Diagnostic::new(
                        DiagCode::E600,
                        Span::new(0, 0),
                        "not a list or string",
                    ))),
                }
            }
            Op::TryUnwrap => {
                // Handled in exec_loop so frame early-return can unwind cleanly.
                Err(VmError::InvalidOpcode(Op::TryUnwrap as u8))
            }
            Op::Effect => {
                // Pop and discard (side effect already happened).
                self.pop()?;
                Ok(())
            }
            Op::IsOk => {
                let v = self.pop()?;
                self.push(Value::Bool(matches!(v, Value::Ok(_))))
            }
            Op::UnwrapOk => match self.pop()? {
                Value::Ok(inner) => self.push(*inner),
                _ => Err(VmError::TypeMismatch("unwrap Ok")),
            },
            Op::IsErr => {
                let v = self.pop()?;
                self.push(Value::Bool(matches!(v, Value::Err(_))))
            }
            Op::UnwrapErr => match self.pop()? {
                Value::Err(inner) => self.push(*inner),
                _ => Err(VmError::TypeMismatch("unwrap Err")),
            },
            Op::IsVariant => {
                let enum_idx = self.read_u16(pc)?;
                let var_idx = self.read_u16(pc)?;
                let arity = self.read_u8(pc)? as usize;
                let enum_name = verified.get_string_const_ref(enum_idx)?;
                let variant_name = verified.get_string_const_ref(var_idx)?;
                let v = self.pop()?;
                let matched = matches!(
                    v,
                    Value::Enum(ref e)
                        if e.enum_name == enum_name
                            && e.variant_name == variant_name
                            && e.payload.len() == arity
                );
                self.push(Value::Bool(matched))
            }
            Op::GetVariantField => {
                let idx = self.read_u8(pc)? as usize;
                match self.pop()? {
                    Value::Enum(e) => {
                        let field = e
                            .payload
                            .get(idx)
                            .cloned()
                            .ok_or(VmError::TypeMismatch("enum field index"))?;
                        self.push(field)
                    }
                    _ => Err(VmError::TypeMismatch("enum variant field")),
                }
            }
            Op::IsRecord => {
                let v = self.pop()?;
                self.push(Value::Bool(matches!(v, Value::Record(_))))
            }
            Op::HasMember => {
                let key_idx = self.read_u16(pc)?;
                let key = verified.get_string_const_ref(key_idx)?;
                let v = self.pop()?;
                let matched = matches!(v, Value::Record(ref r) if r.contains_key(key));
                self.push(Value::Bool(matched))
            }
            Op::IsListLen => {
                let len = self.read_u16(pc)? as usize;
                let v = self.pop()?;
                let matched = matches!(v, Value::List(ref xs) if xs.len() == len);
                self.push(Value::Bool(matched))
            }
            Op::TrapMatch => Err(VmError::Diagnostic(Diagnostic::new(
                DiagCode::E600,
                Span::new(0, 0),
                "destructuring let pattern failed to match",
            ))),
            Op::MakeVariant => {
                let enum_idx = self.read_u16(pc)?;
                let var_idx = self.read_u16(pc)?;
                let argc = self.read_u8(pc)? as usize;
                let enum_name = verified.get_string_const_ref(enum_idx)?;
                let variant_name = verified.get_string_const_ref(var_idx)?;
                let mut payload = Vec::with_capacity(argc);
                for _ in 0..argc {
                    payload.push(self.pop()?);
                }
                payload.reverse();
                self.push(Value::Enum(Box::new(EnumValue::with_payload(
                    enum_name,
                    variant_name,
                    payload,
                ))))
            }
            Op::MakeOk => {
                let v = self.pop()?;
                self.push(Value::Ok(Box::new(v)))
            }
            Op::MakeErr => {
                let v = self.pop()?;
                self.push(Value::Err(Box::new(v)))
            }
            Op::ListLen => match self.pop()? {
                Value::List(xs) => self.push(Value::I64(xs.len() as i64)),
                _ => Err(VmError::Diagnostic(Diagnostic::new(
                    DiagCode::E600,
                    Span::new(0, 0),
                    "for-loop needs a list",
                ))),
            },
            Op::Halt => Ok(()),
        }
    }

    // ── Stack helpers ────────────────────────────────────────────

    #[inline]
    fn operand_base(&self) -> usize {
        self.frames
            .last()
            .map_or(0, |f| f.base_sp + f.local_count)
    }

    #[inline]
    fn push(&mut self, v: Value) -> Result<(), VmError> {
        if self.stack.len() >= MAX_STACK {
            return Err(VmError::StackOverflow);
        }
        self.stack.push(v);
        Ok(())
    }

    #[inline]
    fn pop(&mut self) -> Result<Value, VmError> {
        if self.stack.len() <= self.operand_base() {
            return Err(VmError::StackUnderflow);
        }
        self.stack.pop().ok_or(VmError::StackUnderflow)
    }

    #[inline]
    fn peek(&self) -> Result<&Value, VmError> {
        if self.stack.len() <= self.operand_base() {
            return Err(VmError::StackUnderflow);
        }
        self.stack.last().ok_or(VmError::StackUnderflow)
    }

    // ── Code reading ─────────────────────────────────────────────

    #[inline]
    fn read_u8(&self, pc: &mut usize) -> Result<u8, VmError> {
        if *pc >= self.chunk.code.len() {
            return Err(VmError::CodeOutOfBounds);
        }
        let b = self.chunk.code[*pc];
        *pc += 1;
        Ok(b)
    }

    fn read_u16(&self, pc: &mut usize) -> Result<u16, VmError> {
        let lo = self.read_u8(pc)? as u16;
        let hi = self.read_u8(pc)? as u16;
        Ok(lo | (hi << 8))
    }

    fn read_i64(&self, pc: &mut usize) -> Result<i64, VmError> {
        let mut bytes = [0u8; 8];
        for b in &mut bytes {
            *b = self.read_u8(pc)?;
        }
        Ok(i64::from_le_bytes(bytes))
    }

    fn read_u64(&self, pc: &mut usize) -> Result<u64, VmError> {
        let mut bytes = [0u8; 8];
        for b in &mut bytes {
            *b = self.read_u8(pc)?;
        }
        Ok(u64::from_le_bytes(bytes))
    }

    // ── Locals ───────────────────────────────────────────────────

    fn load_local(&self, slot: u16) -> Result<Value, VmError> {
        let frame = self.frames.last().ok_or(VmError::StackUnderflow)?;
        if slot as usize >= frame.local_count {
            return Err(VmError::InvalidLocal(slot));
        }
        self.stack
            .get(frame.base_sp + slot as usize)
            .cloned()
            .ok_or(VmError::InvalidLocal(slot))
    }

    fn store_local(&mut self, slot: u16, value: Value) -> Result<(), VmError> {
        let frame = self.frames.last().ok_or(VmError::StackUnderflow)?;
        if slot as usize >= frame.local_count {
            return Err(VmError::InvalidLocal(slot));
        }
        let idx = frame.base_sp + slot as usize;
        if idx >= self.stack.len() {
            return Err(VmError::InvalidLocal(slot));
        }
        self.stack[idx] = value;
        Ok(())
    }

    // ── Operations ───────────────────────────────────────────────

    fn e600(msg: &'static str) -> VmError {
        VmError::Diagnostic(Diagnostic::new(DiagCode::E600, Span::new(0, 0), msg))
    }

    fn binop_checked(&mut self, op: Op) -> Result<(), VmError> {
        let b = self.pop()?;
        let a = self.pop()?;
        let f64f = |x: f64, y: f64| match op {
            Op::Add => x + y,
            Op::Sub => x - y,
            Op::Mul => x * y,
            _ => x,
        };
        let i64_checked = |x: i64, y: i64| -> Result<i64, VmError> {
            match op {
                Op::Add => x
                    .checked_add(y)
                    .ok_or_else(|| Self::e600("integer overflow on addition")),
                Op::Sub => x
                    .checked_sub(y)
                    .ok_or_else(|| Self::e600("integer overflow on subtraction")),
                Op::Mul => x
                    .checked_mul(y)
                    .ok_or_else(|| Self::e600("integer overflow on multiplication")),
                _ => Ok(x),
            }
        };
        let u64_checked = |x: u64, y: u64| -> Result<u64, VmError> {
            match op {
                Op::Add => x
                    .checked_add(y)
                    .ok_or_else(|| Self::e600("integer overflow on addition")),
                Op::Sub => x
                    .checked_sub(y)
                    .ok_or_else(|| Self::e600("integer overflow on subtraction")),
                Op::Mul => x
                    .checked_mul(y)
                    .ok_or_else(|| Self::e600("integer overflow on multiplication")),
                _ => Ok(x),
            }
        };
        let result = match (a, b) {
            (Value::F64(x), Value::F64(y)) => Value::F64(f64f(x, y)),
            (Value::I64(x), Value::I64(y)) => Value::I64(i64_checked(x, y)?),
            (Value::U64(x), Value::U64(y)) => Value::U64(u64_checked(x, y)?),
            (Value::F64(x), Value::I64(y)) => Value::F64(f64f(x, y as f64)),
            (Value::I64(x), Value::F64(y)) => Value::F64(f64f(x as f64, y)),
            (Value::U64(x), Value::F64(y)) => Value::F64(f64f(x as f64, y)),
            (Value::F64(x), Value::U64(y)) => Value::F64(f64f(x, y as f64)),
            (Value::U64(x), Value::I64(y)) => {
                if y >= 0 {
                    Value::U64(u64_checked(x, y as u64)?)
                } else {
                    let neg_y = y.unsigned_abs();
                    match op {
                        Op::Add => Value::U64(
                            x.checked_sub(neg_y)
                                .ok_or_else(|| Self::e600("integer underflow on addition"))?,
                        ),
                        Op::Sub => Value::U64(
                            x.checked_add(neg_y)
                                .ok_or_else(|| Self::e600("integer overflow on subtraction"))?,
                        ),
                        _ => {
                            return Err(Self::e600(
                                "unsupported op on unsigned and negative integer",
                            ))
                        }
                    }
                }
            }
            (Value::I64(x), Value::U64(y)) => {
                if x >= 0 {
                    Value::U64(u64_checked(x as u64, y)?)
                } else {
                    return Err(Self::e600(
                        "unsupported op on negative integer and unsigned",
                    ));
                }
            }
            (Value::Quantity(x), Value::Quantity(y)) if x.unit == y.unit => {
                Value::quantity(crate::value::Quantity {
                    value: f64f(x.value, y.value),
                    unit: x.unit,
                })
            }
            (Value::Quantity(x), other) if op == Op::Mul && other.as_f64().is_some() => {
                Value::quantity(crate::value::Quantity {
                    value: x.value * other.as_f64().unwrap(),
                    unit: x.unit,
                })
            }
            (other, Value::Quantity(y)) if op == Op::Mul && other.as_f64().is_some() => {
                Value::quantity(crate::value::Quantity {
                    value: other.as_f64().unwrap() * y.value,
                    unit: y.unit,
                })
            }
            _ => return Err(VmError::TypeMismatch("arithmetic")),
        };
        self.push(result)
    }

    fn div_op(&mut self, a: Value, b: Value) -> Result<(), VmError> {
        let result = match (a, b) {
            (Value::F64(x), Value::F64(y)) => {
                if y == 0.0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::F64(x / y)
            }
            (Value::I64(x), Value::I64(y)) => {
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::I64(
                    x.checked_div(y)
                        .ok_or_else(|| Self::e600("integer overflow on division"))?,
                )
            }
            (Value::U64(x), Value::U64(y)) => {
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64(
                    x.checked_div(y)
                        .ok_or_else(|| Self::e600("integer overflow on division"))?,
                )
            }
            (Value::U64(x), Value::I64(y)) => {
                if y < 0 {
                    return Err(Self::e600(
                        "unsupported op on unsigned and negative integer",
                    ));
                }
                let yu = y as u64;
                if yu == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64(x / yu)
            }
            (Value::I64(x), Value::U64(y)) => {
                if x < 0 {
                    return Err(Self::e600(
                        "unsupported op on negative integer and unsigned",
                    ));
                }
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64((x as u64) / y)
            }
            (Value::F64(x), Value::I64(y)) => {
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::F64(x / y as f64)
            }
            (Value::I64(x), Value::F64(y)) => {
                if y == 0.0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::F64(x as f64 / y)
            }
            _ => return Err(VmError::TypeMismatch("division")),
        };
        self.push(result)
    }

    fn rem_op(&mut self, a: Value, b: Value) -> Result<(), VmError> {
        let result = match (a, b) {
            (Value::F64(x), Value::F64(y)) => {
                if y == 0.0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::F64(x % y)
            }
            (Value::I64(x), Value::I64(y)) => {
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::I64(
                    x.checked_rem(y)
                        .ok_or_else(|| Self::e600("integer overflow on remainder"))?,
                )
            }
            (Value::U64(x), Value::U64(y)) => {
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64(
                    x.checked_rem(y)
                        .ok_or_else(|| Self::e600("integer overflow on remainder"))?,
                )
            }
            (Value::U64(x), Value::I64(y)) => {
                if y < 0 {
                    return Err(Self::e600(
                        "unsupported op on unsigned and negative integer",
                    ));
                }
                let yu = y as u64;
                if yu == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64(x % yu)
            }
            (Value::I64(x), Value::U64(y)) => {
                if x < 0 {
                    return Err(Self::e600(
                        "unsupported op on negative integer and unsigned",
                    ));
                }
                if y == 0 {
                    return Err(Self::e600("division by zero"));
                }
                Value::U64((x as u64) % y)
            }
            _ => return Err(VmError::TypeMismatch("remainder")),
        };
        self.push(result)
    }

    fn cmp_op(&mut self, check: impl Fn(std::cmp::Ordering) -> bool) -> Result<(), VmError> {
        let b = self.pop()?;
        let a = self.pop()?;
        let result = match (a, b) {
            (Value::F64(x), Value::F64(y)) => {
                check(x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal))
            }
            (Value::I64(x), Value::I64(y)) => check(x.cmp(&y)),
            (Value::U64(x), Value::U64(y)) => check(x.cmp(&y)),
            (Value::F64(x), Value::I64(y)) => check(
                x.partial_cmp(&(y as f64))
                    .unwrap_or(std::cmp::Ordering::Equal),
            ),
            (Value::I64(x), Value::F64(y)) => check(
                (x as f64)
                    .partial_cmp(&y)
                    .unwrap_or(std::cmp::Ordering::Equal),
            ),
            (Value::String(x), Value::String(y)) => check(x.cmp(&y)),
            _ => return Err(VmError::TypeMismatch("comparison")),
        };
        self.push(Value::Bool(result))
    }

    fn call_host(
        &mut self,
        verified: VerifiedChunk<'a>,
        path_idx: u16,
        pos_argc: usize,
        named_pairs: usize,
    ) -> Result<(), VmError> {
        let op_base = self.operand_base();
        let needed = named_pairs
            .checked_mul(2)
            .and_then(|n| n.checked_add(pos_argc))
            .ok_or(VmError::StackUnderflow)?;
        if self.stack.len().saturating_sub(op_base) < needed {
            return Err(VmError::StackUnderflow);
        }

        if named_pairs == 0 {
            return self.finish_host_call(verified, path_idx, pos_argc, &[]);
        }

        if named_pairs <= INLINE_HOST_ARGS {
            let mut named_inline: [(String, Value); INLINE_HOST_ARGS] = [
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
                (String::new(), Value::Null),
            ];
            for i in (0..named_pairs).rev() {
                let val = self.pop()?;
                let key = match self.pop()? {
                    Value::String(k) => k,
                    _ => return Err(VmError::TypeMismatch("named argument key")),
                };
                named_inline[i] = (key, val);
            }
            return self.finish_host_call(verified, path_idx, pos_argc, &named_inline[..named_pairs]);
        }

        let mut named_heap = Vec::with_capacity(named_pairs);
        for _ in 0..named_pairs {
            let val = self.pop()?;
            let key = match self.pop()? {
                Value::String(k) => k,
                _ => return Err(VmError::TypeMismatch("named argument key")),
            };
            named_heap.push((key, val));
        }
        named_heap.reverse();
        self.finish_host_call(verified, path_idx, pos_argc, &named_heap)
    }

    fn finish_host_call(
        &mut self,
        verified: VerifiedChunk<'a>,
        path_idx: u16,
        pos_argc: usize,
        named_args: &[(String, Value)],
    ) -> Result<(), VmError> {
        let pos_start = self.stack.len() - pos_argc;
        if path_idx == 0xFFFF {
            self.stack.truncate(pos_start);
            let _callee = self.pop()?;
            return self.push(Value::Null);
        }

        let path = verified.get_string_const_ref(path_idx)?;
        let span = Span::new(0, 0);

        let call_res = {
            let pos_args = &self.stack[pos_start..];
            route_call(
                self.host,
                self.extension_registry.as_registry(),
                &mut self.prepared_cache,
                &self.call_context,
                self.sentinel_gate.as_deref_mut(),
                &mut self.last_extension_outcome,
                &mut self.budget,
                path,
                pos_args,
                named_args,
                span,
            )
        };
        self.stack.truncate(pos_start);
        let result = call_res?;
        self.push(result)
    }

    fn push_user_frame(&mut self, fn_idx: u16, argc: usize, pc: &mut usize) -> Result<(), VmError> {
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(VmError::CallDepthExceeded);
        }
        let (param_count, local_count, code_offset, budget_steps) = {
            let meta = self
                .chunk
                .functions
                .get(fn_idx as usize)
                .ok_or(VmError::InvalidFunction(fn_idx))?;
            (
                meta.param_count as usize,
                meta.local_count as usize,
                meta.code_offset as usize,
                meta.budget_steps,
            )
        };

        if budget_steps > 0 {
            self.budget.steps_left = self.budget.steps_left.min(budget_steps);
        }

        let caller_op_base = self.operand_base();
        let available_args = self.stack.len().saturating_sub(caller_op_base);
        if argc > available_args {
            return Err(VmError::StackUnderflow);
        }
        let base_sp = self.stack.len() - argc;
        let keep = param_count.min(local_count);
        if argc > keep {
            self.stack.truncate(base_sp + keep);
        }
        let frame_end = base_sp
            .checked_add(local_count)
            .ok_or(VmError::StackOverflow)?;
        if frame_end > MAX_STACK {
            return Err(VmError::StackOverflow);
        }
        if self.stack.len() < frame_end {
            self.stack.resize(frame_end, Value::Null);
        }

        let return_pc = *pc;
        self.frames.push(CallFrame {
            return_pc,
            base_sp,
            local_count,
        });
        *pc = code_offset;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bind::LocalHost;
    use crate::bytecode::compiler::{compile, compile_expr};
    use crate::parse::parse_cell;

    fn run_cell(src: &str) -> Result<Value, VmError> {
        let expr = parse_cell(src).expect("parse");
        let chunk = compile_expr(&expr).expect("compile");
        let mut host = LocalHost::default();
        let mut vm = Vm::new(&chunk, &mut host, Budget::default());
        vm.run()
    }

    #[test]
    fn vm_arithmetic() {
        let v = run_cell("= 1 + 2 * 3").expect("vm");
        assert_eq!(v, Value::I64(7));
    }

    #[test]
    fn vm_float_arithmetic() {
        let v = run_cell("= 1.5 + 2.5").expect("vm");
        assert_eq!(v, Value::F64(4.0));
    }

    #[test]
    fn vm_division_by_zero() {
        let err = run_cell("= 1 / 0").expect_err("should error");
        assert!(matches!(err, VmError::Diagnostic(_)));
    }

    #[test]
    fn vm_float_division_by_zero() {
        let err = run_cell("= 1.0 / 0.0").expect_err("should error");
        assert!(matches!(err, VmError::Diagnostic(_)));
    }

    #[test]
    fn vm_comparison() {
        let v = run_cell("= 3 > 2").expect("vm");
        assert_eq!(v, Value::Bool(true));

        let v = run_cell("= 2 > 3").expect("vm");
        assert_eq!(v, Value::Bool(false));
    }

    #[test]
    fn vm_logical_and() {
        let v = run_cell("= true && false").expect("vm");
        assert_eq!(v, Value::Bool(false));

        let v = run_cell("= true && true").expect("vm");
        assert_eq!(v, Value::Bool(true));
    }

    #[test]
    fn vm_logical_or() {
        let v = run_cell("= false || true").expect("vm");
        assert_eq!(v, Value::Bool(true));
    }

    #[test]
    fn vm_negation() {
        let v = run_cell("= -5").expect("vm");
        assert_eq!(v, Value::I64(-5));
    }

    #[test]
    fn vm_not() {
        let v = run_cell("= !true").expect("vm");
        assert_eq!(v, Value::Bool(false));
    }

    #[test]
    fn vm_string_literal() {
        let v = run_cell(r#"= "hello""#).expect("vm");
        assert_eq!(v, Value::String("hello".into()));
    }

    #[test]
    fn vm_list_literal() {
        let v = run_cell("= [1, 2, 3]").expect("vm");
        match v {
            Value::List(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(items[0], Value::I64(1));
                assert_eq!(items[1], Value::I64(2));
                assert_eq!(items[2], Value::I64(3));
            }
            _ => panic!("expected list"),
        }
    }

    #[test]
    fn vm_record_literal() {
        let v = run_cell("= { x: 1, y: 2 }").expect("vm");
        match v {
            Value::Record(fields) => {
                assert_eq!(fields.len(), 2);
                assert_eq!(fields.get("x"), Some(&Value::I64(1)));
                assert_eq!(fields.get("y"), Some(&Value::I64(2)));
            }
            _ => panic!("expected record"),
        }
    }

    #[test]
    fn vm_member_access() {
        let v = run_cell("= { x: 42, y: 10 }.x").expect("vm");
        assert_eq!(v, Value::I64(42));
    }

    #[test]
    fn vm_index_access() {
        let v = run_cell("= [10, 20, 30][1]").expect("vm");
        assert_eq!(v, Value::I64(20));
    }

    #[test]
    fn vm_index_out_of_bounds() {
        let err = run_cell("= [10, 20, 30][10]").expect_err("oob must trap E600");
        assert!(matches!(err, VmError::Diagnostic(d) if d.code == DiagCode::E600));
    }

    #[test]
    fn vm_remainder() {
        let v = run_cell("= 10 % 3").expect("vm");
        assert_eq!(v, Value::I64(1));
    }

    #[test]
    fn vm_null_literal() {
        let v = run_cell("= null").expect("vm");
        assert_eq!(v, Value::Null);
    }

    #[test]
    fn vm_bool_literals() {
        let v = run_cell("= true").expect("vm");
        assert_eq!(v, Value::Bool(true));

        let v = run_cell("= false").expect("vm");
        assert_eq!(v, Value::Bool(false));
    }

    #[test]
    fn vm_uint_literal() {
        let v = run_cell("= 42u64").expect("vm");
        assert_eq!(v, Value::U64(42));
    }

    #[test]
    fn vm_nested_arithmetic() {
        let v = run_cell("= (1 + 2) * (3 + 4)").expect("vm");
        assert_eq!(v, Value::I64(21));
    }

    #[test]
    fn vm_equality() {
        let v = run_cell("= 42 == 42").expect("vm");
        assert_eq!(v, Value::Bool(true));

        let v = run_cell("= 42 != 43").expect("vm");
        assert_eq!(v, Value::Bool(true));
    }

    #[test]
    fn vm_string_equality() {
        let v = run_cell(r#"= "abc" == "abc""#).expect("vm");
        assert_eq!(v, Value::Bool(true));
    }

    #[test]
    fn vm_program_with_function() {
        use crate::parse::parse_program;
        let src =
            "fn double(x: i64) -> i64 { return x + x; } fn main() -> i64 { return double(21); }";
        let prog = parse_program(src).expect("parse");
        let chunk = compile(&prog).expect("compile");
        let mut host = LocalHost::default();
        let mut vm = Vm::new(&chunk, &mut host, Budget::default());

        // Run the preamble (which just has Halt).
        vm.run().expect("run preamble");

        // Now call main.
        let main_idx = chunk.find_function("main").expect("main exists");
        let result = vm.call_function(main_idx, &[]).expect("call main");
        assert_eq!(result, Value::I64(42));
    }

    #[test]
    fn vm_program_with_if() {
        use crate::parse::parse_program;
        let src = "fn sign(x: i64) -> i64 { if x > 0 { return 1; } else { return -1; } }";
        let prog = parse_program(src).expect("parse");
        let chunk = compile(&prog).expect("compile");
        let mut host = LocalHost::default();

        let mut vm = Vm::new(&chunk, &mut host, Budget::default());
        vm.run().expect("preamble");

        let sign_idx = chunk.find_function("sign").expect("sign exists");
        let r1 = vm.call_function(sign_idx, &[Value::I64(5)]).expect("call");
        assert_eq!(r1, Value::I64(1));

        let r2 = vm.call_function(sign_idx, &[Value::I64(-5)]).expect("call");
        assert_eq!(r2, Value::I64(-1));
    }

    #[test]
    fn vm_program_with_while() {
        use crate::parse::parse_program;
        let src = "fn sum_to(n: i64) budget(steps: 10000) -> i64 { let s = 0; let i = 0; while i < n { s = s + i; i = i + 1; } return s; }";
        let prog = parse_program(src).expect("parse");
        let chunk = compile(&prog).expect("compile");
        let mut host = LocalHost::default();

        let mut vm = Vm::new(&chunk, &mut host, Budget::default());
        vm.run().expect("preamble");

        let idx = chunk.find_function("sum_to").expect("function exists");
        let result = vm.call_function(idx, &[Value::I64(10)]).expect("call");
        assert_eq!(result, Value::I64(45)); // 0+1+2+...+9 = 45
    }

    #[test]
    fn vm_program_with_for() {
        use crate::parse::parse_program;
        let src = "fn sum_list() budget(steps: 10000) -> i64 { let s = 0; for x in [1, 2, 3, 4, 5] { s = s + x; } return s; }";
        let prog = parse_program(src).expect("parse");
        let chunk = compile(&prog).expect("compile");
        let mut host = LocalHost::default();

        let mut vm = Vm::new(&chunk, &mut host, Budget::default());
        vm.run().expect("preamble");

        let idx = chunk.find_function("sum_list").expect("function exists");
        let result = vm.call_function(idx, &[]).expect("call");
        assert_eq!(result, Value::I64(15));
    }

    #[test]
    fn vm_quantity_add_same_unit() {
        let v = run_cell("= 500ms + 20ms").expect("vm");
        match v {
            Value::Quantity(q) => {
                assert_eq!(q.unit, "ms");
                assert!((q.value - 520.0).abs() < 1e-9, "got {}", q.value);
            }
            other => panic!("expected Quantity, got {other:?}"),
        }
    }

    #[test]
    fn vm_quantity_mismatched_units_fail() {
        let err = run_cell("= 500ms + 1s").expect_err("unit mismatch");
        assert!(matches!(err, VmError::TypeMismatch(_)));
    }

    #[test]
    fn vm_ast_parity_patterns_letpat_try_budget_and_args() {
        use crate::eval::{Engine, Env};
        use crate::parse::parse_program;

        // 1. Destructuring LetPat + Match on Some/None/Ok/Err/List/Record/Enum + Try unwrap
        let src = r#"
enum Color { Red, Rgb(i64, i64, i64) }
fn inspect_all(opt: Option<i64>, res: i64, tag: i64) -> i64 {
    let [a, b] = [10, 20];
    let { x, y } = { x: 3, y: 4 };
    let mut v_opt = 0;
    match opt {
        Some(n) => { v_opt = n + 1; }
        None => { v_opt = 0; }
    }
    let r_val = if res > 0 { Ok(res * 2) } else { Err("neg") };
    let mut v_res = 0;
    match r_val {
        Ok(k) => { v_res = k; }
        Err(_e) => { v_res = -1; }
    }
    let c = if tag == 1 { Color.Rgb(1, 2, 3) } else { Color.Red };
    let mut v_col = 0;
    match c {
        Color.Rgb(r, g, bl) => { v_col = r + g + bl; }
        Color.Red => { v_col = 9; }
        _ => { v_col = 0; }
    }
    let unwrapped = Ok(5)?;
    return a + b + x + y + v_opt + v_res + v_col + unwrapped;
}
"#;
        let prog = parse_program(src).expect("parse");
        let chunk = compile(&prog).expect("compile");
        let idx = chunk.find_function("inspect_all").expect("fn");

        for (opt, res, tag) in [
            (Value::option_some(Value::I64(7)), Value::I64(4), Value::I64(1)),
            (Value::option_none(), Value::I64(-1), Value::I64(0)),
        ] {
            let mut h1 = LocalHost::default();
            let mut vm = Vm::new(&chunk, &mut h1, Budget::default());
            vm.run().expect("preamble");
            let vm_out = vm
                .call_function(idx, &[opt.clone(), res.clone(), tag.clone()])
                .expect("vm call");

            let mut h2 = LocalHost::default();
            let mut engine = Engine::new(&mut h2, Budget::default());
            let mut env = Env::default();
            let ast_out = engine
                .call_function(&prog, "inspect_all", vec![opt, res, tag], &mut env)
                .expect("ast call");
            assert_eq!(vm_out, ast_out);
        }

        // 2. Try (?) inside a function early-returns Err/None; at top-level propagates E600
        let err_try =
            parse_program(r#"fn fail_try() -> Result<i64, string> { let x = Err("boom")? + 1; return Ok(x); }"#)
                .unwrap();
        let err_chunk = compile(&err_try).unwrap();
        let mut h = LocalHost::default();
        let mut vm = Vm::new(&err_chunk, &mut h, Budget::default());
        vm.run().unwrap();
        let f_idx = err_chunk.find_function("fail_try").unwrap();
        assert_eq!(
            vm.call_function(f_idx, &[]).unwrap(),
            Value::Err(Box::new(Value::String("boom".into())))
        );
        assert!(matches!(
            run_cell(r#"= Err("boom")?"#),
            Err(VmError::Diagnostic(d)) if d.code == DiagCode::E600
        ));

        // 3. Named + positional args on host call + positional string pairs NOT misclassified
        let query_src = r#"fn q() -> List { return graph.query("s", "p", take: 3); }"#;
        let q_prog = parse_program(query_src).unwrap();
        let q_chunk = compile(&q_prog).unwrap();
        let mut qh = LocalHost {
            query_rows: 10,
            ..LocalHost::default()
        };
        let mut qvm = Vm::new(&q_chunk, &mut qh, Budget::default());
        qvm.run().unwrap();
        let q_idx = q_chunk.find_function("q").unwrap();
        let q_res = qvm.call_function(q_idx, &[]).expect("query");
        assert_eq!(q_res, Value::List(vec![Value::I64(1); 3]));

        // Positional even string pair ("hello", "world") stays positional
        let str_src = r#"fn eqs() -> bool { return str.eq("hello", "hello"); }"#;
        let str_prog = parse_program(str_src).unwrap();
        let str_chunk = compile(&str_prog).unwrap();
        let mut sh = LocalHost::default();
        let mut svm = Vm::new(&str_chunk, &mut sh, Budget::default());
        svm.run().unwrap();
        let eqs_idx = str_chunk.find_function("eqs").unwrap();
        assert_eq!(svm.call_function(eqs_idx, &[]).unwrap(), Value::Bool(true));

        // 4. Function budget_steps is enforced by the VM
        let spin_src = r#"fn spin() budget(steps: 5) -> i64 { let i = 0; while i < 100 { i = i + 1; } return i; }"#;
        let spin_prog = parse_program(spin_src).unwrap();
        let spin_chunk = compile(&spin_prog).unwrap();
        let mut bh = LocalHost::default();
        let mut bvm = Vm::new(&spin_chunk, &mut bh, Budget::default());
        bvm.run().unwrap();
        let s_idx = spin_chunk.find_function("spin").unwrap();
        assert!(matches!(
            bvm.call_function(s_idx, &[]),
            Err(VmError::Diagnostic(d)) if d.code == DiagCode::E400
        ));

        // 5. Out-of-bounds local load fails closed instead of returning Null
        let mut bad_chunk = Chunk::new();
        bad_chunk.top_locals = 0;
        bad_chunk.emit_op(Op::LoadVar);
        bad_chunk.emit_u16(0);
        bad_chunk.emit_op(Op::Halt);
        let mut bh2 = LocalHost::default();
        let mut bvm2 = Vm::new(&bad_chunk, &mut bh2, Budget::default());
        assert!(matches!(bvm2.run(), Err(VmError::InvalidLocal(0))));
    }
}
