//! Regression and contract tests for Wave 1a `OPT-P2-VIBE-VM` optimisations.

use super::{
    compile,
    op::{Chunk, Const, FuncMeta, Op},
    task_admission::{reset_validation_calls, validation_calls, VerifiedChunk},
    vm::{Vm, VmError, MAX_CALL_DEPTH},
};
use crate::{
    bind::LocalHost,
    budget::Budget,
    eval::{Engine, Env},
    extension_registry::ExtensionRegistry,
    parse::parse_program,
    value::Value,
};

#[test]
fn deep_iterative_call_user_over_500_frames_without_overflow() {
    let src = r#"
fn countdown(n: i64) budget(steps: 200000) -> i64 {
    if n <= 0 {
        return 0;
    }
    return countdown(n - 1) + 1;
}
"#;
    let prog = parse_program(src).expect("parse");
    let chunk = compile(&prog).expect("compile");
    let idx = chunk.find_function("countdown").expect("countdown");

    // Run on a deliberately small OS stack (512 KiB) so native recursion over 600 frames would overflow.
    let result = std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(move || {
            let verified = VerifiedChunk::new(&chunk).expect("verify");
            let mut host = LocalHost::default();
            let mut vm = Vm::from_verified(verified, &mut host, Budget::default());
            vm.call_function(idx, &[Value::I64(600)])
        })
        .expect("spawn")
        .join()
        .expect("thread must not overflow");

    assert_eq!(result.expect("countdown(600)"), Value::I64(600));
}

#[test]
fn deep_iterative_call_user_over_500_frames_direct_chunk() {
    let mut chunk = Chunk::new();
    // fn f(n: i64) -> i64 { if n == 0 { return 0; } return f(n - 1) + 1; }
    chunk.emit_op(Op::LoadVar);
    chunk.emit_u16(0);
    chunk.emit_op(Op::PushInt);
    chunk.emit_i64(0);
    chunk.emit_op(Op::Eq);
    chunk.emit_op(Op::JumpIfFalse);
    let else_patch = chunk.code.len();
    chunk.emit_u16(0);
    chunk.emit_op(Op::PushInt);
    chunk.emit_i64(0);
    chunk.emit_op(Op::Return);
    let else_off = chunk.current_offset();
    chunk.patch_u16(else_patch, else_off);
    chunk.emit_op(Op::LoadVar);
    chunk.emit_u16(0);
    chunk.emit_op(Op::PushInt);
    chunk.emit_i64(1);
    chunk.emit_op(Op::Sub);
    chunk.emit_op(Op::CallUser);
    chunk.emit_u16(0);
    chunk.emit_u8(1);
    chunk.emit_op(Op::PushInt);
    chunk.emit_i64(1);
    chunk.emit_op(Op::Add);
    chunk.emit_op(Op::Return);
    chunk.functions.push(FuncMeta {
        name: "countdown".into(),
        param_count: 1,
        local_count: 1,
        code_offset: 0,
        budget_steps: 200_000,
    });

    let mut host = LocalHost::default();
    let mut vm = Vm::new(&chunk, &mut host, Budget::default());
    let ok = vm
        .call_function(0, &[Value::I64(600)])
        .expect("600 frames succeed");
    assert_eq!(ok, Value::I64(600));

    let err = vm
        .call_function(0, &[Value::I64((MAX_CALL_DEPTH + 10) as i64)])
        .expect_err("must fail closed beyond MAX_CALL_DEPTH");
    assert_eq!(err, VmError::CallDepthExceeded);
}

#[test]
fn verified_chunk_validates_once_across_calls_and_vms() {
    let src = "fn add1(x: i64) -> i64 { return x + 1; }";
    let prog = parse_program(src).expect("parse");
    let chunk = compile(&prog).expect("compile");
    let idx = chunk.find_function("add1").expect("add1");

    reset_validation_calls();
    let verified = VerifiedChunk::new(&chunk).expect("verify");
    assert_eq!(validation_calls(), 1);

    // Reusing VerifiedChunk across multiple VMs and calls performs zero re-validations.
    for x in 0..5i64 {
        let mut host = LocalHost::default();
        let mut vm = Vm::from_verified(verified, &mut host, Budget::default());
        assert_eq!(vm.run().expect("preamble"), Value::Null);
        assert_eq!(vm.call_function(idx, &[Value::I64(x)]).unwrap(), Value::I64(x + 1));
        assert_eq!(vm.call_function(idx, &[Value::I64(x + 10)]).unwrap(), Value::I64(x + 11));
    }
    assert_eq!(validation_calls(), 1, "VerifiedChunk must not re-validate");

    // Vm::new validates lazily at most once per VM instance.
    reset_validation_calls();
    let mut host = LocalHost::default();
    let mut vm = Vm::new(&chunk, &mut host, Budget::default());
    assert_eq!(validation_calls(), 0);
    vm.run().expect("preamble");
    assert_eq!(validation_calls(), 1);
    assert_eq!(vm.call_function(idx, &[Value::I64(41)]).unwrap(), Value::I64(42));
    assert_eq!(vm.call_function(idx, &[Value::I64(99)]).unwrap(), Value::I64(100));
    assert_eq!(validation_calls(), 1);
}

