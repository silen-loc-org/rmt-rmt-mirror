//! Calls of inline functions of the libraries, as kotlinc's bytecode inliner expands them: the body
//! of the function is copied from its class file into the caller. The copy keeps the instructions
//! and the debug tables of the library method, with its locals moved into fresh slots of the caller
//! (named with `$iv`), its parameter checks left out, and its lambda parameters replaced by the
//! lambda literals of the call. Its lines are the library's own, mapped through the library class's
//! `SourceDebugExtension` to the lines of the library's source file, which get virtual lines of the
//! caller's source map.

use std::collections::{HashMap, HashSet};

use std::rc::Rc;

use kt_asm::opcodes as op;

use kt_asm::reader;

use kt_asm::symbols::Constant;

use kt_asm::tree::{CodeNode, Insn, LocalVariableNode};

use kt_front::fir::{Argument, CallableTarget, Expr, Lambda, LocalId, Statement};

use kt_front::symbols::{FunctionSymbol, Owner};

use kt_front::types::Type;

use crate::code::{self, Code, block_statements, checkcast_parameter, expression};

use crate::lambda;

use crate::module::{LineRun, Module};

mod expand_call;
mod inline_lambda_body;
mod inlined_class;
mod lambda_body_value;
mod scan_boxes;
pub use expand_call::*;
use inline_lambda_body::*;
pub use inlined_class::*;
use lambda_body_value::*;
pub(crate) use scan_boxes::*;

/// The source of a class `this` stored erased as an extension receiver of a type parameter.
const ERASED_THIS: &str = "<erased this>";

const OBJECT: &str = "Ljava/lang/Object;";

const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";

/// A library method: its code, and the source map of its class.
pub struct LibraryMethod {
    pub code: CodeNode,
    pub smap: Smap,
    /// Whether the method is `@InlineOnly`, which kotlinc expands without lines or a source map.
    pub inline_only: bool,
}

/// The `Kotlin` stratum of a `SourceDebugExtension`: the files it names, and the ranges that map the
/// class's own line numbers (its output) to the lines of those files (its input).
pub struct Smap {
    files: Vec<SmapFile>,
    ranges: Vec<SmapRange>,
}

struct SmapFile {
    id: u32,
    name: String,
    facade: String,
}

struct SmapRange {
    input: u32,
    file: u32,
    count: u32,
    output: u32,
}

/// A copy, for an inline body, of a library anonymous class that takes the lambda of the call
/// (`ComparisonsKt__ComparisonsKt$compareByDescending$1(selector)`). kotlinc copies the class into the
/// caller, named `Owner$method$$inlined$callee$N` and enclosed by the method, and the copy keeps no
/// lambda: the lambda is inlined into the methods that called it.
pub struct InlinedClass<'a> {
    /// The name of the copy, which is set when it is recorded.
    pub name: String,
    /// The library class that is copied.
    pub library: String,
    /// The lambda literal of the call, inlined into the copy's methods. `None` when the call passes a
    /// function value (a parameter of the caller): the copy keeps the value in its field and calls it.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
    pub lambda: Option<Rc<Lambda<'a>>>,
    /// The index of the lambda (or of the function value) among the constructor's parameters.
    pub lambda_index: usize,
    /// The class and method of the caller that the copy is enclosed by, with the method's descriptor.
    pub owner: String,
    pub method: String,
    /// The method the copy's name is built from, when it differs from `method` (a copy inside an inlined lambda's body).
    pub name_method: String,
    /// The JVM enclosing method of the copy when it differs from `method` (a copy made by a property
    /// initializer is enclosed by the constructor).
    pub enclosing: Option<String>,
    /// The `EnclosingMethod` of a copy made in a lambda's body, with its descriptor: the method the lambda
    /// expression is in (`V2Kt.g`, with `g`'s descriptor), or `<clinit>` (`()V`) in a top-level property's
    /// lambda (`Pa4Kt.<clinit>`). Derived from kotlinc output, probes `pa4` and `shapes/v2`, `v3`, `v4`.
    pub lambda_enclosing: Option<(String, String)>,
    pub descriptor: String,
    /// The library function whose body makes the copy (`sortedByDescending`).
    pub callee: String,
    /// The caller's file, whose line is the source of the lambda's body.
    pub file: usize,
    /// The base of the lambda's marker in the caller, and its number among the markers of the base.
    pub marker: String,
    pub number: u32,
    pub names: HashMap<LocalId, String>,
    /// The type parameters of the library function that makes the copy, with the types of the call
    /// (`T` = `String`): kotlinc writes them into the copy's generic signatures.
    pub type_arguments: Vec<(String, Type)>,
    /// The values the lambda captures, which the copy's constructor takes after the library's
    /// parameters and stores in fields (`$prefix$inlined`).
    pub captures: Vec<CapturedValue>,
    /// The `this` of the caller's class, which the lambda captures (`LThermostat;`): the copy keeps it in
    /// `this$0`, after the captured values, and its body reads the caller's `this` through it.
    pub this_capture: Option<String>,
    /// The lambda's value parameter is the element of a `Map.keys` receiver: a platform value class over a primitive,
    /// whose property reads are checked first (`box-impl; checkNotNull`; see `Code::platform_value_locals`).
    pub platform_value: bool,
}

