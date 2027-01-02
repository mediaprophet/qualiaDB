// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Differential AST-vs-`VBC1` bytecode parity and `Option<T>` / `?` (`VBC-009`) tests.

use super::{
    codec::{decode_chunk, encode_chunk},
    compiler::{compile, compile_expr, CompileError},
    vm::{Vm, VmError},
};
use crate::{
    bind::LocalHost,
    budget::Budget,
    check::{check_cell, check_program},
    error::DiagCode,
    eval::{Engine, Env},
    parse::{parse_cell, parse_program},
    value::Value,
};

fn eval_both_fn(src: &str, fn_name: &str, args: &[Value]) -> (Result<Value, DiagCode>, Result<Value, DiagCode>) {
    let prog = parse_program(src).expect("parse_program");
    check_program(&prog).expect("check_program");

    // AST evaluation
    let mut ast_host = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::with_program(&mut ast_host, Budget::default(), &prog);
    engine.eval_program(&prog, &mut env).expect("ast preamble");
    let ast_res = engine
        .call_function(&prog, fn_name, args.to_vec(), &mut env)
        .map_err(|d| d.code);

    // Bytecode compilation -> encode -> decode -> VM execution
    let raw_chunk = compile(&prog).expect("bytecode compile");
    let chunk = decode_chunk(&encode_chunk(&raw_chunk)).expect("VBC1 roundtrip");
    let mut vm_host = LocalHost::default();
    let mut vm = Vm::new(&chunk, &mut vm_host, Budget::default());
    vm.run().expect("vm preamble");
    let fn_idx = chunk.find_function(fn_name).expect("find_function");
    let vm_res = vm.call_function(fn_idx, args).map_err(|e| match e {
        VmError::Diagnostic(d) => d.code,
        other => panic!("unexpected non-diagnostic VmError: {other}"),
    });

    (ast_res, vm_res)
}

fn eval_both_cell(src: &str) -> (Result<Value, DiagCode>, Result<Value, DiagCode>) {
    let expr = parse_cell(src).expect("parse_cell");
    check_cell(&expr).expect("check_cell");

    let mut ast_host = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::new(&mut ast_host, Budget::default());
    let ast_res = engine.eval_expr(&expr, &mut env).map_err(|d| d.code);

    let raw_chunk = compile_expr(&expr).expect("compile_expr");
    let chunk = decode_chunk(&encode_chunk(&raw_chunk)).expect("VBC1 roundtrip");
    let mut vm_host = LocalHost::default();
    let mut vm = Vm::new(&chunk, &mut vm_host, Budget::default());
    let vm_res = vm.run().map_err(|e| match e {
        VmError::Diagnostic(d) => d.code,
        other => panic!("unexpected non-diagnostic VmError: {other}"),
    });

    (ast_res, vm_res)
}

#[test]
fn vbc009_option_some_none_distinct_from_null_and_pattern_matching() {
    let src = r#"
pure fn classify_opt(x: Option<i64>) -> i64 {
    let mut out = 0;
    match x {
        Some(n) => { out = n + 10; }
        None => { out = -1; }
    }
    return out;
}

pure fn classify_qualified(x: Option<i64>) -> i64 {
    let mut out = 0;
    match x {
        Option.Some(n) => { out = n * 3; }
        Option.None => { out = -9; }
    }
    return out;
}

pure fn option_identity_checks() -> List<bool> {
    let n = None;
    let qn = Option.None;
    let sn = Some(null);
    let qs = Option.Some(42);
    let Some(unpacked) = qs;
    return [
        n == qn,
        n != null,
        sn != n,
        sn != null,
        !n,
        if sn { true } else { false },
        if n { false } else { true },
        unpacked == 42
    ];
}
"#;
    for (arg, expected1, expected2) in [
        (Value::option_some(Value::I64(5)), 15, 15),
        (Value::option_none(), -1, -9),
    ] {
        let (a1, v1) = eval_both_fn(src, "classify_opt", std::slice::from_ref(&arg));
        assert_eq!(a1, Ok(Value::I64(expected1)));
        assert_eq!(a1, v1);

        let (a2, v2) = eval_both_fn(src, "classify_qualified", std::slice::from_ref(&arg));
        assert_eq!(a2, Ok(Value::I64(expected2)));
        assert_eq!(a2, v2);
    }

    let (a_chk, v_chk) = eval_both_fn(src, "option_identity_checks", &[]);
    assert_eq!(a_chk, Ok(Value::List(vec![Value::Bool(true); 8])));
    assert_eq!(a_chk, v_chk);
}

