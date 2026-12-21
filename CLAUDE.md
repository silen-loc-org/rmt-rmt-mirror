# rmt instructions for Claude

rmt is a Rust port of the Kotlin/JVM compiler, modeled on
[pingdotgg/ts-rust](https://github.com/pingdotgg/ts-rust). The goal and the ordered steps are in
`docs/ROADMAP.md`. Read it first, then this file.

## Always use the caveman skill

- Every agent session on rmt uses the `caveman` skill. Load it at the start of the session, before
  any other work, and keep to it for the whole session.

## Work until the roadmap is done

- An agent that works on rmt keeps going until every row of the roadmap table is done, including
  step 16. Open work is grouped by root cause into group rows (`15v1` ...; members in
  `docs/rows/15v.md`). Finishing one round is not a stopping point: after its commit lands, the lead starts
  the next round of sub-agents on the next open rows.
- Stop only for a blocker: a decision that only the user can make (ask it with the question tool),
  or a missing resource that cannot be worked around (a tool that is not installed, a source that
  is not available at the pinned commit, no network). Explain the blocker and what was tried.
- Fix the general rule of a group, not one shape at a time. A fix that leaves shapes out adds them
  to the group's member list in `docs/rows/15v.md`, not as new rows, so "done" still means the whole
  table is done.
- Bug hunts (rounds that write new dense sweep programs to find rows) are paused until the open
  groups 15v1 to 15v11 are done. Real-code corpora (row 15v13, step 16) find the next bugs instead.
- Progress reports are measured (fixture counts, probe results), and they are given in the
  course of the work. They do not end the turn.

## Source of truth

- `UPSTREAM.json` pins the upstream revision: JetBrains/kotlin tag `v2.4.21`, commit
  `9180ce6a7a7d3627f88b424717583f28ddca052d`, and the kotlinc 2.4.21 oracle. Port only that revision.
- The oracle is `kotlinc` 2.4.21 from mise. Its output defines what a program must do, not its
  bytes (see "The bar").
- Upstream sources for a rule are fetched at the pinned commit. Cite the path and line in code
  comments (`// Kotlin: <path>:<function>`). Guessing a rule is not allowed; if the source is not
  available, derive the rule from kotlinc output and say so in the comment.

## The bar

Decided by the user on 2026-12-21: rmt's output must run like kotlinc's, not match it byte for byte.

- A change is correct when rmt compiles the program (no refusal), every class loads and passes the
  JVM verifier, and every `main` prints the same as kotlinc's build (`scripts/runcheck/RunCheck.java`,
  used by `corpus-fast`, `project-fast` and `sweep`). Byte equality is reported (`ok` vs `run` in
  `corpus-fast`, `ok-identical` vs `ok-run` in the sweep), never required.
- Do not refuse a shape only because kotlinc's exact slots, line entries, boxes or folds for it are
  unknown: lower it with the generic path and let the run check judge it. Existing refusals of that
  kind are group 15v1; remove them.
- What a run cannot show still counts where code compiled against rmt's output depends on it:
  `kotlin.Metadata`, `.kotlin_module`, `Signature`, `InnerClasses`, annotations (group 15v12).
- Keeping a fixture byte-identical is still welcome when it is free; never trade a refusal for it.

## Procedure for each change

1. Write the fixture: `tests/fixtures/<name>/main.kt` (or `tests/pending/<name>/` while it is not
   yet passing, so it does not break the protected set).
2. Generate the baseline with the pinned kotlinc, from the project directory (mise must resolve
   the tool):
   `kotlinc tests/fixtures/<name>/main.kt -d tests/fixtures/<name>/expected`
   Never edit `expected/` by hand.
3. Build: `mise run build` (incremental release build: 1 to 2 s after a one-line change in
   `kt_backend`, 3.5 s in a `kt_front` `Checker` method; see "Keep the build fast"). Run
   rmt through mise so it finds the JDK and the stdlib:
   `mise exec -- target/release/rmt tests/fixtures/<name>/main.kt -d /tmp/x`. A bare run from a
   shell where mise is not activated fails every file with `unresolved call` (no `JAVA_HOME`);
   the scripts load the mise environment themselves.
