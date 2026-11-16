# Plan: finish step 15 (http4k `core`) so that step 16 can start

Step 16 (kotlinc's own source) starts when step 15 is done: every main file of http4k `core`
compiles with rmt, and the output directory is byte-identical to kotlinc 2.4.21's. This plan is the
way there. It is measured, and each phase ends on a number that a script prints.

## The target, measured

- Source: `http4k-core-6.61.0.0-sources.jar` (Maven Central, the version whose `core` matches the
  roadmap's count): 106 `.kt` files, 7896 lines, packages under `org.http4k`.
- Classpath (from the pom): `kotlin-stdlib` (the kotlinc one), `dev.forkhandles:result4k:3.0.0.0`
  and `dev.forkhandles:values4k:3.0.0.0` (scope `provided`).
- Oracle: `kotlinc <106 files> -module-name http4k-core -classpath result4k.jar:values4k.jar -d out`
  exits 0 in 9 s, with 0 errors and 19 warnings, and writes **528 class files** and
  `META-INF/http4k-core.kotlin_module`.
- rmt today: **0 of 106 files** compile one at a time. The first error in each file is a missing
  syntax or feature (`expected fun` 31, indexing `[` 24, `${...}` 17, `expected (` 6,
  `expected a member function` 5, others below 4).

What the 528 class files contain (kotlinc output, `javap -v`):

| Kind | Count |
| --- | --- |
| File facades (`*Kt`) | 62 |
| Nested, companion and anonymous classes (`$` in the name) | 294 |
| of which `Companion` | 64 |
| of which anonymous objects and regenerated inline objects (`$1`, `$$inlined$`) | 162 |
| `DefaultImpls` of interfaces | 15 |
| `$WhenMappings` | 2 |
| Classes with `SourceDebugExtension` (inlined code) | 134 |
| `invokedynamic` call sites, all `LambdaMetafactory.metafactory` | 388 in 123 classes |
| Inlined lambda bodies (`$i$a$-` markers) | 828 |

Inlined stdlib functions (35 distinct, by `$i$f$` count): `map` 112, `mapTo` 110, `invoke` 70,
`filter`/`filterTo` 46, `fold` 45, `forEach` 32, `enum` 28, `filterNot` 17, `flatMap` 16, `all` 14,
`caseInsensitiveEnum` 11, `any` 11, `mapNotNull` 10, `first` 10, `getOrPut` 8, `firstOrNull` 8,
`groupBy` 6, and 18 more with 1 to 5 uses.

Library classes referenced from the output: 135 JDK classes (`java.lang` 30, `java.util` 16,
`java.io` 14, `java.time` 13, `java.net.http` 13, `java.net` 11, `java.util.concurrent` 8,
`com.sun.net.httpserver` 4, ...), 51 `kotlin.*` classes, 6 forkhandles classes.

Source features (lines / files): extension functions 301/48, `private` 266/52, default arguments
211/48, lambdas with parameters 191/45 and `it` 403/70, generic functions 131/30, `?.` 117/36,
`when` 104/41, `?:` 101/41, callable references `::` 106/28, `operator fun` 100/27, top-level and
nested `object` 84/33, `data class` 55/34, `companion object` 44/33, `is` checks 50/23,
annotations 127/27, named arguments 61/12, indexing 60/24, `${...}` 41/24, `throw` 42/17,
`internal` 40/21, interfaces 37/24, generic classes 37/16, `vararg` 31/19, object expressions
27/17, `try` 25/17, `::class` 18/9, typealiases 17/16, `@JvmName` 16/6, `by lazy` 15/4,
`reified` 14/7, inline functions 14/8, `enum class` 12/9, `@Deprecated` 12/9, `const val` 11/8,
`infix` 11/5, `@JvmStatic` 10/4, `fun interface` 8/7, `sealed` 8/8, raw strings 8/5. Not used:
`suspend`, `lateinit`, `inner class`.

## What has to change in rmt

rmt is 14.5k lines. `kt_codegen` (6.6k lines) checks and lowers in one pass over a closed type
`Ty` with hand-picked members (`StringList`, `Function1Int`, ...). That cannot carry http4k, which
needs any class type, generics with inference, nullability of every type, JDK and jar classes, and
kotlinc's lowerings (lambdas, inline splicing, anonymous classes). The plan keeps the 82 fixtures
green throughout and moves the compiler in phases, each with its own exit number:

1. a full parser for the syntax `core` uses,
2. a symbol table over the module and the classpath (stdlib, jars, the JDK image),
3. a general type system and checker (resolution, inference, smart casts),
4. a lowered IR that follows kotlinc's JVM backend lowerings, and the class-file writer behind it,
5. complete metadata,
6. a hill-climb over the 528 class files.

The existing fixtures are the regression gate at every commit (`mise run corpus`). A phase that
replaces a part of the pipeline replaces it for the fixtures first; it is merged only when the
corpus is still byte-identical.

## Phases and their exit numbers

| Phase | Work | Exit |
| --- | --- | --- |
| 15g0 | The project fixture: the 106 sources, unmodified, in `tests/projects/http4k-core/src`, the two forkhandles jars in `tests/libraries/forkhandles/` with their SHA-256 in `UPSTREAM.json`, a `classpath` and `module-name` file, and `scripts/project-status.sh` (mise task `project`): runs kotlinc once (cached), then rmt in three modes and prints `parse N/106`, `check N/106`, `classes N/528`, `module identical yes/no` | the script runs; baseline printed |
| 15g1 | Parser and AST for every construct in the list above: packages and imports (with `as`), every declaration form and modifier, type parameters with variance and bounds, function types with receivers, properties with accessors and delegates, all expressions (lambdas, anonymous objects, `when` forms, `try`/`catch`/`finally`, templates, raw strings, indexing, ranges, `?.`, `?:`, `!!`, `as`, `as?`, `is`, `::` references, labels, `this@`, `super`, named and spread arguments, trailing lambdas), annotations with arguments and use-site targets. The grammar follows upstream `compiler/psi/src/org/jetbrains/kotlin/parsing/` (`KotlinParsing.kt`, `KotlinExpressionParsing.kt`) for precedence. Codegen refuses AST nodes it does not lower, as today | `parse 106/106`, corpus green |
| 15g2 | Symbols: a declaration table for the whole module (all packages, nested classes, typealiases), imports and default imports; library symbols from Kotlin metadata in jars (classes, functions, properties, typealiases, type parameters, nullability: `kt_library` grows from top-level functions to everything) and from Java class files (the JDK through `kt_jimage`, jars), with the generic `Signature` attribute and kotlinc's Java-to-Kotlin class mapping (`core/compiler.common.jvm/.../JavaToKotlinClassMap.kt`) | every import and written type in the 106 files resolves (`rmt -Xrmt-resolve-types`, `types` in `mise run project`); names inside expressions need types and are 15g3's |
| 15g3 | Types and checking: a general `KotlinType` (classifier, arguments with variance, nullability, flexible types for Java), subtyping and substitution, overload resolution with most-specific choice, extension and implicit receivers (`this`, lambda receivers as in `apply`), inference for generic calls with lambdas (narrow port of FIR's constraint system), smart casts, SAM conversion, default, named and `vararg` arguments. The fixtures move to it first | `check 106/106`, corpus green |
| 15g4 | Lowering in kotlinc's order (upstream `compiler/ir/backend.jvm/lower/`): property accessors and backing fields, constructors and `init` order, `$default` stubs for members and constructors, companion and objects, data classes, enums with `$WhenMappings`, sealed classes, interface default methods and `DefaultImpls` (mode measured from the oracle), lambdas as `invokedynamic` with their synthetic methods and names, anonymous objects and their `$N` numbering, callable references, user and stdlib inline functions with `$$inlined$` regeneration and SMAP, `reified`, `try`/`finally`, `when`, templates, intrinsics. Each lowering lands with a small fixture that is byte-identical before it is applied to http4k | each lowering's fixture identical; `classes` rising |
| 15g5 | Metadata for every declaration kind used: properties with accessor flags and JVM signatures, type parameters and bounds, nested classes, generic typealiases, `.kotlin_module` with all packages | metadata diffs in the project at 0 |
| 15g6 | Hill-climb: rmt compiles the module; every differing class file is diffed (`javap -c -p -v`), the cause gets a fixture, the fix lands, `classes` rises. Files are taken in order of fewest features | `classes 528/528` |
| 15g7 | Gate: `scripts/oracle.sh tests/projects/http4k-core` is identical, and `mise run corpus` runs it | step 15 done; step 16 can start |

### 15g4 split (written when 15g3 was done)

Measured facts that decide the shape of the back end:

- kotlinc writes classes with ASM (IntelliJ `asm-all` 9.6.1, the ow2 ASM 9.6 code) using
  `ClassWriter.COMPUTE_FRAMES | COMPUTE_MAXS` and a `getCommonSuperClass` that always answers
  `java/lang/Object` (`compiler/backend/src/org/jetbrains/kotlin/codegen/ClassBuilderFactories.java`,
  `BinaryClassWriter`). Stack map frames and max stack/locals are therefore ASM's data-flow
  results over the final bytecode, not something the code generator decides.
- Code is generated into ASM tree nodes (`MethodNode`) first: the inliner and the bytecode
  optimisation passes work on them, then the node is replayed into the `ClassWriter`. The constant
  pool order is the order of those visits.
- Stdlib inline functions (35 distinct ones in `core`) are inlined from their class-file bytecode,
  read with ASM `ClassReader`.

| Sub-step | Work | Exit |
| --- | --- | --- |
| 15g4a | `kt_asm`: a port of ASM 9.6's writer side (`ByteVector`, `SymbolTable`, `Label`, `Frame`, `MethodWriter` with `COMPUTE_FRAMES` and `getCommonSuperClass` = `Object`, `ClassWriter`, `FieldWriter`, `AnnotationWriter`). Narrowed: the tree model and `ClassReader` are 15g4a1 | round trip: each of kotlinc's `core` class files is read, visited again in kotlinc's order and written back with frames and maxs recomputed: 512 of 528 identical; the 16 `$inlined$` classes go to 15g4e |
| 15g4a1 | `kt_asm` tree model (`ClassNode`, `MethodNode`, instruction list) and `ClassReader` into it | done: the 512 classes of 15g4a come out identical through the tree; a hand-built tree reads back equal |
| 15g4b | `kt_backend` skeleton on the typed tree: the module's bodies kept by the checker, file facades with top-level functions, `println` on `System.out`, the `main(String[])` entry point and `kotlin.Metadata` through `kt_metadata`, written through `kt_asm`; `rmt -Xrmt-new-backend`. Done narrow: `hello` is byte-identical (`new backend fixtures 1/81`). Parameters and return values are 15g4b1, calls and expressions are 15g4b2 | `new backend fixtures N/81` rising |
| 15g4c | The rest of the fixture features in the new back end (classes, data classes, objects, companions, enums, sealed classes, lambdas, inline functions, defaults, `vararg`) and metadata through the existing writer; then the CLI switches to the new pipeline and `kt_syntax`/`kt_codegen` are removed | `new backend fixtures 82/82`, corpus green on the new pipeline |
| 15g4d | The JVM lowerings `core` needs, in upstream order, each with a fixture: property accessors and fields, constructors and `init`, `$default` for members and constructors, interface `DefaultImpls`, `invokedynamic` lambdas and references, anonymous objects and `$N` names, `when` over enums with `$WhenMappings`, `try`/`finally`, string templates, intrinsics | each fixture identical |
| 15g4e | The inliner: user and stdlib inline functions from bytecode (`$i$f$`/`$i$a$` markers, `$$inlined$` regeneration, SMAP in `SourceDebugExtension`), `reified` | inline fixtures identical; the 35 stdlib functions used by `core` covered |
| 15g4f | The bytecode passes kotlinc runs on method nodes, as the hill-climb shows them needed | measured per pass |

Rows for these phases replace the earlier 15g1 to 15g7 split in `docs/ROADMAP.md`. Narrow phases
add their open items as new rows, as the working rules require.

## Pipeline of the new front and back end

The new pipeline follows kotlinc's own layers, so that each layer's rules can be ported from the
corresponding upstream code and byte identity is decided in one place per concern:

| rmt | kotlinc | Role |
| --- | --- | --- |
| `kt_parse` | PSI parser | syntax tree |
| `kt_front` (resolve, session) | FIR providers, scopes, `ImportingScopes.kt` | names, symbols, types |
| `kt_front::check` | FIR body resolution (tower resolver, inference, data flow) | a resolved, typed tree: every call bound to a symbol, every expression typed, smart casts and implicit receivers explicit |
| `kt_ir` (15g4) | `fir2ir` | the IR shapes kotlinc builds (safe calls, elvis, `for` loops, string concatenations, temporaries) |
| `kt_backend` (15g4, 15g5) | `backend.jvm` lowerings, `ExpressionCodegen`, metadata serializer | class files |

The subset pipeline (`kt_syntax`, `kt_codegen`) keeps the fixtures green until the new pipeline
reproduces them; then it is removed.

## Order and dependencies

15g0 first (measurement), then 15g1 (the parser is independent of the rest and moves `parse`
from 0 to 106). 15g2 and 15g3 depend on it and on each other: symbols first, then the checker on
top. 15g4 and 15g5 can proceed per feature as soon as the checker carries a feature; their fixtures
do not need http4k. 15g6 runs as soon as the first files of http4k check.

## Risks, stated up front

- Size: 15g3 and 15g4 are a large part of a compiler front and back end. They are ported narrowly,
  feature by feature, as the measurement demands, and never ahead of it.
- Inference: kotlinc's choices (which overload, which inferred type) decide the bytes (descriptors,
  casts, boxing). Where FIR's rule is not ported, the rule is derived from kotlinc output and the
  comment says so, as the working rules allow.
- Lowering order: lambda and anonymous class numbering, local slots and line numbers come from
  kotlinc's lowering order. The lowerings are ported in upstream order to keep these stable.
- The JDK: kotlinc reads the JDK it runs on (Java 27, pinned in `mise.toml`). rmt reads the same
  `lib/modules` image.

## After step 15: what step 16 needs (measured when 15 is done)

kotlinc's source at `v2.4.21` mixes Kotlin and Java, builds with Gradle, and uses compiler options
and opt-ins that http4k does not. Its plan is written when step 15 is done, from the same kind of
measurement: file counts, the oracle run, and the first failures.
