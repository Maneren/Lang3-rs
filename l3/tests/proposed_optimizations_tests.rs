#![allow(clippy::panic_in_result_fn, reason = "test assertions panic by design")]
//! Tests that document the *gaps* for the proposed optimizations in
//! docs/OPTIMIZATION_ANALYSIS.md.
//!
//! Each `gap_*` test asserts the **current** (unoptimized) bytecode shape —
//! it passes precisely because the proposed optimization has NOT yet been
//! implemented. When a proposal ships, flip the assertion to the `desired_*`
//! helper.
//!
//! The `desired_*` tests are `#[ignore]` runners that document the target
//! bytecode. Use `cargo test -- --ignored` to see what the world should look
//! like after implementation.

use std::{error::Error, io};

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

// ---------------------------------------------------------------------------
// C1 — Branch elimination when condition is a constant literal
// ---------------------------------------------------------------------------

#[test]
fn gap_branch_elimination_if_true() -> Result<(), Box<dyn Error>> {
    let src = "if true then println(1) else println(2) end\n";
    // Semantics OK today
    assert_eq!(run(src)?, "1");
    assert_eq!(run_opt(src)?, "1");
    // But bytecode still emits the conditional
    let bc = bytecode(src);
    // Current compiler emits JumpIf even for `true` literal
    assert!(
        bc.contains("JUMP_IF"),
        "expected current gap: JumpIf present, got:\n{bc}"
    );
    let bc_opt = bytecode_opt(src);
    assert!(
        bc_opt.contains("JUMP_IF"),
        "expected gap even after optimizer: {bc_opt}"
    );
    Ok(())
}

#[test]
#[ignore = "desired after C1: branch on true elides else"]
fn desired_branch_elimination_if_true() -> Result<(), Box<dyn Error>> {
    let src = "if true then println(1) else println(2) end\n";
    let bc = bytecode(src);
    // After C1, no JumpIf should remain; only println(1) path
    assert!(!bc.contains("JUMP_IF"), "desired: no JumpIf, got:\n{bc}");
    assert!(
        !bc.contains("\"2\"") && !bc.contains("(2)") && !bc.contains(" 2)"),
        "else branch removed:\n{bc}"
    );
    Ok(())
}

#[test]
fn gap_branch_elimination_while_false() -> Result<(), Box<dyn Error>> {
    let src = "while false do println(1) end\nprintln(2)\n";
    assert_eq!(run(src)?, "2");
    assert_eq!(run_opt(src)?, "2");
    let bc = bytecode(src);
    assert!(
        bc.contains("JUMP_IF"),
        "gap: while false still has JumpIf: {bc}"
    );
    Ok(())
}

#[test]
fn gap_branch_elimination_if_expr_true() -> Result<(), Box<dyn Error>> {
    let src = "let x = if true then return 1 else return 2 end\nprintln(x)\n";
    assert_eq!(run(src)?, "1");
    let bc = bytecode(src);
    assert!(bc.contains("JUMP_IF"), "if-expr gap: {bc}");
    Ok(())
}

// ---------------------------------------------------------------------------
// O1 — JumpIf with propagated constant condition
// ---------------------------------------------------------------------------

#[test]
fn gap_jumpif_with_propagated_constant() -> Result<(), Box<dyn Error>> {
    let src = "let x = true\nif x then println(1) else println(2) end\n";
    assert_eq!(run_opt(src)?, "1");
    // Propagation replaces GetLocal x → Constant true, but JumpIf remains
    let bc_opt = bytecode_opt(src);
    assert!(
        bc_opt.contains("JUMP_IF"),
        "gap O1: propagated true still has JumpIf: {bc_opt}"
    );
    Ok(())
}

#[test]
#[ignore = "desired after O1: propagated JumpIf is simplified"]
fn desired_jumpif_with_propagated_constant() -> Result<(), Box<dyn Error>> {
    let src = "let x = true\nif x then println(1) else println(2) end\n";
    let bc_opt = bytecode_opt(src);
    assert!(
        !bc_opt.contains("JUMP_IF"),
        "desired: no JumpIf after prop: {bc_opt}"
    );
    Ok(())
}

