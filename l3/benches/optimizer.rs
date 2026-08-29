use std::{fmt::Write as _, fs, io};

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use l3_bytecode::ProgramBytecode;
use l3_compiler::{Compiler, optimizer::Optimizer};
use l3_parser::parse_program;

// ---------------------------------------------------------------------------
// Fixtures — cover existing and proposed optimizations
// ---------------------------------------------------------------------------

fn fixture_arithmetic() -> String {
    // Hot numeric loop — stresses propagation + folding inside tight loop
    r"
fn compute(n)
  let mut sum = 0
  let mut i = 0
  while i < n do
    sum += i * 2 + 1
    i += 1
  end
  return sum
end
let mut total = 0
let mut k = 0
while k < 50 do
  total += compute(4000)
  k += 1
end
println(total)
"
    .to_string()
}

#[expect(clippy::unwrap_used, reason = "bench fixtures cannot fail")]
fn fixture_constant_heavy() -> String {
    // Many foldable constants — compiler fold + optimizer window fold
    let mut body = String::new();
    for i in 0..500 {
        writeln!(body, "let a{i} = {} + {}", i, i * 2).unwrap();
    }
    writeln!(body, "println(a0 + a1)").unwrap();
    body
}

#[expect(clippy::unwrap_used, reason = "bench fixtures cannot fail")]
fn fixture_propagation_heavy() -> String {
    // Constant propagation chain
    let mut s = String::from(
        r"
let x = 42
let y = x
let z = y
let w = z + 1
println(w)
",
    );
    for i in 0..200 {
        writeln!(s, "let v{i} = x + {i}").unwrap();
        writeln!(s, "println(v{i})").unwrap();
    }
    s
}

fn fixture_branch_heavy() -> String {
    // Constant branches — C1 / O1 hot path (currently not optimized, measures cost)
    (0..300)
        .map(|_| "if true then println(1) else println(2) end\n")
        .collect()
}

fn fixture_for_step_one() -> String {
    // Range-for with implicit step 1 — C-FOR-STEP1 candidate
    r"
let mut sum = 0
for i in 0..20000 do
  sum += i
end
println(sum)
"
    .to_string()
}

fn fixture_vector_append() -> String {
    // VectorAppend exclusive-ownership hot loop
    r"
let mut v = []
let mut i = 0
while i < 200 do
  v += [i]
  i += 1
end
println(len(v))
"
    .to_string()
}

fn fixture_string_repeat() -> String {
    // String repeat — C-STR-MUL gap
    (0..200).map(|_| "println(\"ab\" * 3)\n").collect()
}

fn fixture_closure_capture() -> String {
    r"
fn make_counter(n)
  let mut c = n
  return fn()
    c += 1
    return c
  end
end
let ctr = make_counter(0)
let mut s = 0
let mut i = 0
while i < 500 do
  s += ctr()
  i += 1
end
println(s)
"
    .to_string()
}

fn all_fixtures() -> Vec<(&'static str, String)> {
    vec![
        ("arithmetic", fixture_arithmetic()),
        ("constant_heavy", fixture_constant_heavy()),
        ("propagation_heavy", fixture_propagation_heavy()),
        ("branch_heavy", fixture_branch_heavy()),
        ("for_step_one", fixture_for_step_one()),
        ("vector_append", fixture_vector_append()),
        ("string_repeat", fixture_string_repeat()),
        ("closure_capture", fixture_closure_capture()),
    ]
}

// ---------------------------------------------------------------------------
// Helpers: compile / optimize / execute
// ---------------------------------------------------------------------------

fn compile_only(source: &str) -> ProgramBytecode {
    let ast = parse_program(source, "<bench>").expect("parse");
    let mut c = Compiler::new();
    c.compile(&ast).expect("compile").clone()
}

fn compile_and_optimize(source: &str) -> ProgramBytecode {
    let bc = compile_only(source);
    Optimizer::new().optimize(bc)
}

fn execute_bytecode(bc: &ProgramBytecode) {
    // Minimal VM run to heap
    let mut out = io::sink();
    let mut inp = io::empty();
    let mut vm = l3_vm::BytecodeVM::new(&mut out, &mut inp, false);
    vm.execute(bc).expect("execute");
}

// ---------------------------------------------------------------------------
// Benchmarks: compile time alone vs compile+optimize
// ---------------------------------------------------------------------------

fn bench_compile(c: &mut Criterion) {
    let mut g = c.benchmark_group("optimize/compile");
    for (name, src) in all_fixtures() {
        let len = src.len() as u64;
        g.throughput(Throughput::Bytes(len));
        g.bench_with_input(BenchmarkId::new("compile_only", name), &src, |b, src| {
            b.iter(|| compile_only(src));
        });
        g.bench_with_input(
            BenchmarkId::new("compile+optimize", name),
            &src,
            |b, src| {
                b.iter(|| compile_and_optimize(src));
            },
        );
    }
    g.finish();
}