#[test]
fn vbc009_try_operator_early_returns_from_functions_and_traps_at_top_level() {
    let src = r#"
pure fn maybe_double(x: i64) -> Option<i64> {
    if x < 0 {
        return None;
    }
    return Some(x * 2);
}

pure fn compute_opt(x: i64) -> Option<i64> {
    // Pending stack operands (100, 3) must unwind cleanly when maybe_double(x)? returns None.
    let v = 100 + (3 * maybe_double(x)?);
    return Some(v);
}

pure fn caller_catches_opt(x: i64) -> i64 {
    let r = compute_opt(x);
    match r {
        Some(n) => { return n; }
        None => { return -77; }
    }
}

pure fn try_div(a: i64, b: i64) -> Result<i64, string> {
    if b == 0 {
        return Err("div0");
    }
    return Ok(a / b);
}

pure fn chain_res(a: i64, b: i64) -> Result<i64, string> {
    let q = 10 + (2 * try_div(a, b)?);
    return Ok(q);
}

pure fn caller_catches_res(a: i64, b: i64) -> i64 {
    let r = chain_res(a, b);
    match r {
        Ok(v) => { return v; }
        Err(_e) => { return -99; }
    }
}
"#;
    assert_eq!(
        eval_both_fn(src, "compute_opt", &[Value::I64(4)]),
        (
            Ok(Value::option_some(Value::I64(124))),
            Ok(Value::option_some(Value::I64(124)))
        )
    );
    assert_eq!(
        eval_both_fn(src, "compute_opt", &[Value::I64(-1)]),
        (Ok(Value::option_none()), Ok(Value::option_none()))
    );
    assert_eq!(
        eval_both_fn(src, "caller_catches_opt", &[Value::I64(-1)]),
        (Ok(Value::I64(-77)), Ok(Value::I64(-77)))
    );
    assert_eq!(
        eval_both_fn(src, "chain_res", &[Value::I64(20), Value::I64(4)]),
        (
            Ok(Value::Ok(Box::new(Value::I64(20)))),
            Ok(Value::Ok(Box::new(Value::I64(20))))
        )
    );
    assert_eq!(
        eval_both_fn(src, "chain_res", &[Value::I64(20), Value::I64(0)]),
        (
            Ok(Value::Err(Box::new(Value::String("div0".into())))),
            Ok(Value::Err(Box::new(Value::String("div0".into()))))
        )
    );
    assert_eq!(
        eval_both_fn(src, "caller_catches_res", &[Value::I64(20), Value::I64(0)]),
        (Ok(Value::I64(-99)), Ok(Value::I64(-99)))
    );

    // Top-level `?` outside any function raises E600 in both AST and VM.
    assert_eq!(
        eval_both_cell(r#"= Err("top")?"#),
        (Err(DiagCode::E600), Err(DiagCode::E600))
    );
    assert_eq!(
        eval_both_cell("= None?"),
        (Err(DiagCode::E600), Err(DiagCode::E600))
    );
}

#[test]
fn vbc009_ast_try_inside_transaction_aborts_and_early_returns() {
    let src = r#"
requires [ capability("graph.write") ];
effect fn tx_fail() -> Result<i64, string> {
    transaction {
        let _x = Err("rollback")?;
        graph.commit()?;
    };
    return Ok(1);
}
"#;
    let prog = parse_program(src).expect("parse");
    check_program(&prog).expect("check");
    let mut host = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::with_program(&mut host, Budget::default(), &prog);
    let res = engine
        .call_function(&prog, "tx_fail", vec![], &mut env)
        .expect("early returns Err");
    assert_eq!(res, Value::Err(Box::new(Value::String("rollback".into()))));
    assert_eq!(host.committed, 0);
}

#[test]
fn parity_checked_integer_overflow_and_underflow() {
    for cell in [
        "= 9223372036854775807 + 1",
        "= -9223372036854775807 - 2",
        "= 9223372036854775807 * 2",
        "= (-9223372036854775807 - 1) / -1",
        "= -(-9223372036854775807 - 1)",
        "= 18446744073709551615u64 + 1u64",
        "= 0u64 - 1u64",
        "= 18446744073709551615u64 * 2u64",
        "= -1u64",
    ] {
        let (ast_r, vm_r) = eval_both_cell(cell);
        assert_eq!(ast_r, Err(DiagCode::E600), "AST expected E600 on `{cell}`");
        assert_eq!(vm_r, Err(DiagCode::E600), "VM expected E600 on `{cell}`");
    }
    assert_eq!(
        eval_both_cell("= -0u64"),
        (Ok(Value::U64(0)), Ok(Value::U64(0)))
    );
}

#[test]
fn parity_color_literals_produce_identical_srgb_record() {
    for cell in ["= #f80", "= #ff2d95", "= #123456cc"] {
        let (ast_r, vm_r) = eval_both_cell(cell);
        assert!(ast_r.is_ok(), "AST color literal `{cell}` failed");
        assert_eq!(ast_r, vm_r, "color mismatch on `{cell}`");
        if let Ok(Value::Record(map)) = ast_r {
            assert_eq!(map.len(), 6);
            assert_eq!(map.get("space"), Some(&Value::String("srgb".into())));
        } else {
            panic!("expected Record for color literal `{cell}`");
        }
    }
}

#[test]
fn parity_list_oob_and_for_loop_over_null_elements() {
    assert_eq!(
        eval_both_cell("= [10, 20, 30][3]"),
        (Err(DiagCode::E600), Err(DiagCode::E600))
    );
    assert_eq!(
        eval_both_cell("= [10, 20, 30][-4]"),
        (Err(DiagCode::E600), Err(DiagCode::E600))
    );
    assert_eq!(
        eval_both_cell("= [10, 20, 30][-1]"),
        (Ok(Value::I64(30)), Ok(Value::I64(30)))
    );

    let src = r#"
fn count_and_sum_with_nulls() budget(steps: 1000) -> Record {
    let mut count = 0;
    let mut non_null_sum = 0;
    for x in [1, null, 2, null, 5] {
        count = count + 1;
        if x != null {
            non_null_sum = non_null_sum + x;
        }
    }
    return { count: count, sum: non_null_sum };
}
"#;
    let (ast_r, vm_r) = eval_both_fn(src, "count_and_sum_with_nulls", &[]);
    assert_eq!(ast_r, vm_r);
    let Value::Record(rec) = ast_r.unwrap() else {
        panic!("expected record");
    };
    assert_eq!(rec.get("count"), Some(&Value::I64(5)));
    assert_eq!(rec.get("sum"), Some(&Value::I64(8)));
}

#[test]
fn parity_unit_enum_variants_without_parens() {
    let src = r#"
enum Shape {
    Point,
    Circle(i64),
}

pure fn area_like(flag: bool) -> i64 {
    let s = if flag { Shape.Point } else { Shape.Circle(7) };
    let mut out = 0;
    match s {
        Shape.Point => { out = 100; }
        Shape.Circle(r) => { out = r * r; }
    }
    return out;
}
"#;
    assert_eq!(
        eval_both_fn(src, "area_like", &[Value::Bool(true)]),
        (Ok(Value::I64(100)), Ok(Value::I64(100)))
    );
    assert_eq!(
        eval_both_fn(src, "area_like", &[Value::Bool(false)]),
        (Ok(Value::I64(49)), Ok(Value::I64(49)))
    );
}

#[test]
fn parity_transaction_and_yield_return_compile_unsupported() {
    let tx_prog = parse_program(
        r#"
requires [ capability("graph.write") ];
effect fn f() {
    transaction {
        graph.commit();
    };
}
"#,
    )
    .expect("parse transaction");
    assert!(matches!(
        compile(&tx_prog),
        Err(CompileError::Unsupported(_))
    ));

    let yield_prog = parse_program("fn gen() { yield 1; }").expect("parse yield");
    assert!(matches!(
        compile(&yield_prog),
        Err(CompileError::Unsupported(_))
    ));
}

#[test]
fn parity_vm_workspace_budget_charged_on_make_list_and_make_record() {
    let src = r#"
fn alloc_loop() budget(steps: 100000) -> i64 {
    let mut i = 0;
    while i < 50 {
        let _xs = [1, 2, 3, 4];
        let _rec = { a: 1, b: 2 };
        i = i + 1;
    }
    return i;
}
"#;
    let prog = parse_program(src).expect("parse");
    let chunk = compile(&prog).expect("compile");
    let idx = chunk.find_function("alloc_loop").expect("fn");

    let tight_budget = Budget {
        steps_left: 100_000,
        workspace_left: 512,
    };

    let mut h_ast = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::with_program(&mut h_ast, tight_budget.clone(), &prog);
    let ast_err = engine
        .call_function(&prog, "alloc_loop", vec![], &mut env)
        .expect_err("AST must exhaust workspace budget");
    assert_eq!(ast_err.code, DiagCode::E400);

    let mut h_vm = LocalHost::default();
    let mut vm = Vm::new(&chunk, &mut h_vm, tight_budget);
    vm.run().expect("preamble");
    let vm_err = vm
        .call_function(idx, &[])
        .expect_err("VM must exhaust workspace budget");
    assert!(matches!(vm_err, VmError::Diagnostic(d) if d.code == DiagCode::E400));
}