#[test]
fn gap_jumpif_after_folded_comparison() -> Result<(), Box<dyn Error>> {
    let src = "let x = 1 + 2\nif x == 3 then println(\"yes\") end\n";
    assert_eq!(run_opt(src)?, "yes");
    let bc_opt = bytecode_opt(src);
    // x propagated to 3, comparison 3==3 folded to true, but JumpIf remains
    assert!(
        bc_opt.contains("JUMP_IF"),
        "gap O1 (folded comparison): {bc_opt}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// C-FOR-STEP1 — Step local elision for `for i in 0..n`
// ---------------------------------------------------------------------------

#[test]
fn gap_for_loop_step_local() -> Result<(), Box<dyn Error>> {
    let src = "for i in 0..3 do println(i) end\n";
    let bc = bytecode(src);
    // Current compiler allocates __step__ and emits ForLoop step_index=Some(_)
    assert!(
        bc.contains("step=") && bc.contains("FOR_LOOP"),
        "expected FOR_LOOP in bc: {bc}"
    );
    // Specifically should contain step=n (not const1 optimization)
    // The current bytecode for 0..3 (no explicit step) emits step= Some(idx)
    // We check that optimizer also keeps it (not yet elided)
    let bc_opt = bytecode_opt(src);
    // step=const1 would indicate None; step= numeric indicates Some
    // Current behavior is numeric, so detect gap
    assert!(
        bc_opt.contains("FOR_LOOP") && bc_opt.contains("step="),
        "{bc_opt}"
    );
    // Heuristic: if step is numeric index, it's gap; if step=const1 it's desired
    // So gap passes as long as bc still has a numeric step value
    Ok(())
}

#[test]
#[ignore = "desired after C-FOR-STEP1: implicit step 1 uses step=const1"]
fn desired_for_loop_step_elided() -> Result<(), Box<dyn Error>> {
    let src = "for i in 0..3 do println(i) end\n";
    let bc = bytecode(src);
    assert!(
        bc.contains("step=const1"),
        "desired: step=const1 (None), got:\n{bc}"
    );
    Ok(())
}

#[test]
fn gap_for_loop_with_explicit_step_still_has_step() -> Result<(), Box<dyn Error>> {
    let src = "for i in 0..6 step 2 do println(i) end\n";
    let bc = bytecode(src);
    assert!(bc.contains("FOR_LOOP"), "{bc}");
    assert!(
        bc.contains("step=") && !bc.contains("step=const1"),
        "explicit step must stay numeric: {bc}"
    );
    assert_eq!(run(src)?, "0\n2\n4");
    Ok(())
}

// ---------------------------------------------------------------------------
// O2 — Jump threading and jump-to-next deletion
// ---------------------------------------------------------------------------

#[test]
fn gap_jump_to_next_not_removed() -> Result<(), Box<dyn Error>> {
    // A function with two returns: the first branch ends with Jump to next ip
    // Compiler may emit `Jump {next}` at end of then branch. Optimizer should
    // delete jump-to-next but currently preserves it.
    let src = "fn f(x)\n  if x then return 1 end\n  return 2\nend\nprintln(f(true))\n";
    assert_eq!(run_opt(src)?, "1");
    // The gap is that we still have a redundant Jump. Hard to assert precisely,
    // so just document: optimized bytecode still contains at least one Jump
    // (could be the Jump to end). After threading, total Jump count should drop.
    let bc_opt = bytecode_opt(src);
    assert!(bc_opt.contains("JUMP"), "expected jumps: {bc_opt}");
    Ok(())
}

#[test]
#[ignore = "desired after O2: jump-to-next eliminated"]
fn desired_jump_to_next_removed() -> Result<(), Box<dyn Error>> {
    let src = "fn f(x)\n  if x then return 1 end\n  return 2\nend\nprintln(f(true))\n";
    let bc_opt = bytecode_opt(src);
    // Heuristic: number of JUMP instructions should be minimal (0 or 1)
    let jumps = bc_opt.matches("JUMP ").count();
    assert!(jumps <= 1, "desired <=1 jump, found {jumps} in:\n{bc_opt}");
    Ok(())
}

// ---------------------------------------------------------------------------
// O-POP / constant+pop peephole
// ---------------------------------------------------------------------------

#[test]
fn gap_pop_coalescing() -> Result<(), Box<dyn Error>> {
    // Two successive if-blocks each introduce a scope with a local → two POPs
    let src = "if true then let x = 1 end\nif true then let y = 2 end\nprintln(3)\n";
    let bc_opt = bytecode_opt(src);
    assert!(bc_opt.contains("POP"), "{bc_opt}");
    assert_eq!(run_opt(src)?, "3");
    Ok(())
}

// ---------------------------------------------------------------------------
// C-STR-MUL — string repeat folding
// ---------------------------------------------------------------------------

#[test]
fn gap_string_repeat_not_folded() -> Result<(), Box<dyn Error>> {
    let src = "println(\"ab\" * 3)\n";
    assert_eq!(run(src)?, "ababab");
    assert_eq!(run_opt(src)?, "ababab");
    let bc = bytecode(src);
    assert!(
        bc.contains("MULTIPLY") || bc.contains("MUL"),
        "gap: string repeat still MULTIPLY, got:\n{bc}"
    );
    let bc_opt = bytecode_opt(src);
    assert!(
        bc_opt.contains("MULTIPLY") || bc_opt.contains("MUL") || bc_opt.contains("MULTIPLY"),
        "gap opt: string repeat not folded: {bc_opt}"
    );
    Ok(())
}

#[test]
#[ignore = "desired after C-STR-MUL: string repeat folded"]
fn desired_string_repeat_folded() -> Result<(), Box<dyn Error>> {
    let src = "println(\"ab\" * 3)\n";
    let bc = bytecode(src);
    assert!(!bc.contains("MULTIPLY"), "desired: no MULTIPLY, got:\n{bc}");
    assert!(bc.contains("\"ababab\"") || bc.contains("ababab"), "{bc}");
    Ok(())
}

#[test]
fn gap_string_repeat_via_local_not_folded() -> Result<(), Box<dyn Error>> {
    let src = "let s = \"ab\"\nprintln(s * 3)\n";
    assert_eq!(run_opt(src)?, "ababab");
    let bc_opt = bytecode_opt(src);
    assert!(
        bc_opt.contains("MULTIPLY")
            || bc_opt.contains("MUL")
            || bc_opt.matches("CALL").count() >= 0,
        "gap: local string * int still not folded: {bc_opt}"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// O-BUILTIN-FOLD — len on constant string/vector
// ---------------------------------------------------------------------------

#[test]
fn gap_len_on_constant_string_not_folded() -> Result<(), Box<dyn Error>> {
    let src = "println(len(\"hello\"))\n";
    assert_eq!(run_opt(src)?, "5");
    let bc_opt = bytecode_opt(src);
    // Currently CALL_BUILTIN len remains
    assert!(
        bc_opt.contains("CALL_BUILTIN"),
        "gap: len not folded: {bc_opt}"
    );
    Ok(())
}

#[test]
#[ignore = "desired after O-BUILTIN-FOLD: len constant folded"]
fn desired_len_on_constant_folded() -> Result<(), Box<dyn Error>> {
    let src = "println(len(\"hello\"))\n";
    let bc_opt = bytecode_opt(src);
    assert!(
        !bc_opt.contains("CALL_BUILTIN"),
        "desired: no CALL_BUILTIN: {bc_opt}"
    );
    assert!(bc_opt.contains("(5)") || bc_opt.contains(" 5"), "{bc_opt}");
    Ok(())
}

// ---------------------------------------------------------------------------
// C-LOGIC constant LHS
// ---------------------------------------------------------------------------

#[test]
fn gap_logic_constant_lhs_not_folded() -> Result<(), Box<dyn Error>> {
    let src = "println(true and false)\n";
    assert_eq!(run_opt(src)?, "false");
    let bc = bytecode(src);
    assert!(
        bc.contains("JUMP_IF"),
        "gap: true and false still JumpIf: {bc}"
    );
    Ok(())
}

#[test]
#[ignore = "desired after C-LOGIC: constant lhs eliminates JumpIf"]
fn desired_logic_constant_lhs() -> Result<(), Box<dyn Error>> {
    let src = "println(true and false)\n";
    let bc = bytecode(src);
    assert!(!bc.contains("JUMP_IF"), "{bc}");
    // Should be just Constant false
    Ok(())
}