/// A local that the lambda of an inlined copy captures: the copy's field, its descriptor, and the local.
pub struct CapturedValue {
    pub id: LocalId,
    pub field: String,
    pub descriptor: String,
    /// The declared type of a shared `var`, whose cell's `element` the copy reads with a `checkcast`.
    pub shared_type: Option<Type>,
}

/// The first library slot number of the captured locals read by a copy's constructor call, which no
/// slot of a library body reaches.
const CAPTURE_ALIAS_BASE: u32 = 0x4000_0000;

/// The `kotlin.Metadata` of a copy of a library anonymous object: the library's data (`d1`, `d2`) with
/// the class kind and the class's extra flags, as kotlinc writes it (`groupingBy`'s object, derived
/// from kotlinc output). A lambda's class (synthetic, no data) keeps the synthetic annotation.
/// The field of `anonymousObjectOriginName` in a class's protobuf message (`JvmProtoBuf`).
const ORIGIN_FIELD: u32 = 103;

/// The kinds of values on the operand stack, which a spilled value needs to be stored and loaded.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    I,
    F,
    J,
    D,
    A,
}

/// The parameter of an inline function: a value on the stack, or a lambda literal of the call.
enum Passed<'r, 'a> {
    Value(&'r Expr<'a>),
    Lambda(Rc<Lambda<'a>>),
    /// The arguments of a `vararg` parameter, built into its array.
    Vararg(&'r [(bool, Expr<'a>)]),
    /// A parameter left to its default, with the index of the parameter.
    Default(usize),
}

/// The classes whose value an iterator is taken from for kotlinc's `ProgressionIteratorBasicValue`: a range or
/// progression cast to `Iterable` keeps its type.
const PROGRESSION_CASTS: [&str; 7] = [
    "java/lang/Iterable",
    "kotlin/ranges/CharProgression",
    "kotlin/ranges/CharRange",
    "kotlin/ranges/IntProgression",
    "kotlin/ranges/IntRange",
    "kotlin/ranges/LongProgression",
    "kotlin/ranges/LongRange",
];

/// The result of a scan for boxed primitives: the instructions that the rewrite removes or replaces, the
/// number of boxes among them, and the locals that hold a boxed value in some store with the primitive
/// each one holds (`I`, `J` or `D`).
struct BoxScan {
    removed: Vec<bool>,
    replaced: Vec<Option<Vec<Insn>>>,
    boxes: usize,
    unboxed: HashMap<i32, char>,
    /// The joins whose every path carries a box of one kind (`resolved` in `scan_boxes`).
    joins: usize,
}

/// Removes the boxing of a primitive that an expansion stores into an erased (`Object`) local, as
/// kotlinc's `RedundantBoxingMethodTransformer` does: the box goes, the local holds the primitive, its copies
/// read it as that primitive, its unboxing uses (`checkcast Number; intValue`, `longValue`, `doubleValue`) go,
/// and `compareTo` of two boxed `Int`s becomes an integer comparison. The decision is made per store (see
/// `scan_boxes`). `seeds` are the locals the caller stored a box into, with the primitive. The rewrite is all
/// or nothing: a boxed value used any other way, or a boxed value left on the stack at the end, leaves the
/// instructions as they are.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
// (derived from kotlinc output: the box of `fold(0)`'s initial value is removed, the accumulator's copy and
// the lambda's unboxing read the `int`; `fold(0.0)` the same with `dstore`/`doubleValue` (fixture `inlslots15u13e`);
// the pinned sources are not fetched here)
/// The rewritten instructions, the locals that now hold a primitive with its kind, and the removed instructions.
type BoxRewrite = (Vec<Insn>, HashMap<i32, char>, Vec<usize>);

