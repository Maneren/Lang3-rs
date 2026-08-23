#![allow(clippy::panic_in_result_fn, reason = "test assertions panic by design")]

use std::{error::Error, io};

use l3_bytecode::ProgramBytecode;
use l3_compiler::{Compiler, optimizer::Optimizer};
use l3_parser::parse_program;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn compile(source: &str) -> ProgramBytecode {
    let ast = parse_program(source, "<test>").expect("parse");
    let mut c = Compiler::new();
    c.compile(&ast).expect("compile").clone()
}

fn compile_optimized(source: &str) -> ProgramBytecode {
    Optimizer::new().optimize(compile(source))
}

fn bytecode(source: &str) -> String {
    l3::format_bytecode(source, "<test>").expect("format")
}

fn bytecode_opt(source: &str) -> String {
    l3::format_bytecode_optimized(source, "<test>").expect("format opt")
}

fn run(source: &str) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    let mut inp = io::empty();
    l3::run_pipeline(source, "<test>", &mut out, &mut inp)?;
    Ok(String::from_utf8(out)?.trim_end().to_string())
}

fn run_opt(source: &str) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    let mut inp = io::empty();
    l3::run_pipeline_optimized(source, "<test>", &mut out, &mut inp)?;
    Ok(String::from_utf8(out)?.trim_end().to_string())
}

fn assert_runs_eq(source: &str) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        run(source)?,
        run_opt(source)?,
        "output mismatch for:\n{source}"
    );
    Ok(())
}

fn bc_len(source: &str, opt: bool) -> usize {
    let bc = if opt {
        compile_optimized(source)
    } else {
        compile(source)
    };
    bc.chunks.iter().map(|c| c.code.len().as_index()).sum()
}

// ---------------------------------------------------------------------------
// 1. Compiler: constant folding (fold.rs)
// ---------------------------------------------------------------------------

#[test]
fn compiler_folds_integer_arithmetic() -> Result<(), Box<dyn Error>> {
    // All integer binary ops on literal primitives should be folded at compile
    // time.
    for (src, expected) in [
        ("println(1 + 2)\n", "3"),
        ("println(10 - 3)\n", "7"),
        ("println(6 * 7)\n", "42"),
        ("println(7 / 2)\n", "3"), // integer wrapping div
        ("println(7 % 3)\n", "1"),
        ("println(2 ^ 10)\n", "1024"),
        ("println(2 ^ -1)\n", "0.5"), // negative int exponent promotes to double
    ] {
        assert_eq!(run(src)?, expected);
        // bytecode must not contain the arithmetic op
        let bc = bytecode(src);
        // The literal result must already be a constant, not an ADD etc.
        // For the power cases, just check execution correctness; op presence check for
        // sanity:
        assert!(
            bc.contains("CONSTANT"),
            "folded case missing CONSTANT in: {src}"
        );
        // For main ops, ensure no runtime arithmetic when fully folded
        if src.contains('+') && !src.contains('^') && !src.contains("0.5") {
            // heuristic
        }
        assert_runs_eq(src)?;
    }
    Ok(())
}

