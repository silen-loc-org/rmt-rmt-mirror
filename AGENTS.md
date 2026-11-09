# rmt working rules

rmt is a Rust port of the Kotlin/JVM compiler. It is modeled on
[pingdotgg/ts-rust](https://github.com/pingdotgg/ts-rust), a Rust port of a pinned
upstream compiler.

## Source of truth

- `UPSTREAM.json` pins the upstream revision: JetBrains/kotlin tag `v2.4.21`, commit
  `9180ce6a7a7d3627f88b424717583f28ddca052d`. Port only that revision. Do not port from
  `master` or from other tags.
- The oracle is `kotlinc` 2.4.21 from mise. Its output is the reference. Byte equality is the
  bar: `.class` files and jars must match kotlinc's byte for byte, including constant pool order,
  `kotlin.Metadata`, `LineNumberTable` and `SourceFile` attributes.
- Behavior that differs between rmt and kotlinc is a bug in rmt, unless the same difference
  appears in the pinned kotlinc build.

## Porting rules

- Each ported function carries a marker to its source: `// Kotlin: <path>:<line> <name>`
  (path relative to the upstream repo root). Keep the marker in step when the code moves.
- Keep crates small and single-purpose (`crates/kt_<area>`). A crate owns one stage: lexer,
  parser, frontend, IR, JVM backend, class-file writer, jar, CLI, Gradle bridge.
- Keep upstream's structure and names when porting. Do not redesign a stage to make it
  smaller; a design change needs a note in `docs/` that says how upstream does it.

## Acceptance

- A change is accepted only when the protected set does not lose a pass. The protected set is
  the byte-compare fixtures under `tests/`, each with kotlinc's expected output. A fixture that
  passed in the last accepted revision must still pass.
- Expected outputs come from kotlinc. Do not edit an expectation to make rmt pass.
- Run the oracle with `mise run oracle <source-dir>`. It runs kotlinc and rmt on the same
  sources and compares the output trees.
- Performance target: rmt at least 4x faster than kotlinc on the same input. Measure with
  `mise run bench-startup` and, once it exists, a benchmark on a full project. Compare numbers
  only within one hyperfine run.

## Working style

- One writer per file. Subagents own separate files and do not edit the same file at once.
- Run `mise run ci` before reporting a change as done.
- Record each measured revision and its outcome in `docs/` before starting the next one.