/// The library inline functions over a value class of the module that are lowered (row 15u39e10a). Each one is
/// measured on the grid `target/e10a/grid` (probes of `List<Sku>`, `List<Qty>`, `List<Cents>`), derived from kotlinc
/// output. A function that is not listed is refused, as are shapes outside `lifted_position`.
const LIFTED_FUNCTIONS: &[&str] = &[
    "buildList",
    "buildMap",
    "filterValues",
    "compareBy",
    "count",
    "listOf",
    "maxBy",
    "associate",
    "associateBy",
    "filter",
    "any",
    "find",
    "first",
    "last",
    "firstOrNull",
    "forEach",
    "filterIsInstance",
    "fold",
    "getOrElse",
    "getOrPut",
    "groupingBy",
    "groupBy",
    "ifEmpty",
    "let",
    "map",
    "mapNotNull",
    "maxByOrNull",
    "minByOrNull",
    "mapValues",
    "onEach",
    "reduce",
    "runCatching",
    "success",
    "failure",
    "set",
    "sortedBy",
    "sortedByDescending",
    "sumOf",
    "takeIf",
    "run",
    "with",
    "zip",
    "mutableListOf",
    "mutableSetOf",
    "mutableMapOf",
    "hashSetOf",
    "arrayListOf",
    "setOf",
    "mapCatching",
    "recover",
    "all",
    "plusAssign",
    "minusAssign",
];

/// The lines of a library expansion: the output line of each label of the class's line table, and the
/// virtual line of each output line.
struct LineMap {
    lines_by_label: HashMap<usize, u32>,
    virt_of_line: HashMap<u32, u32>,
}

/// What the expansion knows about the value a lambda takes: its static type in the caller, the type
/// the call is expected to have, and the library's own slot that holds it, when it is a receiver.
struct LambdaHints<'h> {
    /// The virtual line of the library's `invoke`, which a returning body's `nop` is on.
    invoke_line: Option<u32>,
    source: Option<&'h str>,
    /// The sources of each parameter's value, from the library's loads before `invoke`.
    param_sources: Vec<Option<String>>,
    expected: Option<&'h str>,
    alias: Option<u16>,
    box_in_scope: bool,
    /// Whether the library's function type returns a type parameter, which the library reads as an erased
    /// `Object` (`minOf`'s `selector: (T) -> R`): a primitive value of the lambda is boxed.
    erased_return: bool,
    /// The lambda's erased result is the accumulator of the call (no erased parameter but the lambdas'), which
    /// the library stores in an `Object` local (`reduce`): a primitive result is boxed for that store.
    accumulator: bool,
    /// The line of the call, which a `Unit` body's `nop` is on.
    call_line: Option<u32>,
    /// The virtual line of the `fake.kt` line that an inlined lambda's marker is on, in an `@InlineOnly` body.
    fake_line: Option<u32>,
    /// Whether the enclosing library function is `@InlineOnly`.
    inline_only: bool,
    /// Whether the called library function is an extension (it has a receiver).
    extension: bool,
    /// Whether the lambda's body starts on the call's line (`run { x }` on one line).
    body_same_line: bool,
    /// Whether the library's `invoke` is the first thing its body runs (only loads before it).
    body_start: bool,
    /// For each parameter, a slot of an earlier lambda's frame that kotlinc's `LocalVariablesSorter`
    /// maps its key to again, instead of a new slot.
    reused: Vec<Option<u16>>,
    /// The erasure of the library's declared result of the lambda's function type, when it is a class
    /// (`flatMap`'s `(T) -> Iterable<R>`): the lambda's value is cast to it, not to the lambda's own
    /// result type.
    declared_result: Option<String>,
    /// Whether the call is `Result.fold` with a function value as `onSuccess` (see `fold_of_function_value`): the
    /// lambda's `Result` value is joined with the value of that generic call, so it is boxed (`box-impl`).
    erased_join: bool,
}