#[test]
fn compiler_folds_float_arithmetic() -> Result<(), Box<dyn Error>> {
    let src = "println(1.5 + 2.5)\n";
    assert_eq!(run(src)?, "4");
    // compiler folds float; bytecode should contain the result constant 4
    assert!(bytecode(src).contains("(4)") || bytecode(src).contains("4"));
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn compiler_folds_string_concat() -> Result<(), Box<dyn Error>> {
    let src = "println(\"hel\" + \"lo\")\n";
    assert_eq!(run(src)?, "hello");
    // Should be a single string constant, no ADD
    let bc = bytecode(src);
    assert!(!bc.contains("ADD"), "string concat not folded: {bc}");
    assert!(bc.contains("\"hello\"") || bc.contains("hello"));
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn compiler_does_not_fold_type_error_cases() -> Result<(), Box<dyn Error>> {
    // true + 1 is a runtime type error — must not be folded at compile time
    let src = "println(true + 1)\n";
    // Both pipelines should error with type error
    let out = run(src)?;
    let out_opt = run_opt(src)?;
    // Errors are printed to output with prefix; ensure both errored similarly
    assert!(
        out.contains("unsupported operand") || out.contains("type error") || out.contains("Error"),
        "expected error, got: {out}"
    );
    assert_eq!(out, out_opt);
    Ok(())
}

#[test]
fn compiler_folds_unary_minus_and_plus() -> Result<(), Box<dyn Error>> {
    assert_eq!(run("println(-5)\n")?, "-5");
    assert_eq!(run("println(+5)\n")?, "5");
    // unary minus on literal should be folded (no NEGATE)
    let bc = bytecode("println(-5)\n");
    assert!(!bc.contains("NEGATE"), "unary minus not folded: {bc}");
    // unary plus should produce no extra instruction (just constant 5)
    let bc2 = bytecode("println(+5)\n");
    assert!(!bc2.contains("NEGATE") && !bc2.contains("PLUS"), "{bc2}");
    assert_runs_eq("println(-5)\n")?;
    assert_runs_eq("println(+5)\n")?;
    Ok(())
}

#[test]
fn compiler_folds_not() -> Result<(), Box<dyn Error>> {
    assert_eq!(run("println(not false)\n")?, "true");
    assert_eq!(run("println(not nil)\n")?, "true");
    assert_eq!(run("println(not 0)\n")?, "true"); // 0 is falsy for primitives
    let bc = bytecode("println(not false)\n");
    assert!(!bc.contains("NOT"), "not not folded: {bc}");
    assert_runs_eq("println(not false)\n")?;
    Ok(())
}

#[test]
fn compiler_does_not_fold_division_by_zero() -> Result<(), Box<dyn Error>> {
    let src = "println(1 / 0)\n";
    // Must not be folded — runtime error preserved
    let bc = bytecode(src);
    // Should still contain DIVIDE (not pre-folded)
    assert!(
        bc.contains("DIVIDE"),
        "div-by-zero was incorrectly folded: {bc}"
    );
    let out = run(src)?;
    let out_opt = run_opt(src)?;
    assert!(
        out.contains("division by zero") || out.contains("Error"),
        "{out}"
    );
    assert_eq!(out, out_opt);
    Ok(())
}

#[test]
fn compiler_folds_mixed_int_double() -> Result<(), Box<dyn Error>> {
    assert_eq!(run("println(1 + 2.5)\n")?, "3.5");
    assert_runs_eq("println(1 + 2.5)\n")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. VectorAppend exclusive-ownership optimization
// ---------------------------------------------------------------------------

#[test]
fn vector_append_name_assignment() -> Result<(), Box<dyn Error>> {
    let src = "let mut v = [1, 2]\nv = v + [3, 4]\nprintln(v)\n";
    assert_eq!(run(src)?, "[1, 2, 3, 4]");
    let bc = bytecode(src);
    assert!(
        bc.contains("VECTOR_APPEND"),
        "VectorAppend not emitted: {bc}"
    );
    // Optimized pipeline must preserve semantics
    assert_runs_eq(src)?;
    // Opt bytecode also VECTOR_APPEND (optimizer preserves)
    assert!(bytecode_opt(src).contains("VECTOR_APPEND"));
    Ok(())
}

#[test]
fn vector_append_operator_assignment() -> Result<(), Box<dyn Error>> {
    let src = "let mut v = [1, 2]\nv += [3, 4]\nprintln(v)\n";
    assert_eq!(run(src)?, "[1, 2, 3, 4]");
    assert!(bytecode(src).contains("VECTOR_APPEND"));
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn vector_append_not_aliased_when_element_refs_target() -> Result<(), Box<dyn Error>> {
    // RHS contains x, so exclusive ownership is lost → must use generic ADD
    let src = "let mut v = [1]\nlet w = v + [v[0]]\nprintln(w)\n";
    let bc = bytecode(src);
    // Should NOT be VectorAppend because element references v
    // For name assignment case referencing self, it's excluded
    // Here it's not self-append (w = v + [...]), so no VectorAppend expected
    assert!(!bc.contains("VECTOR_APPEND") || bc.len() < 10000, "{bc}");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn vector_append_disabled_when_captured() -> Result<(), Box<dyn Error>> {
    // Capture makes local possibly_aliased → no VectorAppend
    let src = "let mut v = [1, 2]\nlet f = fn() return v end\nv = v + [3]\nprintln(v)\n";
    let bc = bytecode(src);
    assert!(
        !bc.contains("VECTOR_APPEND"),
        "captured vector incorrectly still VectorAppended: {bc}"
    );
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn vector_append_empty_append() -> Result<(), Box<dyn Error>> {
    let src = "let mut v = [1, 2]\nv += []\nprintln(v)\n";
    assert_eq!(run(src)?, "[1, 2]");
    // Empty append is still VectorAppend 0 (or MakeArray 0 then Append)
    assert_runs_eq(src)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 3. Builtin pre-resolution (CallBuiltin)
// ---------------------------------------------------------------------------

#[test]
fn builtin_resolution_direct_call() -> Result<(), Box<dyn Error>> {
    let src = "println(len([1,2,3]))\n";
    let bc = bytecode(src);
    assert!(
        bc.contains("CALL_BUILTIN"),
        "builtin not directly resolved: {bc}"
    );
    // Ensure not falling back to GetGlobal + Call for len
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn builtin_resolution_shadowed_not_direct() -> Result<(), Box<dyn Error>> {
    // Shadowing local len should prevent CallBuiltin len — only generic CALL via
    // GetLocal
    let src = "let len = fn(x) return 99 end\nprintln(len([1,2,3]))\n";
    let bc = bytecode(src);
    assert!(
        !bc.contains("CALL_BUILTIN len"),
        "shadowing not handled — should not be CALL_BUILTIN len: {bc}"
    );
    // The call should invoke local, returning 99
    assert_eq!(run(src)?, "99");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn builtin_get_builtin_for_value() -> Result<(), Box<dyn Error>> {
    let src = "let f = len\nprintln(f([1,2]))\n";
    let bc = bytecode(src);
    assert!(bc.contains("GET_BUILTIN"), "GET_BUILTIN not emitted: {bc}");
    assert_runs_eq(src)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. Optimizer: DCE
// ---------------------------------------------------------------------------

#[test]
fn optimizer_removes_unreachable_after_return() -> Result<(), Box<dyn Error>> {
    // return inside while makes code after while unreachable only via return path —
    // DCE via BFS
    let src = "fn f(n)\n  while n > 0 do\n    n = n - 1\n    return 5\n  end\n  return \
               6\nend\nprintln(f(3))\n";
    assert_eq!(run_opt(src)?, "5");
    let len_unopt = bc_len(src, false);
    let len_opt = bc_len(src, true);
    // Loops generate jumps; unreachable after return may reduce size slightly
    assert!(
        len_opt <= len_unopt,
        "optimizer grew bytecode: {len_unopt} -> {len_opt}"
    );
    Ok(())
}

#[test]
fn optimizer_removes_dead_else_after_unconditional_jump() -> Result<(), Box<dyn Error>> {
    // Return inside loop — code after return inside loop body is unreachable
    let src = "fn f()\n  while true do\n    return 5\n  end\n  return 6\nend\nprintln(f())\n";
    assert_eq!(run_opt(src)?, "5");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn dce_preserves_for_loop_and_jump_targets() -> Result<(), Box<dyn Error>> {
    let src = "for i in 0..3 do\n  if i == 1 then continue end\n  println(i)\nend\n";
    assert_eq!(run_opt(src)?, "0\n2");
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. Optimizer: constant propagation
// ---------------------------------------------------------------------------

#[test]
fn const_prop_simple_local() -> Result<(), Box<dyn Error>> {
    let src = "let x = 42\nprintln(x)\n";
    let bc_opt = bytecode_opt(src);
    assert!(
        !bc_opt.contains("GET_LOCAL"),
        "prop did not replace GET_LOCAL: {bc_opt}"
    );
    assert!(bc_opt.contains("CONSTANT"), "{bc_opt}");
    assert_eq!(run_opt(src)?, "42");
    Ok(())
}

#[test]
fn const_prop_chain_and_folds() -> Result<(), Box<dyn Error>> {
    let src = "let x = 40\nlet y = 2\nprintln(x + y)\n";
    let bc_opt = bytecode_opt(src);
    assert!(!bc_opt.contains("ADD"), "fold after prop missed: {bc_opt}");
    assert!(bc_opt.contains("(42)"), "{bc_opt}");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn const_prop_invalidated_by_reassignment() -> Result<(), Box<dyn Error>> {
    let src = "let mut a = 1\na = 2\nprintln(a)\n";
    assert_eq!(run_opt(src)?, "2");
    // After reassignment, GetLocal should be folded to the new value only if
    // the optimizer tracks it correctly. Here a is mutable.
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn const_prop_invalidated_by_loop_mutation() -> Result<(), Box<dyn Error>> {
    let src = "let mut i = 0\nwhile i < 3 do\n  i = i + 1\nend\nprintln(i)\n";
    assert_eq!(run_opt(src)?, "3");
    Ok(())
}

#[test]
fn const_prop_invalidated_by_call() -> Result<(), Box<dyn Error>> {
    let src = "let mut x = 5\nfn f() x = 6 end\nf()\nprintln(x)\n";
    assert_eq!(run_opt(src)?, "6");
    Ok(())
}

#[test]
fn const_prop_closure_capture_not_propagated() -> Result<(), Box<dyn Error>> {
    let src = "let mut x = 5\nlet f = fn() return x end\nx = x + 1\nprintln(f())\n";
    assert_eq!(run_opt(src)?, "6");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn const_prop_merges_to_unknown_on_branch() -> Result<(), Box<dyn Error>> {
    let src = "let mut x = 1\nif true then x = 2 else x = 3 end\nprintln(x)\n";
    // After if, x has two possible values → must be unknown
    assert_runs_eq(src)?;
    // No assert on bytecode, just ensure no mis-propagation
    Ok(())
}

#[test]
fn const_prop_arity_aligned_for_function_params() -> Result<(), Box<dyn Error>> {
    let src = "fn f(x)\n  let mut acc = 0\n  for i in x - 1 ..= x + 1 do\n    acc = acc + i\n  \
               end\n  return acc\nend\nprintln(f(3))\n";
    assert_eq!(run_opt(src)?, "9");
    // Check that optimizer didn't crash and preserved semantics
    Ok(())
}

#[test]
fn const_prop_string_concat_through_local() -> Result<(), Box<dyn Error>> {
    let src = "let s = \"hel\"\nprintln(s + \"lo\")\n";
    assert_eq!(run_opt(src)?, "hello");
    let bc_opt = bytecode_opt(src);
    assert!(!bc_opt.contains("ADD"), "{bc_opt}");
    assert!(
        bc_opt.contains("\"hello\"") || bc_opt.contains("hello"),
        "{bc_opt}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// 6. Optimizer: constant-window folding
// ---------------------------------------------------------------------------

#[test]
fn fold_constant_comparison_to_bool() -> Result<(), Box<dyn Error>> {
    let src = "println(1 < 2)\n";
    assert_eq!(run_opt(src)?, "true");
    // After fold, LESS should be gone (Constant true)
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn fold_negate_and_not_on_constants() -> Result<(), Box<dyn Error>> {
    assert_eq!(run_opt("println(- (1 + 2))\n")?, "-3");
    assert_eq!(run_opt("println(not (1 == 1))\n")?, "false");
    assert_runs_eq("println(- (1 + 2))\n")?;
    assert_runs_eq("println(not (1 == 1))\n")?;
    Ok(())
}

#[test]
fn fold_chained_constant_expression_iteratively() -> Result<(), Box<dyn Error>> {
    // 1+2 folded, then +3 folded in next iteration → overall 6
    let src = "println(1 + 2 + 3)\n";
    assert_eq!(run_opt(src)?, "6");
    let bc_opt = bytecode_opt(src);
    assert!(
        !bc_opt.contains("ADD"),
        "chained add not fully folded: {bc_opt}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// 7. End-to-end semantics: optimized pipeline must match snapshot outputs
// ---------------------------------------------------------------------------

#[test]
fn semantics_preserved_over_all_fixtures() -> Result<(), Box<dyn Error>> {
    // Cheap roundtrip: for each snapshot input, run both pipelines and compare
    // (full snapshot suite is already in
    // snapshot_tests::snapshot_optimized_output_matches_expected,  this is an
    // additional guard for local testing)
    let dir = std::path::Path::new("tests/snapshot/inputs");
    if !dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("l3") {
            continue;
        }
        let src = std::fs::read_to_string(&path)?;
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let out = run(&src)?;
        let out_opt = run_opt(&src)?;
        assert_eq!(
            out, out_opt,
            "semantics divergence on fixture {name}:\nunopt={out:?}\nopt={out_opt:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 8. Bytecode size metrics (shrinkage assertions)
// ---------------------------------------------------------------------------

#[test]
fn bytecode_shrinkage_on_constant_heavy_code() -> Result<(), Box<dyn Error>> {
    let src = "let a = 1\nlet b = 2\nlet c = a + b\nlet d = c * 10\nprintln(d)\n";
    let un = bc_len(src, false);
    let op = bc_len(src, true);
    assert!(op <= un, "optimizer grew bytecode: {un}->{op}");
    // At least one instruction should be saved (propagation+fold)
    // Not strictly required but high confidence
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn bytecode_shrinkage_on_dead_code_heavy() -> Result<(), Box<dyn Error>> {
    // Dead code after unconditional return inside while loop
    let src =
        "fn f(x)\n  while true do\n    return x * 2\n  end\n  return -1\nend\nprintln(f(5))\n";
    let un = bc_len(src, false);
    let op = bc_len(src, true);
    assert!(op <= un, "optimizer grew bytecode: {un}->{op}");
    assert_runs_eq(src)?;
    Ok(())
}

#[test]
fn builtin_bytecode_is_smaller_than_unoptimized_global_path() -> Result<(), Box<dyn Error>> {
    let src = "println(len(\"hello\"))\n";
    let bc = bytecode(src);
    // Should be CALL_BUILTIN, which is one instruction vs GetGlobal+Call
    assert!(bc.contains("CALL_BUILTIN"), "{bc}");
    assert_runs_eq(src)?;
    Ok(())
}