#[test]
fn chunk_add_string_and_iri_dedup_and_sync_external_edits() {
    let mut chunk = Chunk::new();
    let mut expected = Vec::new();
    for i in 0..1000usize {
        let s = format!("sym_{i}");
        let first = chunk.add_string(&s);
        let second = chunk.add_string(&s);
        assert_eq!(first, second);
        expected.push(first);
    }
    for i in 0..1000usize {
        let s = format!("sym_{i}");
        assert_eq!(chunk.add_string(&s), expected[i]);
    }
    assert_eq!(chunk.constants.len(), 1000);

    // Same text as IRI lives in its own constant slot and deduplicates independently.
    let iri0 = chunk.add_iri("sym_0");
    let iri0_dup = chunk.add_iri("sym_0");
    assert_eq!(iri0, iri0_dup);
    assert_ne!(iri0, expected[0]);

    // Structural PartialEq ignores interning cache state.
    let decoded = super::decode_chunk(&super::encode_chunk(&chunk)).expect("roundtrip");
    assert_eq!(chunk, decoded);

    // Direct external push/truncate/stale-hit overwrite stays consistent on subsequent interns.
    chunk.constants.push(Const::String("external".into()));
    assert_eq!(chunk.add_string("external"), 1001);
    chunk.constants[0] = Const::String("replaced".into());
    assert_eq!(chunk.add_string("sym_0"), 1002);
    assert_eq!(chunk.add_string("replaced"), 0);
}

#[test]
fn vm_and_engine_share_builtin_providers_until_mutated() {
    let prog = parse_program("fn noop() -> i64 { return 1; }").expect("parse");
    let chunk = compile(&prog).expect("compile");
    let mut h1 = LocalHost::default();
    let vm = Vm::new(&chunk, &mut h1, Budget::default());
    let shared = ExtensionRegistry::builtin_providers();
    assert!(std::ptr::eq(vm.extension_registry(), shared));

    let mut h2 = LocalHost::default();
    let mut engine = Engine::new(&mut h2, Budget::default());
    assert!(std::ptr::eq(engine.extension_registry(), shared));

    // Copy-on-write detaches cleanly on first mutable access.
    let _ = engine.extension_registry_mut();
    assert!(!std::ptr::eq(engine.extension_registry(), shared));
    assert_eq!(engine.extension_registry().active_count(), shared.active_count());
}

#[test]
fn eval_calls_and_lambdas_preserve_aliases_and_enums() {
    let src = r#"
import "vibe:0.1/math" as m;
enum Tag { A(i64) }
fn double_max(x: i64) -> i64 {
    return m.max(x, 2) * 2;
}
fn run_all() -> i64 {
    let xs = [1, 3, 5].map(|x| x + 0);
    let t = Tag.A(double_max(xs[0]) + double_max(xs[1]) + double_max(xs[2]));
    match t {
        Tag.A(n) => { return n + m.max(0, 1); }
        _ => { return 0; }
    }
}
"#;
    let prog = parse_program(src).expect("parse");
    let mut host = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::with_program(&mut host, Budget::default(), &prog);
    engine.eval_program(&prog, &mut env).expect("eval_program");
    let out = engine
        .call_function(&prog, "run_all", vec![], &mut env)
        .expect("run_all");
    // double_max(1)=4, double_max(3)=6, double_max(5)=10 -> sum 20 + max(0,1)=21
    assert_eq!(out, Value::I64(21));
    assert_eq!(env.aliases.get("m").map(String::as_str), Some("math"));
    assert!(env.enums.contains_key("Tag"));
}