#[expect(clippy::cast_precision_loss, reason = "percentage for display only")]
fn bench_bytecode_size(c: &mut Criterion) {
    // Not a timing bench — reports bytecode len as criterion throughput/extra.
    // We still bench to ensure optimizer not regressing; the actual measurement
    // is printed on setup via eprintln to the criterion log.
    let mut g = c.benchmark_group("optimize/bytecode_size");
    for (name, src) in all_fixtures() {
        let bc_un = compile_only(&src);
        let bc_op = compile_and_optimize(&src);
        let un: usize = bc_un.chunks.iter().map(|ch| ch.code.len().as_index()).sum();
        let op: usize = bc_op.chunks.iter().map(|ch| ch.code.len().as_index()).sum();
        let const_un = bc_un.constants.len();
        let const_op = bc_op.constants.len();
        let pct_saved = ((un as f64 - op as f64) / un as f64) * 100.0;
        eprintln!(
            "[bytecode_size] {name}: instr {un}->{op} ({pct_saved:.1}% saved) const \
             {const_un}->{const_op}"
        );
        g.bench_with_input(BenchmarkId::new("size", name), &src, |b, src| {
            b.iter(|| compile_and_optimize(src));
        });
    }
    g.finish();
}

fn bench_execution_baseline_vs_optimized(c: &mut Criterion) {
    let mut g = c.benchmark_group("optimize/execute");
    for (name, src) in all_fixtures() {
        let bc_un = compile_only(&src);
        let bc_op = compile_and_optimize(&src);

        g.bench_with_input(BenchmarkId::new("baseline", name), &bc_un, |b, bc| {
            b.iter_batched(
                || bc.clone(),
                |bc| execute_bytecode(&bc),
                BatchSize::SmallInput,
            );
        });
        g.bench_with_input(BenchmarkId::new("optimized", name), &bc_op, |b, bc| {
            b.iter_batched(
                || bc.clone(),
                |bc| execute_bytecode(&bc),
                BatchSize::SmallInput,
            );
        });
    }
    g.finish();
}

fn bench_pipeline_assets(c: &mut Criterion) {
    // Mirrors l3/benches/pipeline.rs assets but compares baseline vs optimized
    // to surface the actual speedup users get from `run_pipeline_optimized`.
    let mut g = c.benchmark_group("optimize/pipeline_assets");
    let asset_names = [
        ("arithmetic", "arithmetic.l3"),
        ("closures", "closures.l3"),
        ("fibonacci", "fib.l3"),
        ("strings", "strings.l3"),
        ("vectors", "vector.l3"),
    ];
    for (name, file) in asset_names {
        let path = [env!("CARGO_MANIFEST_DIR"), "benches", "assets", file].join("/");
        let source = fs::read_to_string(&path).expect("read asset");
        g.bench_function(BenchmarkId::new("baseline", name), |b| {
            b.iter(|| {
                let mut out = io::sink();
                let mut inp = io::empty();
                l3::run_pipeline(&source, file, &mut out, &mut inp).expect("pipeline");
            });
        });
        g.bench_function(BenchmarkId::new("optimized", name), |b| {
            b.iter(|| {
                let mut out = io::sink();
                let mut inp = io::empty();
                l3::run_pipeline_optimized(&source, file, &mut out, &mut inp)
                    .expect("pipeline opt");
            });
        });
    }
    g.finish();
}

// ---------------------------------------------------------------------------
// Microbenchmarks for proposed optimizations (measure current cost)
// ---------------------------------------------------------------------------

fn bench_proposed_cost(c: &mut Criterion) {
    let mut g = c.benchmark_group("optimize/proposed_cost");
    let cases: Vec<(&str, String)> = vec![
        (
            "if_true_const",
            "let mut s=0\nlet mut i=0\nwhile i<10000 do\n if true then s+=1 else s-=1 end\n \
             i+=1\nend\nprintln(s)\n"
                .to_string(),
        ),
        (
            "for_step_one_loop",
            "let mut s=0\nfor i in 0..10000 do s+=i end\nprintln(s)\n".to_string(),
        ),
        (
            "string_mul",
            (0..500).map(|_| "let x=\"ab\" * 3\n").collect::<String>() + "println(x)\n",
        ),
        (
            "len_const",
            (0..1000)
                .map(|_| "let x=len(\"hello\")\n")
                .collect::<String>()
                + "println(x)\n",
        ),
    ];
    for (name, src) in cases {
        let bc_un = compile_only(&src);
        let bc_op = compile_and_optimize(&src);
        g.bench_with_input(BenchmarkId::new("baseline", name), &bc_un, |b, bc| {
            b.iter_batched(
                || bc.clone(),
                |bc| execute_bytecode(&bc),
                BatchSize::SmallInput,
            );
        });
        g.bench_with_input(BenchmarkId::new("optimized", name), &bc_op, |b, bc| {
            b.iter_batched(
                || bc.clone(),
                |bc| execute_bytecode(&bc),
                BatchSize::SmallInput,
            );
        });
    }
    g.finish();
}

criterion_group!(
    benches,
    bench_compile,
    bench_bytecode_size,
    bench_execution_baseline_vs_optimized,
    bench_pipeline_assets,
    bench_proposed_cost,
);
criterion_main!(benches);