4. Check with `scripts/corpus-fast.sh tests/fixtures/<name>`: `ok` (identical) or `run` (runs the
   same) passes; `BAD` (VerifyError, different output) or `FAIL` (refused) does not. For a BAD,
   `scripts/class-diff.sh <kotlinc-dir> <rmt-dir> <Class.class>` diffs the `javap -c -p -v` output
   of both sides. Give the fixture a `main` that prints its results, so the run check compares
   behaviour, not only verification.
5. Hill-climb: change one thing, keep it only if the corpus moves forward (fewer FAIL and BAD).
   Use `scripts/corpus-fast.sh tests/fixtures/<a> tests/fixtures/<b>` to recheck a few fixtures.
6. `mise run fmt`, then `mise run gate`: fmt check, clippy with `-D warnings`, nextest (release
   profile, shares the build; the fixture test is left out because `corpus-fast` makes the same
   comparison), `corpus-fast`, `project-fast` and `sweep`, in parallel, about 25 s after an edit. All
   must pass. `project-fast` writes `target/project/http4k-core/identical.txt`, keeps the
   previous run's list as `identical.prev.txt`, and prints the classes gained and `LOST since last
   run`, so no manual `comm` is needed.
7. Mark the member rows done in `docs/rows/15v.md` (and the group row in `docs/ROADMAP.md` when no
   member is left) and commit on the working branch. A sub-agent stops
   here; the lead combines the round's branches into one commit and lands it with
   `scripts/land.sh` (see "Split the work across agents, end in one commit").
8. Push only when asked.

## Always use the fast checks

- Check the corpus with the fast path only: `scripts/corpus-fast.sh` (`mise run corpus-fast`). It
  compares rmt's output with the committed kotlinc baselines in `expected/`, runs each fixture
  whose bytes differ next to its baseline (`RunCheck.java`, one JVM, about 0.5 s for 100 fixtures)
  and takes about 12 s for the whole corpus (2391 fixtures), 0.3 s for a few named fixtures. It
  fails on any `BAD` or `FAIL`; `target/corpus-fast/.results` holds every verdict. It compiles the fixtures in
  batch processes (`rmt -Xrmt-batch`, `rmt_batch` in `scripts/env.sh`: one process compiles many
  modules on one classpath) and compiles a fixture that fails or differs there again on its own,
  whose result is the one reported.
- Measure the project with the fast path only: `FAST=1 scripts/project-status.sh
  tests/projects/http4k-core` (`mise run project-fast`, about 3 s). It fails when the module does
  not compile or a class fails to verify where kotlinc's does (`run check:` line). kotlinc's output is cached
  in the git common directory (`.git/rmt-cache/kotlinc/<hash of the inputs>`), shared by every
  worktree, so only rmt runs, also in a new worktree.
- `scripts/sweep.sh` (`mise run sweep`, part of the gate, about 10 s) compiles each program in
  `tests/sweep/` with rmt, RUNS it on the JVM and compares the output with kotlinc's build (cached
  in the git common directory; a program whose classes are byte-identical to kotlinc's is not run
  again, and the JVM's output for differing classes is cached by their bytes). `ok-run` passes. A
  BAD program must be listed in `tests/sweep/known-bad.txt` with its row; remove the line when the
  row fixes it. Add a sweep
  program for each new shape you lower, named after your row so parallel branches do not clash
  (`tests/sweep/s15u1a.kt`, `s15u1b.kt`), and run your probes with `java` too.
- `mise run gate` runs every check a commit needs in one command; prefer it to running `ci`,
  `corpus-fast` and `project-fast` one by one.
- Do not run the slow gates (`mise run corpus`, the full `mise run project`) unless the user asks.
  Run kotlinc only to create the baseline of a new fixture, once.

## Keep the build fast

- The release profile is incremental with `lto = "off"`: crate-local ThinLTO took 7 of the 12 s
  of a one-line rebuild. An incremental build makes one codegen unit per module and re-optimizes
  the whole unit of each changed function, so `code.rs`, `class.rs`, `library.rs`, `facade.rs` and
  `reference.rs` of `kt_backend` are split into chunk modules of about 2000 lines
  (`code/expression_inner.rs`, `class/enum_class.rs`, ...). Add a function to the chunk that holds
  its neighbours; when a chunk passes about 3000 lines, split it with `scripts/split-module.py`
  (mechanical: private items become `pub(super)`, the same reach).
- Prefer free functions in `kt_backend`: rustc compiles every inherent method of a type in the
  codegen unit of the type's module, wherever the `impl` block is written. That is why an edit in a
  `kt_front` `impl Checker` method costs 3.5 s whichever file holds it.
- An edit to a small helper that many functions inline (`Checker::error_expr`) rebuilds every unit
  that inlined it; that cost is inherent.

## Split the work across agents, end in one commit

Work on rmt starts split up: the agent that starts a session is the lead, and it does not take
rows one by one itself. Each round:

1. Pick three or four open group rows in different areas (`scripts/claim.sh --open`; a delegate
   group and a value-class group rather than two groups in the same lowering: most groups touch
   `code/` and `class/`, and two changes to the same function conflict). A large group can be
   split by member rows across agents. Claim each: `scripts/claim.sh <row>`.
2. Start one sub-agent per row, all at once, each in its own git worktree (the Agent tool with
   `isolation: "worktree"`, or the host's delegate tool with a worktree). A sub-agent runs on
   Haiku 5.5 at high reasoning effort (`model: "haiku"` and `effort: "high"` on the Agent tool,
   `claude-haiku-5-5` with high effort in `target.options` on a delegate tool), never at the
   default or medium effort. A sub-agent on a whole group that needs a general rule (15v1 to 15v8,
   15v13) may run on Sonnet 5.5 at high effort (`model: "sonnet"`), never on Opus; only the lead
   runs on another model. Its brief: the group or member rows, `docs/rows/15v.md`, this file. A sub-agent loads the caveman skill, follows steps 1 to 6 of the procedure
   in its worktree, updates its roadmap row, commits on its branch, and reports the branch, the
   measured outcome (fixtures, gate) and the row's new status. It does not land and does not
   touch `main`. A row it cannot finish ends as findings (`Still open`), as rows do today.
3. When all sub-agents are back, the lead combines their branches into one commit on its own
   branch: `git merge --no-edit <branch>` for each (a `docs/ROADMAP.md` conflict is two
   neighbouring rows: keep both), `mise run gate` on the result, then `git reset --soft main`
   and one `git commit` whose message lists each row with its measured outcome. A branch that
   breaks the gate together with the others is left out (`git reset --hard` and merge the rest
   again), and its row stays open with what was found.
4. Land the commit with `scripts/land.sh` (rebase onto `main`, gate, fast-forward `main`, under a
   lock shared by all worktrees; never fast-forward `main` by hand). Release the claims
   (`scripts/claim.sh --release <row>`), remove the sub-agents' worktrees, and start the next
   round.

Notes:

- Claims live in the git common directory, so every worktree sees them; a claim whose worktree
  was removed is free again. `--list` shows the claims.
- A new worktree needs `mise trust` once and a cold `mise run build` (about 14 s); the kotlinc
  cache of `project-fast` is already shared.
- A gate uses all 10 cores, so gates that run at the same moment share them: one gate takes
  about 25 s after an edit, and two or three at once take about two or three times as long. Most of an
  agent's time is reading and thinking, so gates rarely overlap; three or four sub-agents are a
  good number. In the inner loop, a sub-agent rechecks only its fixtures
  (`scripts/corpus-fast.sh tests/fixtures/<a>`) and keeps the full gate for its commit.

## Things learned from kotlinc output (do not rediscover them)

Reference for matching kotlinc's bytes, which is no longer required (see "The bar"); still useful
to read a class diff and to keep simple shapes identical for free.

- `kotlinc -Xno-optimize <probe>.kt -d <dir>` writes the bytecode before kotlinc's optimization passes
  (`OptimizationMethodVisitor`: null checks, casts, constant conditions, boxing, temporary vals, dead code,
  in that order). Use it on a probe to see the slots and temporaries kotlinc allocated before
  `removeUnusedLocalVariables` compacted them: a slot that no instruction or LVT entry uses anywhere in
  the method is removed and the slots above shift down, so a final slot can depend on later code.
- Constant pool order follows ASM: an entry is created when it is first requested, and a request
  creates the entries it depends on first (class before its name, Methodref after its class and
  name-and-type). Attribute names are created at serialization time, in this order per method:
  `Code`, `StackMapTable`, `LineNumberTable`, `LocalVariableTable`,
  `RuntimeInvisibleParameterAnnotations`. Class-level: `SourceFile`, `RuntimeVisibleAnnotations`.
- Local variable names are added to the pool when the method is finished, in table order
  (closed scopes first in close order, then parameters).
- Method-level annotations and parameter annotations are created at the start of the method.
- `StackMapTable`: a frame is the locals definitely assigned on every path (definite assignment),
  with a stack. Frames are `same`, `same_locals_1_stack_item`, `append`, `chop` or `full`, chosen
  by comparing with the previous frame. Loop heads always get a frame. A frame's class entries are
  created when the method finishes.
- `if (a op b)` jumps on the negated comparison. `iinc` for `x = x + c` and `x = x - c` with a
  small constant. `iconst_m1..5`, then `bipush`, `sipush`, `ldc`.
- `println(v)`: a parameter or local is loaded after `System.out`; any other value is computed
  first, then `System.out`, then `swap`. An `Int` value that is not a parameter goes through a
  temporary local.
- String templates: a single `$name` is `String.valueOf`; otherwise a `StringBuilder`, with a
  one-character literal appended as `char`, a longer literal as `String`, `Int` values as `int`.
- Non-null `String` parameters get `Intrinsics.checkNotNullParameter` and `@NotNull`. Nullable
  ones get `@Nullable` and no check. A `String` return gets a method-level `@NotNull`.
- `?:` is `dup; ifnonnull; pop; <right>`. `!!` is `dup; Intrinsics.checkNotNull`.
- `when` over a class value with `is` branches: the subject is copied to a temporary only with two or
  more checks (one check reads it directly), and the temporary's slot is free after the `when`. Each
  branch's line is set at its `instanceof`, then `ifeq` to the next check and `goto end` unless the
  branch returns. Without `else`, the last failed check falls to `new NoWhenBranchMatchedException`,
  `dup`, `<init>`, `athrow` on the `when` line. The checks read the temporary. A member call on a
  smart-cast parameter loads the parameter and `checkcast`s it to the subclass first; passing it on
  as its declared type needs no cast.
- `val t = p` copies a class-typed parameter: kotlinc keeps the local and does not fold the `when`
  over it. A local built by a constructor call is folded (kotlinc rejects `is` checks on it that can
  never match), so rmt refuses it.
- A subclass value passed for a superclass parameter is `checkcast` to the parameter's class, as
  `String` for `CharSequence` is. A value of the same class gets no cast. Class-typed parameters get
  `checkNotNullParameter` and `@NotNull` as `String` parameters do.
- Int expressions made of literals are folded at compile time with JVM wrapping, so `1 + 2 * 3` is
  `bipush 7`; a division by zero is not folded.
- A module name other than `main` is written into the metadata of every class and file facade as field
  101 (a string index, last in the message). `main`, given or not, writes nothing.
- Metadata is protobuf: messages are written in field-number order, not call order. Strings are
  numbered in first-use order, predefined class names (`kotlin/Unit`, `kotlin/Int`, ...) are stored
  as predefined indices, and nullable types carry the nullable flag before the class name.
- A class's `kotlin.Metadata` has `k=1`, `Class` with `fq_name`, `supertype`, `constructor` (with
  the `<init>` JVM signature), and `function` messages with value parameters.

## Working style

- One writer per file within a worktree. One row per sub-agent; the lead's commit combines the
  rows of one round.
- Failing fixtures (refused or BAD) live in `tests/pending/`, not `tests/fixtures/`. A fixture that
  runs the same belongs in `tests/fixtures/` even if its bytes differ.
- Report measured outcomes (fixtures byte-identical, tests passing) rather than expectations.
