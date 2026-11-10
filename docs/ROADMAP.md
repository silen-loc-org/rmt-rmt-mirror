# rmt roadmap

Goal: a Kotlin/JVM compiler in Rust whose output is byte-identical to kotlinc 2.4.21 (pinned in
`UPSTREAM.json`), faster than kotlinc, usable from Gradle, and eventually able to compile its own
upstream source.

## How a step is accepted

A step is done when:

1. Its fixture lives in `tests/fixtures/<step>/main.kt`, with the kotlinc output in
   `tests/fixtures/<step>/expected/` (generated with the pinned kotlinc, never edited by hand).
2. `mise run corpus` reports byte-identical for every fixture, including the earlier ones.
3. `mise run ci` passes (fmt, clippy with `-D warnings`, tests).

Hill climbing: each step is one change at a time. A change is kept only if it moves the corpus
forward and does not break an earlier fixture. A failing attempt is reverted, and the diff against
kotlinc (`javap -v -p`) is written down as the next thing to learn.

## Steps

| # | Step | Fixture | Status |
|---|------|---------|--------|
| 1 | Top-level `fun f()` returning Unit, `println("<literal>")`, `main` entry wrapper | `hello` | done |
| 2 | Calls between same-file functions with no arguments; wrapper placed after all functions | `calls`, `main-first` | done |
| 3 | `String` parameters: null-check prologue, `@NotNull` parameter annotations, LocalVariableTable for parameters, metadata value parameters, `println(param)`, calls with string-literal arguments | `params` | done |
| 4 | String templates `"$x"` over `String` parameters (JVM target 1.8 string building) | `templates` | done |
| 5 | `Int`: literals, parameters, return values, arithmetic (`+ - * / %`), `println(Int)` with temporaries | `ints` | done |
| 5b | `if` / `else` with `Int` comparisons (`== != < <= > >=`), StackMapTable for branch targets. Still open: `Boolean` values and `&&` / `\|\|` | `control`, `branches` | done |
| 6 | Local `val` / `var` of type `Int`, assignment (`x = x + c` as `iinc`), `while`, `for` over literal ranges, frames from definite assignment, LocalVariableTable scopes | `loops` | done |
| 6b | `String` locals, `for` over a name as the end (rotated loop), `break`, `continue` | `locals6b`, `continue6b` | done |
| 7 | `String` and `Int` returns, expression bodies, nullable parameters and types (`String?`), `null`, `?:`, `!!`, stack-carrying frames, method and parameter nullability annotations. Still open: Unit expression bodies | `returns7`, `nullable7` | done (except Unit expression bodies) |
| 8a | Classes with the default constructor and member functions without parameters; class metadata (`k=1`) | `class8a` | done |
| 8b | Member functions with parameters (`String`, `Int`), calls with arguments on instances, parameter metadata of member functions | `class8b` | done |
| 8c | Primary constructors with parameters, `val` properties (fields, getters, `@NotNull` field annotations), `Int` and `String?` properties, property reads in member functions and templates, constructor arguments | `class8c`, `class8c2` | done |
| 8d | `open` classes (non-final class and members, `open`/`override` flags in metadata), superclass constructor calls with arguments, inherited member calls (also unqualified, dispatched on `this`), `override`, `super.name(args)` | `class8d`, `class8d2` | done |
| 9 | Standard library calls resolved through kotlin-stdlib metadata: extension and top-level functions of `kotlin`, `kotlin.text` and the other default imports that are not inline and take no default arguments (`String.repeat`, `String.isBlank`), `String.length` (a string literal's length is folded), `Boolean` and `CharSequence` types. Still open: collections (generics, boxing, vararg), inline functions, default arguments | `stdlib`, `stdlib2` | done (narrow) |
| 10 | Java interop: `.java` sources in the same compilation (declarations: public static methods over `int`, `boolean`, `void`, `String`, `CharSequence` and primitive arrays), JDK classes read from the module image `lib/modules` (static methods of `java.lang`, such as `Math.max` and `Integer.parseInt`). Still open: instance members, constructors, fields, classes outside `java.lang` (imports), generics, `String` results of Java methods (platform types) | `java1`, `jdk1`, `jdk2` | done (narrow) |
| 11 | Multiple files and packages: one facade per file in its package directory, top-level functions resolved through explicit imports, the file's own package and star imports, one `.kotlin_module` part per package. Calls to inline library functions are refused (the inline flag is bit 10 of the function flags). Still open: classes in packages, `-classpath`, package-qualified calls | `packages` | done (narrow) |
| 12a | `when` over an `Int` local or parameter with constant conditions (`a, b -> ...`, `else`), as a statement or an expression. One constant is an if-chain; more use `tableswitch` or `lookupswitch` by kotlinc's size rule. Line tables follow kotlinc (branch lines, `val` and `return` lines). Still open: other subjects (String, property, expression), ranges and `is` conditions | `when12a`, `when12a2`, `when12a3` | done |
| 12b | Data classes over non-null `Int` and `String` properties: `componentN`, `copy` with its synthetic `copy$default`, `toString`, `hashCode`, `equals`, and the data metadata (class flag, operator and synthesized member flags, default-value parameters). Still open: `copy` and `equals` called from user code (they take the class type and `Any`), nullable and other property types | `data12b`, `data12b2` | done (narrow) |
| 12c1 | Generic top-level functions with an unbounded type parameter (`fun <T> f(a: T): T`): erasure to `Object`, the `Signature` attribute, the type-parameter and type-reference metadata, `Int` arguments boxed with `Integer.valueOf`, an `Int` result unboxed through `Number.intValue`, a `String` result printed as `Object`. Still open: lambdas and function types (12c2, 12c3), inline functions (12c4), generic classes and member functions, bounds, several type arguments that differ | `gen12c1`, `gen12c1b` | done (narrow) |
| 12c2 | Non-inline lambdas over `() -> Unit`: a lambda literal passed as an argument (also as a trailing lambda), `invokedynamic` with `LambdaMetafactory`, the `BootstrapMethods` attribute, synthetic `main$lambda$N` methods numbered per function, `f()` calls of a function-typed parameter, `Function0` parameters with `checkNotNullParameter`, the `Signature` attribute and the type-argument metadata. Still open: lambdas in classes, lambda bodies that are not calls, captures, function-typed locals and return types | `lam12c2`, `lam12c2b`, `lam12c2c`, `lam12c2d` | done (narrow) |
| 12c3 | Function types of one `Int` to an `Int`, `(Int) -> Int`: lambdas with an `it` or an explicit `x ->` parameter whose body is one `Int` expression, `Function1.invoke` with boxing and `Number.intValue` unboxing, the `(I)I` lambda method with `Integer` samples in `invokedynamic`, the `Signature` attribute with `-` on the parameter type, and the metadata of the type arguments. Still open: other function types with several or non-`Int` parameters, block lambda bodies with results, function types as results and locals | `fn12c3`, `fn12c3b`, `fn12c3c` | done (narrow) |
| 12c4 | Inline functions of one `() -> Unit` parameter, called as a statement with a lambda literal: the body is expanded in place with `$i$f$<name>` and `$i$a$-<name>-<Facade>$<function>$<N>` marker locals, the `nop` markers, the body's lines numbered after the file's lines in a `SourceDebugExtension` with the `Kotlin` and `KotlinDebug` strata (also as the invisible annotation), the inline function's own marker, the version requirement of inline functions with function-typed parameters, and one lambda counter per function shared with non-inline lambdas. Still open: stdlib inline functions such as `repeat` (their bodies come from the library, with a `fake.kt` source map), inline functions with other parameters or results, inlined lambdas with parameters | `inl12c4`, `inl12c4b`, `inl12c4c`, `inl12c4d`, `inl12c4e` | done (narrow) |
| 12d | Sealed classes without constructor parameters: `sealed class` is abstract with a private constructor, which the metadata records as protected, plus the synthetic `<init>(DefaultConstructorMarker)` that subclasses call with `aconst_null`; the sealed modality flag and the packed `sealed_subclass_fq_name` list; subclasses of sealed classes, including sealed classes that extend sealed classes. Still open: sealed classes with constructor parameters, `is` checks and exhaustive `when` over a sealed subject, sealed classes in other files | `seal12d`, `seal12d2`, `seal12d3` | done (narrow) |
| 12e | `when` over a parameter of a class declared in the file (sealed or open), with `is Class ->` branches, as a statement or an expression: `instanceof` tests, the subject smart cast to the subclass in its branch (member calls `s.m()` with `checkcast`), an `else` or checks that cover the subclasses (`NoWhenBranchMatchedException` otherwise). Class-typed parameters get `checkNotNullParameter` and `@NotNull`, a subclass argument for a superclass parameter gets `checkcast`, and the subject is copied to a temporary when there are two or more checks. Still open: local `val`s of class types (kotlinc folds a `when` over `val s: Shape = Circle()`), properties, constructor parameters and return types of class types, `is` with several conditions per branch, `is` on a sealed subclass (not measured), and classes outside the file | `seal12e`, `seal12e2`, `seal12e3`, `seal12e4`, `seal12e5`, `seal12e6`, `seal12e7`, `seal12e8`, `seal12e9`, `seal12e10` | done (narrow) |
| 13 | Gradle integration: a Kotlin Gradle plugin route that calls `rmt` instead of kotlinc | `gradle` | |
| 14 | Speed: rmt at least 4x faster than kotlinc on the same input (hyperfine, one run) | `bench` | |
| 15 | A real project: compile one of the user's Kotlin+Java modules with byte-identical output | `project` | |
| 16 | kotlinc's own source compiles with rmt and the output runs the kotlinc test suite | `self` | |

Steps 1 to 7 are complete apart from Unit expression bodies. Step 8 is complete (8a to 8d). Steps 9, 10 and 11 are done in narrow form. Step 12 is split: 12a (`when` over an Int), 12b (data classes over Int and String), 12c1 (generic functions), 12c2 (non-inline lambdas over `() -> Unit`), 12c3 (`(Int) -> Int` function values), 12c4 (inline functions over `() -> Unit`) and 12d (sealed classes without constructor parameters) are done. 12e (`is` checks and exhaustive `when` over a class-typed parameter) is done in narrow form. Still open: stdlib inline functions such as `repeat`, and the open items of 12e.
