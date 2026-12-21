//! Code of one method: the instructions over labels, built from the checked tree. Each expression
//! leaves its value on the stack and reports the JVM descriptor of the value (`V` for none).

use std::cell::RefCell;

use std::collections::{HashMap, HashSet};

use std::rc::Rc;

use kt_asm::opcodes as op;

use kt_asm::symbols::Constant;

use kt_asm::tree::{CodeNode, Insn, LocalVariableNode, TryCatchNode};

use kt_front::check::lookup::mutable_type_check;

use kt_front::fir::{Argument, Capture, Expr, Lambda, LocalId, Statement};

use kt_front::names::ClassId;

use kt_front::symbols::{FunctionSymbol, Origin, Owner, ValueParam};

use kt_front::types::{Type, TypeArg, TypeParamId, Variance};

use crate::module::{LineRun, Module};

mod array_constructor;
mod call_member;
pub(crate) use call_member::eliminate_dead_code;
mod element_loop;
mod expression_inner;
mod finish;
mod get_property;
mod insn;
mod jump;
mod pop_backward;
mod primitive_cast;
mod println;
mod progression_header;
mod progression_loop;
mod provide_delegate;
mod push_argument;
mod safe_access_link;
mod set_source_property;
mod statement_after;
mod template;
mod when_expression;
pub use array_constructor::*;
pub use call_member::*;
pub use element_loop::*;
pub use expression_inner::*;
pub(crate) use finish::*;
use get_property::*;
pub use insn::*;
pub use jump::*;
use pop_backward::*;
use primitive_cast::*;
pub use println::*;
pub use progression_header::*;
pub(crate) use progression_loop::*;
pub use push_argument::*;
pub use safe_access_link::*;
pub use set_source_property::*;
pub use statement_after::*;
pub use template::*;
pub(crate) use when_expression::*;

/// The state of the code that an inline function's expansion stands in front of: the caller's
/// locals and mapping, which come back when the expansion is done.
pub struct Frame<'a> {
    /// The key of the expansion's function, which a `return` of it (or of a lambda inside it) names, the
    /// label its value goes to, and its descriptor.
    pub(crate) return_key: Option<u32>,
    pub(crate) return_label: usize,
    pub(crate) return_descriptor: String,
    /// The callee returns a type parameter: its `return_descriptor` is the erased `Object`, and a `return` in
    /// the body keeps the value's own type (`I` for `T = Int`), as kotlinc's substituted temporary has it.
    pub(crate) return_generic: bool,
    /// The value a `return` of a generic body left at the expansion's end, with its own type (see `return_generic`).
    pub(crate) returned_value: Option<String>,
    /// The `try_frames` depth when the expansion began: a `return` of it copies the `finally` blocks of the
    /// `try`s above this depth only (row 15u22f1).
    pub(crate) try_depth: usize,
    /// The number of open scopes when the expansion began: a return out of an inlined lambda splits the variables of
    /// the expansion from this base around the copies of the `finally` blocks it leaves (`Code::copy_split_base`).
    pub(crate) open_base: usize,
    pub(crate) slots: HashMap<LocalId, (u16, String)>,
    pub(crate) names: HashMap<LocalId, String>,
    pub(crate) types: HashMap<LocalId, Type>,
    pub(crate) shared_locals: HashSet<LocalId>,
    pub(crate) callee: String,
    pub(crate) callee_defaulted: bool,
    pub(crate) callee_descriptor: String,
    pub(crate) callee_owner: String,
    pub(crate) callee_file: usize,
    pub(crate) call_line: u32,
    pub(crate) inline_this: Option<(u16, String)>,
    pub(crate) line_map: Option<(u32, u32)>,
    pub(crate) body_lines: Option<BodyLines>,
    pub(crate) params: HashMap<LocalId, (PendingMarker, Rc<Lambda<'a>>)>,
    /// The local of the call-site value that the expansion was inlined into. The markers of the
    /// inline function's own body are named after the function, not after that local.
    pub(crate) marker_local: Option<String>,
}

/// The virtual lines of an expansion of a user inline function. Its source lines take virtual lines as
/// they are lowered, from the file's counter, so that the lines of a nested expansion come between them as
/// kotlinc numbers them; each run of consecutive lines is one range of the source map.
pub struct BodyLines {
    counter: Rc<std::cell::Cell<u32>>,
    source: u32,
    pub(crate) call_line: u32,
    map: HashMap<u32, u32>,
    runs: Vec<LineRun>,
    /// The state before the last line was mapped: its line, its virtual line, the runs and the
    /// counter before, and the counter after (`BodyLines::unmap`).
    last: Option<(u32, u32, Vec<LineRun>, u32, u32)>,
    /// The ranges of the same source that earlier expansions committed, in order (`with_committed`).
    committed: Vec<crate::module::InlineRange>,
    /// The ranges of the same source committed since the outermost expansion began.
    visited: Vec<crate::module::InlineRange>,
}

/// The fields of an anonymous object that its members read: the captured locals, by id, with the
/// field's name and descriptor, and the `this$0` field of the enclosing class's `this`.
#[derive(Default, Clone)]
pub struct Fields {
    /// A member of a value class (`value.rs`): its `this` is the first parameter, of the underlying
    /// descriptor, and the method is static (`-impl`). The class's name is the `Code`'s owner.
    pub value_underlying: Option<String>,
    pub captured: HashMap<LocalId, (String, String)>,
    pub outer: Option<(String, String, String)>,
    /// The `this$0` fields from the class to its outermost enclosing class: for an inner class of an inner
    /// class, the class and its outer instance's field, then the outer class and its field (row 15u20d).
    pub outer_chain: Vec<(String, String, String)>,
    pub receivers: HashMap<u32, (String, String)>,
    /// The type parameters of the class whose member this is, with their names.
    pub type_params: TypeScope,
    /// Whether the member overrides a generic member of a function type, so that its result is
    /// boxed (`invoke(String)Integer` for `(String) -> Int`).
    pub boxed_return: bool,
    /// Whether this function overrides an `operator` function (inheriting `IS_OPERATOR` in metadata).
    pub inherited_operator: bool,
    /// The `ReturnValueStatus` flags (bits 16-17) of an override of a Kotlin library member: the status it
    /// inherits, see `class.rs:library_return_status`.
    pub library_return_status: i32,
    /// Whether this function belongs to an anonymous object (whose methods share one `$lambda$N`
    /// counter across the anonymous class).
    pub anonymous_class: bool,
    /// Whether the member inherits `protected` visibility from an overridden superclass member.
    pub protected_override: bool,
    /// The JVM name of a local function lowered as a private static method of its file's facade.
    pub local_name: Option<String>,
    /// The class of a local function lowered as a method of a member's class, else its facade.
    pub local_owner: Option<String>,
    /// The values of the code around a local function that its body takes: parameters before the
    /// others, in order.
    pub local_captures: Vec<Capture>,
    /// The class whose `this` a local function of one of its members takes as a parameter (its
    /// `Capture::This`), set with `local_captures`.
    pub local_this: Option<String>,
    /// The declared types of the captured locals of an anonymous object, by id (`Code::captured_types`).
    pub captured_types: HashMap<LocalId, Type>,
}

/// The type parameters that a `Signature` names: each id with its declared name.
pub type TypeScope = Vec<(TypeParamId, String)>;

/// The base of an inline lambda's marker, and whether it takes its number from the method's counter,
/// taken when the lambda is inlined (see `Code::number_marker`).
#[derive(Clone, Debug)]
pub struct PendingMarker {
    pub base: String,
    pub top: bool,
    pub depth: usize,
}

/// The backing field that a custom setter's `field` names.
#[derive(Clone)]
pub(crate) struct BackingField {
    pub local: LocalId,
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    /// A top-level property's field is static; a member's is an instance field.
    pub is_static: bool,
    /// A companion property's field is a static field of its outer class: a custom accessor of the companion
    /// reads and writes it through the outer class's `access$getX$cp` and `access$setX$cp` (row 15r44a5a).
    pub companion_outer: Option<String>,
}

/// How the consumer of a Java generic call that returns a value class of the module reads its erased `Object`
/// (row 15u40c3; derived from kotlinc output, probe `a1`-`a7`, `b1`, `b2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum JavaValueUse {
    /// `x == null` or `x != null`: the `Object` is tested as it is, with no cast (`put(k, v) == null` is `put; ifnonnull`).
    NullTest,
    /// A local stored with a nullable or an inferred platform type: `checkcast Id; astore` (the box is kept).
    Stored,
    /// A nullable local over a reference (`val e: Email? = mail.get(0)`): `checkcast Email; dup; ifnull; unbox-impl;
    /// goto; pop; aconst_null`, the local holds the underlying `String?` (row 15u40c3c; derived from kotlinc output,
    /// probe `c1`).
    NullableStored,
    /// A non-null value: `dup; ldc "get(...)"; checkNotNullExpressionValue; checkcast Id; unbox-impl`.
    NonNull,
    /// A template part of `ArrayList.get` (the Kotlin `List.get` member, not a platform value): `checkcast Id;
    /// unbox-impl`, with no check (row 15u40c3a; derived from kotlinc output, probe `a4`).
    Unchecked,
    /// A template part of another Java call (`Vector.get`, `ArrayDeque.peek`, `HashMap.get`): appended as its
    /// erased `Object` (the box's `toString()`), with no cast and no check (row 15u40c3a; probe `a5`).
    Appended,
}

/// The instructions of a method under construction.
#[derive(Default)]
pub struct Code<'a> {
    /// The line entry (label, line) that a declaration's empty array (`val s = sortedSetOf<String>()`) would
    /// start: kotlinc writes that line at the call that takes the array, not before it (`insn`).
    pub(crate) pending_invoke_line: Option<(usize, u32)>,
    /// Whether the statement being lowered is a declaration (`Statement::Local`), see `pending_invoke_line`.
    pub(crate) declaring_local: bool,
    /// The state of a `tailrec` function's body: its loop head and tail calls (`tailrec.rs`).
    pub(crate) tailrec: Option<crate::tailrec::TailRec<'a>>,
    /// The end labels of the expansions whose `goto`s to the end stay (`Code::keep_gotos_if_branched`).
    pub(crate) kept_gotos: HashSet<usize>,
    /// The backing field of a custom setter: its block's `field` local is read and stored as the field,
    /// with no slot (row 15r19j).
    pub(crate) backing_field: Option<BackingField>,
    insns: Vec<Insn>,
    label_count: usize,
    lines: Vec<(usize, u32)>,
    /// Whether the previous statement of the block is an expression of type `Unit`: kotlinc then
    /// numbers the next statement even when it is on the line of that one.
    after_unit: bool,
    /// Whether the previous statement is a call-like expression of type `Unit` (not an assignment
    /// or an increment): a `for` loop after it on the same line writes its line again.
    after_call_statement: bool,
    /// The JVM slot and descriptor of each local of the body.
    pub(crate) slots: HashMap<LocalId, (u16, String)>,
    /// The source name of each local of the body, for the `LocalVariableTable`.
    pub(crate) names: HashMap<LocalId, String>,
    /// The slot of the extension receiver of the function, which is its first parameter.
    pub(crate) receiver: Option<u16>,
    /// The declared type of each local of the body.
    pub(crate) types: HashMap<LocalId, Type>,
    /// The class that holds the method, and the name of the enclosing function (for the names of
    /// its lambdas), which the lambdas of the method are numbered within.
    pub owner: String,
    pub function_name: String,
    /// The name and the enclosing method of an inlined copy made in a property initializer, which has no
    /// function name: kotlinc names the copy `special` and encloses it in `<clinit>` or `<init>`.
    pub initializer_copy: Option<(String, String)>,
    /// Whether the static initializer being lowered is an object's or an interface companion's: kotlinc writes no
    /// `SourceDebugExtension` for the `Delegates` copy there, so its expansions are recorded as the copy's
    /// (`Module::set_copying`; derived from kotlinc output, probe `ph`, and `ifacecompdeleg15r44a1a2c6`).
    pub drops_static_copy: bool,
    /// The descriptor of the method being lowered, which a callable reference names as its
    /// enclosing method.
    pub function_descriptor: String,
    /// Whether the function being lowered returns a non-null class type: a platform value it returns
    /// with `return` is checked (`return sb.toString()`).
    pub(crate) returns_non_null: bool,
    /// Whether the function being lowered returns a non-null `kotlin.Result`: a `Result` it returns is not boxed
    /// (row 15u39c).
    pub(crate) returns_result: bool,
    /// Whether the lambda being lowered has a non-null class result.
    pub(crate) lambda_returns_non_null: bool,
    /// Set just before an `if` is lowered into a non-null sink (a `return` of a non-null class type, a local declared
    /// as one, an expression body of one): its platform branches are checked (`check_platform_branch`). Taken by the
    /// `if` it is set for, so the `if`s inside its branches see no flag.
    pub(crate) join_sink_non_null: bool,
    /// The file that the method is in, and the inline function being expanded (empty outside of one),
    /// with the first line of its body and the first virtual line that the body's lines map to.
    pub file: usize,
    pub callee: String,
    /// Whether the call being expanded passes a defaulted argument (kotlinc names its copies with `$default`).
    pub callee_defaulted: bool,
    /// The JVM descriptor of the inline function being expanded.
    pub callee_descriptor: String,
    /// The class that declares the inline function being expanded, or the caller's class for a top-level
    /// function.
    pub callee_owner: String,
    /// The source file of the inline function being expanded.
    pub callee_file: usize,
    /// How many expansions the code has made, which tells whether an expansion has a nested one.
    pub expansions: usize,
    /// How many library expansions are open around the code.
    pub library_depth: usize,
    /// How many inlined lambda bodies are open around the code (their spills are numbered by `renumber_lambda_bodies`).
    pub body_depth: usize,
    /// How many user inline function bodies are expanded around the code (`inline.rs:inline_body`).
    pub user_inline_depth: usize,
    /// The depth of the operand stack where each open inlined lambda body starts, innermost last.
    pub body_stack_bases: Vec<usize>,
    /// The first slot of the locals of each open inlined lambda body, innermost last.
    pub inline_body_slots: Vec<u16>,
    /// The width of the spills of `expand` that are live in each open inlined lambda body's node,
    /// innermost last: a new spill takes the slots above them (`LocalVariablesManager`).
    pub node_spills_live: Vec<u16>,
    /// The text of the platform check of a returned library expansion's value, at the expansion
    /// depth that takes it: kotlinc checks the generic value before casting it to its type, and
    /// leaves the check out when the value is known not to be null (`getOrPut(k) { N() }`).
    pub check_before_cast: Option<(usize, String)>,
    /// Whether the expansion took `check_before_cast` (written or left out).
    pub checked_before_cast: bool,
    /// The slot and descriptor of the receiver that the inline function's `this` reads, when it is a
    /// member expanded on a receiver (`$this$enum`).
    pub inline_this: Option<(u16, String)>,
    pub line_map: Option<(u32, u32)>,
    /// The virtual lines of the user inline function being expanded, when its body is lowered.
    pub body_lines: Option<BodyLines>,
    /// The virtual lines of the call-site lambda's body in a copy of an inline function's lambda. Those lines are
    /// the caller's, which the copy's source map names as a source of its own (`+ 2 main.kt p/MainKt`, `5:7`).
    /// They are swapped with `body_lines` while a lambda invoked in the copy is lowered (`invoke_lambda`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SourceMapper.kt:mapLineNumber (derived from kotlinc output; no upstream line cited for the copy's second source)
    pub(crate) copied_lines: Option<BodyLines>,
    /// The lambdas that the parameters of the inline function being expanded stand for.
    pub params: HashMap<LocalId, (PendingMarker, Rc<Lambda<'a>>)>,
    /// The type arguments of the inline function being expanded, by its type parameter, which a
    /// reified `T::class` takes.
    pub reified: Vec<(TypeParamId, Type)>,
    /// The type parameters of the method's function, with their names, as a `Signature` writes them.
    pub type_names: TypeScope,
    /// The caller's state while an inline function is expanded, innermost last.
    pub frames: Vec<Frame<'a>>,
    /// The source line of the enclosing call while evaluating its arguments (used for synthetic
    /// bridge line numbers on inline lambda classes such as `caseInsensitiveEnum$1`).
    pub current_call_line: Option<u32>,
    /// Whether this method belongs to an anonymous object (sharing one `$lambda$N` counter across
    /// all methods of the anonymous class).
    pub anonymous_class: bool,
    /// The lambda methods of the body, in the order they were made, and how many lambdas so far.
    pub lambdas: Vec<kt_asm::tree::MethodNode>,
    /// How many of `lambdas` are the getters of local delegated properties, which come first (row 15u35a).
    pub delegate_getters: usize,
    pub lambda_count: u32,
    /// The name and the count of the lambdas of each inline lambda that encloses the code, innermost last:
    /// a lambda in an inline lambda's body is named after the inline lambda (`f$lambda$0$0`), not counted
    /// in the method (kotlinc numbers the inline lambda's own lambdas inside its context).
    pub lambda_scope: Vec<(String, u32)>,
    /// The source name of the local that the callable reference being lowered initializes, which
    /// names the reference's class (`Owner$f$b$1` for `val b = f::bar` in `f`).
    pub reference_local: Option<String>,
    /// Whether that local has no declared type, so that the reference is typed `KFunction`.
    pub reference_reflect: bool,
    /// The class that a reference is named after when it is in a companion's property initializer,
    /// which runs in the outer class's static initializer (`Outer$Companion$x$1`); the reference is
    /// enclosed by the outer class without a method.
    pub reference_scope: Option<String>,
    /// Source-order 1-based local-class number of the callable reference being lowered, when
    /// pre-assigned in `kt_front` (defaults first, then body).
    pub reference_number: Option<u32>,
    /// The names between the scope and the number of the callable reference being lowered, from
    /// `kt_front` (`Lambda::local_path`).
    pub reference_path: String,
    /// The name that the classes of the code are named after when it is not the method's name: the
    /// property of a delegate (`X` in `MainKt$X$2`, not `X_delegate`), or the function around a
    /// lambda's body (`f` in `MainKt$f$1$1`, not `f$lambda$0`).
    pub class_scope: Option<String>,
    /// The class that the names of the code's classes and markers are made from when it is not the
    /// owner: a companion's delegate is lowered in the outer class's `<clinit>`, but kotlinc names its
    /// inline markers after the companion (`$i$a$-filterNot-Status$Companion$withConstructors$2$1`).
    pub naming_owner: Option<String>,
    /// The enclosing method (name and descriptor) of the classes of the code when it is not the
    /// method itself: `None` inside for a top-level property's initializer (the class alone), the
    /// function around a lambda's body.
    pub scope_enclosing: Option<Option<(String, String)>>,
    /// In a lambda's body, the class name kotlinc invents for the lambda without its owner
    /// (`f$g$1`), which names the markers of the inline calls in it.
    pub invented: Option<String>,
    /// Whether the code is the arguments of a superclass call, whose references are named after the
    /// class alone (`Outer$1`), while its lambdas are named after the constructor.
    pub reference_unnamed: bool,
    /// Set by a copy of a library class while its lambda is inlined: the unused (`_`) reference parameters
    /// that are not loaded, since kotlinc removes their `aload; pop` (derived from kotlinc output,
    /// `observable`'s copy: `vetoable { _, _, new -> }` loads only `old` and `new`).
    pub elide_unused_reference: Vec<bool>,
    /// When lowering an instance property initializer inside `<init>`, the JVM enclosing method
    /// (`<init>`) differs from `function_name` (the property name used for synthetic class naming).
    pub enclosing_method: Option<String>,
    /// The name a method's inline markers are based on, when it is not `function_name`: a property's
    /// getter names its markers after the property (`Box$y$r$1`, not `Box$_get_y_$r$1`; derived from
    /// kotlinc output, fixture `getlambda15r19o`).
    pub accessor_marker: Option<String>,
    /// The marker suffix of each inline lambda that encloses the code, innermost last: a lambda nested
    /// in an inline lambda's body is named after it (`MainKt$f$a$1$1`), not counted in the method.
    pub marker_scope: Vec<String>,
    /// The local that the value being lowered initializes, which names the markers of the inline calls
    /// in it (`MainKt$f$a$1`).
    pub marker_local: Option<String>,
    /// How many markers each marker base has been given.
    pub marker_counts: HashMap<String, u32>,
    /// How many markers the method's own code has made without a local, and its lambdas that are not
    /// inline, which kotlinc numbers together.
    pub method_markers: u32,
    /// Whether the inline call being lowered is the receiver of another inline call, whose line is
    /// written after the boundary `nop` of that call instead of at its own end.
    pub defer_call_line: bool,
    /// Whether the inline call being lowered is the right operand of an equality whose left operand is an
    /// inline call too: the left's expansion resets the last line, so the right's receiver writes its own
    /// line after the expansion's `nop` (`allnop15s8a`).
    pub inline_right_after_inline: bool,
    /// Whether the line just written is a field initializer's (`val T = "z+".toRegex()` in a
    /// `<clinit>`): kotlinc marks it for the field store, so an inline expansion of the initializer
    /// keeps it at its first instruction (`new`) instead of moving it to an in-place receiver's `ldc`
    /// (derived from kotlinc output: `line 5: 0` at `new` in `<clinit>`, `line 2: 4` at `ldc` for a local).
    pub field_store_line: bool,
    /// The nested classes that the code of a source inline function's expansion names, which the
    /// expansion's end hands to the module (`Module::note_inlined_reference`).
    pub(crate) inlined_names: Vec<String>,
    /// The nested classes that a reified type argument of the expansion names (`Outer$In` for `nameOf<Outer.In>()`),
    /// which the caller's code names, not the body: the expansion's end lists them as the caller's own references.
    pub(crate) reified_names: Vec<String>,
    /// The names of the caller's locals, for a lambda body of a call-site copy (`lower_lambda_invoke`): the
    /// call-site lambda's parameters and locals are in the caller's id space, which collides with the copy's
    /// own ids, so they are swapped in while the lambda's body runs (`swap_names_with_caller`).
    pub(crate) caller_names: Option<HashMap<LocalId, String>>,
    /// The counter of each base's markers numbered at the method's top level (`number_marker`). A call-site
    /// copy starts from its caller's and gives them back, since the copies made in one method share them.
    pub(crate) top_marker_counts: HashMap<String, u32>,
    /// The index of a line entry that a later line at the same offset does not replace: a field
    /// initializer's line, which kotlinc marks at the field access's start and keeps when the value's
    /// first mark (a vararg's line) lands at the same offset (`line 151: 11`, `line 152: 11` for
    /// `HEADER_DATA` in http4k `Gzip.kt`; `mark_field_line`).
    pub(crate) pinned_line: Option<usize>,
    /// The expansion is the inline receiver of a field initializer's inline call
    /// (`library::expand_call`).
    pub(crate) field_receiver_line: Option<u32>,
    /// Whether the code is a class's static initializer (`<clinit>`), whose requests of other
    /// classes' private members come after those of the class's other methods.
    pub static_initializer: bool,
    /// Whether an inline lambda of a `Unit` body ended with its `nop` on the call's line, whose own end
    /// `nop` the expansion writes on the next library line.
    pub unit_nop_pending: bool,
    /// The call's line of a discarded `Unit` inline lambda, written again before a `goto` that follows it
    /// (not before the method's return, which has its own line).
    pub trailing_unit_line: Option<u32>,
    /// The highest slot of an inline lambda's marker in the method, so far.
    pub marker_max: u16,
    /// The highest slot of a value (not an inline marker) in the method, so far.
    pub frame_high: u16,
    /// Set when a slot past 65535 was needed (row 15r44c7e1): the JVM cannot hold the method, so `finish`
    /// marks the `CodeNode` and the class writer reports it instead of writing wrapped slots.
    pub slot_overflow: bool,
    /// The loads and stores of the values under a top-level inline lambda, by their place in the code and
    /// their offset from the first spill slot, which the method sets once all its markers are known.
    pub spill_sites: Vec<(usize, u16)>,
    /// The loads and stores of the values under an inlined lambda that is not top-level, by their place in
    /// the code and their offset from the node's `maxLocals` (`renumber_lambda_bodies` numbers them).
    pub(crate) inner_spills: Vec<(usize, u16)>,
    /// The instructions that read or write a constructor's argument temporary, with its offset: kotlinc's
    /// `UninitializedStoresProcessor` takes them after every local and stack spill of the method.
    pub(crate) late_sites: Vec<(usize, u16)>,
    /// The width of the constructor argument temporaries so far: each constructor takes the slots
    /// after the ones before it, as `UninitializedStoresProcessor` raises `maxLocals` for each.
    pub(crate) late_end: u16,
    /// The uninitialized `new; dup` that kotlinc has under a constructor's arguments, before
    /// `UninitializedStoresProcessor` moves them after the arguments: inside an inlined lambda an
    /// expansion that needs an empty stack reserves their spill slots after its arguments.
    pub(crate) uninitialized_below: u32,
    /// The width of the values that the enclosing inline calls have spilled to the spill slots, which
    /// the spills of a nested call come after.
    pub(crate) spill_depth: u16,
    /// Set when the last line entry is the line an inline call's expansion ends on: a `checkcast` of
    /// its value that follows is still on the expansion's last line, before the entry.
    pub(crate) line_after_expansion: bool,
    /// The label of the last line entry before the line that an `else`-branch expansion (`error("no")`) wrote, when
    /// that expansion is the last one before a boxing: the boxing moves the line entry only when the expansion wrote
    /// one of its own (`move_line_after_box`). Taken by `box_value`.
    pub(crate) line_expansion_before: Option<usize>,
    /// The line entry that an inline call's coercion wrote, and the number of line entries, when a store of
    /// its spilled receiver follows: kotlinc writes the line at the `new` of the next inline call instead,
    /// after the store (derived from kotlinc output: `thenby15u33`, line 5 at the `new` of the second
    /// copy, after the `astore`).
    pub(crate) line_after_spill: Option<(u32, usize)>,
    /// The number of line entries when a source inline function's value expansion with a lambda
    /// ended: kotlinc's last line is reset, so a constant or a getter call after it marks its line.
    pub(crate) source_reset_at: Option<usize>,
    /// The line written again after a merged primitive value of an inline call is unboxed.
    pub(crate) unbox_line: Option<u32>,
    /// Set by `optional_nop_before_labels_at` for a merged value's lambda `nop`: the value's line is then
    /// written before its cast, not after its unboxing.
    pub(crate) nop_initializer_line: bool,
    /// The line label of the `nop` that `optional_nop_before_labels_at` wrote (`scope_body_end`).
    pub(crate) nop_marked_label: Option<usize>,
    /// The number of line entries when the last inline expansion ended: kotlinc forgets its last
    /// line there, so the next mark of any line writes an entry.
    pub(crate) line_reset_at: Option<usize>,
    /// The number of line entries when an iterator loop ended: kotlinc marks the line of the statement after it
    /// again, even when it is the loop's line (`for (x in xs) print(x); println("")` on one line).
    pub(crate) loop_exit_at: Option<usize>,
    /// Set by a call with an inline receiver just before its arguments are generated; taken by
    /// `arguments_with_lines` (row 15s7g4).
    pub(crate) args_after_inline: bool,
    /// Set by an array constructor's direct call to an `inline` function (a library `@InlineOnly` one, row 15u1a1a,
    /// or a user one, row 15u1a1b) just before the call is generated; taken by `expand_call` (library) or
    /// `inline::expand_with` (user), whose expansion then writes no line at its return.
    pub(crate) array_init_library_call: bool,
    /// The number of line entries when the last `Char.code` expansion ended (see `line_return`).
    pub(crate) char_code_reset_at: Option<usize>,
    /// The address of the value of the `return` being lowered (`Char.code` of an inline call there gets a `nop`).
    pub(crate) return_value_at: usize,
    /// The address of the `Unit` `if` that is the discarded last statement of an inlined lambda body: it writes no
    /// line at its join (derived from kotlinc output, probe x7: `routes.forEach { if (c) println(1) else println(2) }`).
    pub(crate) discarded_if_at: usize,
    /// How many switches (`int_when`, `string_when`, `enum_when`) have been lowered so far. A `Unit` `when` value whose
    /// count moved is written by its switch, which leaves each branch's value on the stack; otherwise its branches are
    /// statements and the `Unit` object is pushed once after the join (see the `When` arm of `expression_inner.rs`).
    pub(crate) switch_lowered: u32,
    /// Set by `when_expression` for the switch emitter it calls, for a `Unit` `when` value: the emitter takes it and
    /// pushes the `Unit` object at the end of each branch (row 15r19q5a1a1a). Taken at once, so no nested `when` sees it.
    pub(crate) unit_when: bool,
    /// The address of the `!!` that initializes a local, and the local's descriptor (row 15u49aabbaaaa).
    pub(crate) not_null_store: Option<(usize, String)>,
    /// The number of line entries when a statement's inline call with a value that is discarded was popped; the
    /// next statement on the same line marks its line again (derived from kotlinc output, probe `a3i`).
    pub(crate) discarded_expansion_at: Option<usize>,
    /// The previous statement was a call of an inline function (`n.also { }`), whose expansion ended on its line:
    /// the next statement marks its line again, even on the same line (derived from kotlinc output, row 15r35aq12b).
    pub(crate) after_inline_call: bool,
    /// The statements being lowered are those of an inlined lambda's body (`run { println(1); println(2) }`): there
    /// the `println` reset marks the next statement's line too.
    pub(crate) in_inline_lambda_body: bool,
    /// The statement being lowered follows an inline call statement (see `after_inline_call`).
    pub(crate) statement_after_inline: bool,
    /// A line entry taken off a store that has no mark of its own, with the number of entries then:
    /// it is written at the next instruction of an expression (not a `new` or `dup`), unless
    /// another entry was written first.
    pub(crate) carried_line: Option<(u32, usize)>,
    /// The start line of the nearest call around the expression being lowered, which a lambda that
    /// is an `invokedynamic` takes as its own line; `None` in a declaration's body (a lambda's, an
    /// inline function's), where the lambda keeps its own line.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PatchLambdaOffsetsLowering.kt:visitCall
    pub(crate) lambda_anchor: Option<u32>,
    /// Set by an expansion whose value is read from a local of the body (`fold`'s accumulator), which
    /// its use casts to the call's type.
    pub(crate) expansion_erased_value: bool,
    /// The index of the cast of an expansion's erased value (`expansion_erased_value`), which a use
    /// that needs another class replaces: kotlinc coerces the `Object` straight to the use's type.
    pub(crate) erased_value_cast: Option<usize>,
    /// Whether the expression being lowered is an argument of an inline call that kotlinc
    /// evaluates in place (`library::expand`).
    pub(crate) in_place_argument: bool,
    /// The safe access that this expansion is has marked the call's line already, before the
    /// receiver's load that its body takes (`?.trim()` on a line of its own).
    pub(crate) call_line_marked: bool,
    /// The safe access that this expansion is marked the call's line before its receiver's load:
    /// a body that stores the receiver has the line after the store (`?.takeIf { }`).
    pub(crate) stacked_call_line: bool,
    /// The inline call being lowered is a link of a safe-call chain whose receiver copy (`$this$takeIf`)
    /// keeps its slot until the chain ends (`library::expand_call`).
    pub(crate) keep_receiver_copy: bool,
    /// The inline call being lowered is a link of a safe-call chain that is not the chain's elvis, which
    /// keeps only its receiver copy after it (`library::expand_call`).
    pub(crate) chain_statement_link: bool,
    /// The safe-call chain being lowered is the left side of an elvis (its outer link has a fallback).
    pub(crate) chain_elvis: bool,
    /// Whether the call being lowered is a condition that is jumped on (`library::expand`).
    pub(crate) in_condition: bool,
    /// Whether that condition is a `while` loop's, which kotlinc does not generate as a `when`
    /// branch's (`isInsideCondition` stays false), so an `@InlineOnly` value gets no line after it.
    pub(crate) in_loop_condition: bool,
    /// Set by `push_argument` for a value given to an erased parameter (`to(A, B)`'s `Object`): the
    /// generic result of an inline call there is not cast to its class (`erased_result`).
    pub(crate) erased_argument: bool,
    /// Set by an inline expansion for a module value class given directly to a type parameter of the inlined
    /// user function: `push_argument` leaves it unboxed (kotlinc substitutes the type argument in the body).
    pub(crate) inline_unboxed_argument: bool,
    /// Set for an inline call whose value is given to a parameter or a local of the same module value class
    /// (`takeS(id(s))`, `val x: Sku = pick(a, b, f)`): `expand_with` keeps its returned arguments unboxed.
    pub(crate) inline_value_sink: bool,
    /// Set for an inline call whose value is given to an `Object` parameter: `expand_with` boxes its returned
    /// value arguments at their store.
    pub(crate) inline_object_sink: bool,
    /// Set for an inline call stored in a local of the call's own primitive type (`val b = both(6) { .. }`): `expand_with`
    /// keeps a primitive argument that the body returns unboxed (row 15u21a5aa).
    pub(crate) inline_result_primitive: bool,
    /// Set by `platform_equality` for a local of a platform type compared with a primitive: the local is
    /// read as its wrapper, without the unboxing a read does (the `null` test needs the wrapper).
    pub(crate) keep_platform_wrapper: bool,
    /// Set by `println` for a platform wrapper local given as its value: the read is checked (`checkNotNull`, once per
    /// slot) before it is unboxed (`load_local`). Other reads of the local (a receiver of `+`) are not checked.
    pub(crate) check_platform_load: bool,
    /// The address of the generic Java call an `==` keeps as its wrapper (`platform_equality`), so that the call
    /// is read without its unboxing; only that call, not a receiver or argument of it.
    pub(crate) keep_generic_wrapper: Option<usize>,
    /// The address of a generic Java call of a platform primitive type given to an erased type parameter
    /// (`m.firstKey() to m.lastKey()`): kotlinc passes its `Object` as it is, with no check, unboxing or cast.
    pub(crate) raw_generic_argument: Option<usize>,
    /// The address of a generic Kotlin call of a platform primitive stored in an `Object` local (`val a: Any = id(l.get(0))`):
    /// kotlinc checks its value under the call's text and stores it without unboxing.
    pub(crate) object_store_call: Option<usize>,
    /// Whether the inline call being lowered is such an argument (`library::expand`).
    pub(crate) erased_result: bool,
    /// The class of a nullable value class over a reference that an inline member's generic result is (`Email?` of
    /// `Result<Email>.getOrNull()`): the expansion's cast is `checkcast Email; unbox-impl` null-safely, not a cast to
    /// the underlying value (`library::expand`). Taken by that expansion.
    pub(crate) nullable_value_result: Option<String>,
    /// Whether the inline call being lowered is the value of `println` (`erased_result` there writes no
    /// line again after the expansion: kotlinc has the line already).
    pub(crate) erased_println_result: bool,
    /// Set by an inline call's lambda whose erased result is boxed in the expansion (`reduce`'s accumulator
    /// stored to an `Object` local): the expansion's value is that `Object`, not the lambda's primitive.
    pub(crate) lambda_erased_box: bool,
    /// Whether the value being lowered is part of a condition that kotlinc generates as one (an
    /// elvis's left side), after which an inline call's line is written at once.
    pub(crate) inside_condition: bool,
    /// Whether the inline call lowered next is the initializer of a temporary (a spread array):
    /// kotlinc's `visitVariable` marks the initializer's line before the value is cast to its type.
    pub(crate) initializer_value: bool,
    /// Whether the inline call lowered next is a spread argument of a `SpreadBuilder` (`addSpread(Object)`):
    /// its erased array result is passed as an `Object`, so kotlinc keeps no `checkcast` to the array type
    /// (derived from kotlinc 2.4.21 output: `with(vararg more)` of `Bag(*contents.toTypedArray(), *more)`).
    pub(crate) object_spread: bool,
    /// Whether the next call is the value of a statement (set by the statement, taken by the call).
    pub(crate) statement_call: bool,
    /// The address of the expression statement being lowered, when it is a call (`statement_after`),
    /// so that a Java generic call that is a statement is recognised at its own lowering.
    pub(crate) discarded_java_call: usize,
    /// The Java generic call of a value class of the module that its consumer reads, as `(address, use)`: the
    /// consumer sets it before it lowers the call (row 15u40c3). A call without one is refused.
    pub(crate) java_value_use: Option<(usize, JavaValueUse)>,
    /// The address of the argument of `println` being lowered, so that a `getOrDefault` of a Java map is
    /// checked under its text before it is unboxed (only there; a template reads it unchecked).
    pub(crate) println_call: usize,
    /// The address of a generic call given as the receiver of an extension whose receiver is an erased `Array<out T>`
    /// (`interleave(a, b).toList()`): its erased `Object[]` result is passed as it is, with no array cast.
    pub(crate) erased_array_receiver: usize,
    /// The address of a template's single part being lowered (read without the platform check).
    pub(crate) template_part: usize,
    /// Whether the increment lowered next is a statement (its value is discarded): a postfix `count++`
    /// then loads no value after its store (`increment_property`).
    pub(crate) statement_increment: bool,
    /// Whether the `when` lowered next is a statement, whose value is discarded (kotlinc lowers its branches as
    /// statements: `when { c -> i++; else -> n++ }` in a loop has `iinc` in each branch, no value).
    pub(crate) discarded_when: bool,
    /// Whether the `when` being lowered has a value that is not a non-null `kotlin.Result`: a non-null `Result`
    /// branch of it is boxed by its `box-impl` (`when (k) { 0 -> r; else -> k }` of `Any`; row 15u39c2). `None` outside a
    /// `when` value.
    pub(crate) when_result_type: Option<bool>,
    /// The addresses of the increment branches of a discarded `when` whose branches mix types: their value is
    /// loaded and popped by the branch (not an `iinc` alone), as kotlinc does (`branch`).
    pub(crate) value_popped_bodies: Vec<usize>,
    /// How many inlined lambda bodies the code being lowered is in. An increment there is not an `iinc`: kotlinc
    /// lowers it as an assignment with a temporary (derived from kotlinc output, row 15r44c).
    pub(crate) inline_lambda_depth: usize,
    /// The `var` locals written inside an inlined lambda (not shared): kotlinc stores their zero value before
    /// their initializer (derived from kotlinc output, row 15r44c1). Set from `Local::inline_referenced` by `set_names`.
    pub(crate) defaulted_locals: HashSet<LocalId>,
    /// The `lateinit` locals of the body (row 15u40k), set by `set_names`.
    pub(crate) lateinit_locals: HashSet<LocalId>,
    /// What each `lateinit` local may hold at this point, as `LATE_*` bits; 0 is unreachable. A read keeps the
    /// check unless only `LATE_CONST` is set (`read_lateinit`, row 15u40k).
    pub(crate) lateinit_bits: HashMap<LocalId, u8>,
    /// The stores to `lateinit` locals so far. A statement that stores one, other than an `if`, a block or a
    /// store of one, is refused (`statement`, row 15u40k).
    pub(crate) lateinit_writes: u32,
    /// The `val` locals whose initializer is a call. kotlinc checks a `val` of this kind on an `as` to a non-null type
    /// (`checkNotNull`), but not a constructor's value nor a parameter (derived from kotlinc output, probes `h1`, `h4`).
    /// Set by the local's declaration, the `val`s by `set_names`.
    pub(crate) val_locals: HashSet<LocalId>,
    pub(crate) call_vals: HashSet<LocalId>,
    /// Whether the increment lowered next is the last statement of an inlined lambda whose value is discarded (its
    /// postfix keeps the old value in a temporary, row 15r44c).
    pub(crate) inline_tail_increment: bool,
    /// Whether the lambda of the `inline_tail_increment` increment returns `Unit` (`apply`, `also`). The postfix of an
    /// object's or companion's field at such a tail takes no temporary; at a tail of another result (`run { k++ }`,
    /// `with(this) { k++ }` on an `Int`) it keeps the old value in one, which is discarded (derived from kotlinc output,
    /// probes `o1`, `v3`, `v5` of row 15r44c8b1).
    pub(crate) inline_tail_unit: bool,
    /// Set by an inlined lambda whose value is discarded and that leaves no value (`run { x++ }` as a statement):
    /// the statement then has no value to pop (row 15r44c).
    pub(crate) no_value_expansion: bool,
    /// The `Ref` classes of the `var`s that an inlined lambda touches, which the method's `InnerClasses` lists
    /// (row 15r44c1). Set where the zero value is stored.
    pub(crate) inline_refs: Vec<String>,
    /// The `long` and `double` `var`s that an inlined lambda writes, which kotlinc's `CapturedVarsOptimizationMethodTransformer`
    /// gives a slot after every other local of the method (`maxLocals`), since a wide value has no slot of its own. Each
    /// takes a placeholder slot (`captured_wide_slot`) until `finish` places it.
    pub(crate) captured_wide: Vec<u16>,
    /// The locals that a lambda body takes as captured parameters (by value): an increment of one is
    /// refused, since its write would not reach the enclosing function (row 15r44b).
    pub(crate) captured_parameters: std::collections::HashSet<LocalId>,
    /// Whether the call being lowered is a branch's value of an `if` statement that is a wide inline result
    /// (`use { it.available().toLong() }`): kotlinc boxes it and stores the box, with nothing loaded.
    pub(crate) boxed_branch: bool,
    /// Whether the block lowered next is a `try` part whose value is discarded (its last call is popped).
    pub(crate) discarded_block: bool,
    /// Whether the expression lowered next is an elvis that is a statement (its value is discarded).
    pub(crate) elvis_statement: bool,
    /// Whether the expression lowered next is a cast that is a statement (its value is discarded).
    pub(crate) as_statement: bool,
    /// Whether the safe access lowered next is the left side of an elvis statement.
    pub(crate) safe_discard: bool,
    /// The supertype an elvis of a safe call is coerced to, when it is returned as that supertype: each branch is cast
    /// on its own path (row 15u41e5). Taken by the safe access it is set for; unused, the caller casts the value.
    pub(crate) safe_elvis_cast: Option<String>,
    /// Whether the next safe access is the safe call of an elvis that is the whole initializer of a local
    /// (`val len = b?.let { } ?: 0`); taken by that access, which keeps the gaps of an in-place `let` for it.
    pub(crate) local_elvis: bool,
    /// Whether the call lowered next is a safe inline call (`x?.let { }`) that is a statement.
    pub(crate) safe_statement: bool,
    /// Whether the safe access lowered next is a safe inline call that is a statement, with no elvis.
    pub(crate) safe_drop: bool,
    /// Whether the safe read lowered next is an underlying read of a value class over a chain link (`e?.id?.seq`), whose
    /// receiver link leaves its value raw (`raw_link_out`). Taken by `safe_access_link`.
    pub(crate) raw_chain_consumer: bool,
    /// Whether the safe call lowered next is a call on a primitive value of a safe link (`a?.area()?.toInt()`): the
    /// link before it leaves its primitive raw, and the call tests nothing (the value is not null). Taken by `safe_access_link`.
    pub(crate) primitive_chain_consumer: bool,
    /// Whether the chain link lowered next leaves its value raw, as the underlying read after it takes the primitive.
    pub(crate) raw_link_out: bool,
    /// Whether the call being lowered is the value of a statement, whose value is discarded.
    pub(crate) call_discarded: bool,
    /// Whether the inline call lowered next is the argument of `println` (`println(b?.let { })`), set from `println_call`.
    pub(crate) println_argument_call: bool,
    /// Whether the value lowered next is an inline call that is the argument of `println` (`println(5.let { it + 1L })`).
    pub(crate) println_inline_call: bool,
    /// Whether the value lowered next is the inline call of a destructuring declaration (`val (u, v) = x.run { }`), whose
    /// temporary is declared before the value (`statement_after`, `Statement::Destructuring`).
    pub(crate) destructuring_inline_call: bool,
    /// The key of the receiver in `receiver` (a receiver lambda's own key, or `None` for a method's).
    pub(crate) receiver_key: Option<u32>,
    /// The receivers that a receiver lambda hides, innermost last, with their keys.
    pub(crate) outer_receivers: Vec<(Option<u16>, Option<u32>)>,
    /// The slots of platform-typed locals already checked not null (`check_platform_local`).
    pub(crate) checked_platform_slots: HashSet<i32>,
    /// The receiver type of the member call whose arguments are being pushed, with the address of its
    /// function (`push_argument` reads a type parameter's argument from it).
    pub(crate) argument_receiver: Option<(usize, Type)>,
    /// The parameters of a lambda converted to a Java SAM method, which are platform types though the
    /// front end gives them a non-null type (`check_platform_local`).
    pub(crate) platform_parameters: HashSet<LocalId>,
    /// The value class parameters over a primitive of an inlined comparator selector whose receiver is a `Map.keys`
    /// (platform elements): a read of their property is checked first, `box-impl; checkNotNull` (library.rs
    /// `copy_captured_lambdas`, derived from kotlinc output, fixture `valsel15u43c1`).
    pub(crate) platform_value_locals: HashSet<LocalId>,
    /// Set by an inlined copy's `compare` for the selector it inlines next; consumed by `inline_lambda_body`.
    pub(crate) platform_selector: bool,
    /// The entry parameters of an inlined call over a Java map's `entries` (`HashMap<K, V>.entries`): their entries are
    /// platform values (`MutableEntry<K!, V!>`), so the `key` read of one is checked under the getter's name
    /// (`library::platform_entries_receiver`; derived from kotlinc output, probe `target/probe-15u39e10a2b2aaa`).
    pub(crate) platform_entry_locals: HashSet<LocalId>,
    /// The loop variables of a `for` over a Java map's `entries` (`HashMap`, `LinkedHashMap`, `TreeMap`): their `value`
    /// is a platform `V!`, which a `hashCode()` casts to its wrapper (derived from kotlinc output, fixture
    /// `javahashentry15u39e10a2b2aaaaaaa`: no `<get-value>` check in a `for` loop).
    pub(crate) platform_loop_entries: HashSet<LocalId>,
    /// The platform parameters of a Java SAM lambda over a reference value class (`compare-3l-vTnI(String, String)`):
    /// a read of their property is null-safely boxed and checked first (`Code` arm of `GetProperty`; derived from
    /// kotlinc output, probe `target/probe-15u35g2bcabaab/p1`).
    pub(crate) platform_nullable_value_locals: HashSet<LocalId>,
    /// Set for the lambda of an inline call over a Java map's `entries`; consumed by `inline_lambda_body`.
    pub(crate) platform_entry_selector: bool,
    /// Set while the arguments of a `sortedWith` on a platform element are lowered: the comparator (`compareBy { .. }`)
    /// is expanded with the element as a platform type, so its selector is checked as the `keys` one is
    /// (`library::expand_call`, derived from kotlinc output, row 15u43c1a). Taken by that expansion.
    pub(crate) platform_comparator_argument: bool,
    /// The loop variables of a primitive element of a Java collection (`for (v in arrayList)` over `ArrayList<Int>`),
    /// stored unboxed in a primitive slot; `println` reads them in place (`println`).
    pub(crate) unboxed_loop_locals: HashSet<LocalId>,
    /// The parameters of the method (declared as parameters): a non-null value class cast of one of them is not checked
    /// again (its `checkNotNullParameter` already did), as kotlinc does (derived from kotlinc output, probe `t1`).
    pub(crate) parameter_locals: HashSet<LocalId>,
    /// Set while a destructured `for` element of a `SortedMap` or `NavigableMap` is destructured: its `getValue`
    /// component of a primitive value is a platform wrapper (`destructure_element`, `entry_component_call`).
    pub(crate) platform_entry_values: bool,
    /// The parameters of a lambda that the lambda checks on entry (`checkNotNullParameter`): they are
    /// non-null in the method, so a load of them is not a platform check (`check_platform_local`).
    pub(crate) entry_checked_parameters: HashSet<LocalId>,
    /// The primitive parameters of a function value (a lambda given through a wrapper) that are
    /// `Integer`-like in its method: each load unboxes them (`load_local`).
    pub(crate) boxed_locals: HashSet<LocalId>,
    /// The parameters of a lambda that is a value class over a primitive (`{ it.units * 2 }` for `(Qty) -> Int`): the
    /// method takes the box, and each load unboxes it with `unbox-impl` (`load_local`). The value is the underlying
    /// descriptor (row 15u40e; derived from kotlinc output).
    pub(crate) value_class_locals: HashMap<LocalId, String>,
    /// The `var` locals that a non-inline closure captures: each lives in a `Ref` cell, and its slot
    /// holds the cell (row 15r44g). Set from `Local::shared` by `set_names`.
    pub(crate) shared_locals: HashSet<LocalId>,
    /// The `var` locals (a platform `var` given for a primitive parameter is refused, row 15r35aq16).
    pub(crate) var_locals: HashSet<LocalId>,
    /// The progression locals whose declared type is wider than their initializer's (`val r: IntProgression = 0..n`):
    /// kotlinc iterates them through the initializer's type, which is not lowered yet (row 15r45a2a).
    pub(crate) widened_progressions: HashSet<LocalId>,
    /// The end of the parameter slots of the inlined lambda lowered last, which an expansion that keeps
    /// its parameters' slots keeps too.
    pub(crate) lambda_parameters_end: u16,
    /// Whether the value of the inlined lambda being expanded is discarded.
    pub(crate) lambda_discarded: bool,
    /// Whether the inlined lambda being expanded is the block of an inline `also`, whose value is discarded by the
    /// `also` itself (its last `x++` is a discarded tail, row 15u48baab). Taken by `inline_lambda`.
    pub(crate) lambda_also: bool,
    /// Whether the inlined lambda being expanded is the block of an inline `let` on a callable reference
    /// (`::f.let { }`): its parameter `it` is `KFunction`, and the reference's value is cast to it before the store.
    /// Taken by `inline_lambda_body` (row 15u35g2a).
    pub(crate) lambda_reflect_receiver: bool,
    /// Set when an inlined lambda's value is a `Unit` loaded after a loop, which the caller checks: the value is
    /// discarded by a `pop` only (`buildString { for .. }`), not used (`run { for .. }`, not measured).
    pub(crate) loop_tail_unit: bool,
    /// The slots that a wide (`J`/`D`) primitive result of an inlined library body is stored in. kotlinc
    /// stores such a result boxed, and its boxing is removed afterwards, which widens the slot: every
    /// slot above it moves up by one (see `widen_wide_boxes`).
    pub(crate) wide_boxes: Vec<u16>,
    /// Whether the next inline expansion keeps all its slots (an argument made before a constructor).
    pub(crate) keep_expansion_slots: bool,
    /// Whether the expansion being lowered is the receiver of an `@InlineOnly` body with a lambda,
    /// whose own first line follows it (`library::expand`).
    pub(crate) no_return_line: bool,
    /// Whether the inline call being lowered is the value of a local's assignment (`set_local`).
    pub(crate) stored_expansion: bool,
    /// Whether the initializer being lowered is an inline call of type `Unit` (`val r = run { Unit }`): its first
    /// inlined lambda, read and cleared by `library::inline_lambda_body`, ends with two `nop`s and the `Unit`.
    pub(crate) stored_unit_call: bool,
    /// Whether a stored `Unit` inline call's `Unit` was pushed after its two `nop`s (`library::inline_lambda_body`),
    /// so the expansion writes no line after its value.
    pub(crate) stored_unit_pushed: bool,
    /// Whether the expression being lowered is the value of a local's declaration or assignment: a constant
    /// operand of an unsigned operation there is stored in a temporary by kotlinc (`call_value_member`).
    pub(crate) store_value: bool,
    /// Whether the inline call being lowered is the initializer of a variable (a local's declaration or
    /// a safe access's receiver temporary), whose line kotlinc marks before the value's cast.
    pub(crate) initializer_expansion: bool,
    /// Whether the inline call being lowered is the whole value of a `return` (an expression body or a `return`
    /// statement of a function): its lambda's `return` `nop` stays before the join (`Result.fold`, `describe`).
    pub(crate) returned_expansion: bool,
    /// Whether the inline call lowered next is the whole value of a local's declaration (`val r = with(..) { }`),
    /// not a link of a chain: its receiver temporary's gap is kept (taken by `library::expand`).
    pub(crate) local_initializer: bool,
    /// Whether the value of the local being lowered is a call on an inline call (`apply { }.toString()`): the
    /// first expansion lowered is that receiver, which keeps the gap of a value-used `T`-returning call.
    pub(crate) chain_inline_receiver: bool,
    /// Whether the value being lowered is a Java generic call stored in a local of a platform type
    /// of a primitive wrapper (`val already = ref.get()` with `AtomicReference<Boolean>`): the local
    /// keeps the wrapper, and the value is not unboxed (`expression_value` takes it).
    pub(crate) boxed_store: bool,
    /// Set while the right side of a boxed elvis is lowered (`boxed_platform_elvis`): a `valueOf` there stays boxed.
    pub(crate) boxed_elvis_right: bool,
    /// Set while the right side of an elvis is lowered: a safe access there (`x ?: y?.let { }`) takes no in-place gap
    /// (`safe_access_link`; derived from kotlinc output, fixture `letelvis15s4`).
    pub(crate) elvis_right_access: bool,
    /// Set by `if_value` for a branch that is a block: the block's locals end where its value is computed.
    pub(crate) branch_block: bool,
    /// Set by `if_statement` for a block branch: the block's locals end before the `pop` of its last value.
    pub(crate) if_branch: bool,
    /// Set by `when_expression` for a `when` statement that has an `else` or whose subject is a sealed or enum class
    /// (the `when` is complete without a check on the last branch): its branches' block tails take no null-path `nop`.
    pub(crate) quiet_when: bool,
    /// Set by `when_branch` for a block branch of a `quiet_when`, read by `branch`.
    pub(crate) branch_quiet: bool,
    /// Set by `if_statement` for a postfix increment that is the `else` branch of an `if` statement: kotlinc keeps its
    /// old value (`iload; pop`) instead of discarding it, read by `branch` (derived from kotlinc output, probe `p1`, row 15u41jabba).
    pub(crate) kept_branch_value: bool,
    /// Set by `if_statement` for each branch of an `if` whose value is discarded (no `else`, or a `Unit` `if`): a call that
    /// returns its wrapper is popped without its `intValue`, read by `branch`. An `Int`-typed `if` with `else` keeps the unboxing
    /// (derived from kotlinc output, probe `b1` of row 15u35d2eb: `if (c) it.next() else it.next()` is `intValue; pop`).
    pub(crate) discard_wrapper_branch: bool,
    /// Set by `when_branch` for a discarded `when` branch that is an inline call of a lambda ending in an increment
    /// (`run { x++ }`), read by `branch`: the call is discarded as a statement is, so the lambda's increment is `iinc` alone
    /// and the branch pushes no value (derived from kotlinc output, probe `p6` of row 15r44c5d1). An `if` branch does not set it.
    pub(crate) when_inline_increment: bool,
    /// Set by `when_branch` (`when_inline_increment`) for the then-branch of a `when` compare: the call's line is on the
    /// compare's line, so its expansion writes no `nop` and no line entry (`marked_call_line`). Taken by `expand_call`.
    pub(crate) when_then_increment: bool,
    /// Set by the then-branch's compare in `when` lowering, read by `when_branch`.
    pub(crate) when_then_branch: bool,
    /// Set by `expand_call` from `call_line_marked` and `when_then_increment`, read by `inline_lambda_body`: the call's
    /// line is already marked, so the lambda's `nop` and its `call_line` entry are not written (derived from kotlinc
    /// output, probe `p6`, row 15r44c5d3).
    pub(crate) marked_call_line: bool,
    /// Set by `expression_inner` for the `when` being lowered when its type is `Unit` or it has no `else`: its discarded
    /// branches are popped without the `intValue` of a wrapper result, read by the `None` arm of `when_branch`.
    pub(crate) when_unit_branches: bool,
    /// Set by `statement_after` while it lowers an `if` statement's value as an expression, when its `then` branch is a block:
    /// the block's value is marked again when it follows statements on its own line, read (once) by the `Block` arm of
    /// `expression` (derived from kotlinc output, fixture `discard15u35d2eba`: `if (c) { println("q"); f(x) } else ..` has
    /// `line 4: 13` at `f(x)`; the same block as a `val` initializer is not marked here, a row of its own).
    pub(crate) value_statement_block: bool,
    /// Set by `when_expression` for the `else` branch, or the last check that falls into the end: a bare safe inline
    /// call there keeps its null-path `nop`, as no `goto` follows it (derived from kotlinc output, probe `p1`, row 15u41jabb).
    pub(crate) branch_last: bool,
    /// Set by `branch` for the last statement of a quiet block branch, when that statement is a safe call; taken by
    /// `safe_access_link`, which then writes no null-path `nop` (derived from kotlinc output, probes `e19`, `p2`, `p4`).
    pub(crate) quiet_tail: bool,
    /// Set by `library::expand` for the value of one of its parameters, which `expression` takes.
    pub(crate) direct_inline_value: bool,
    /// The `vararg` array of the value being evaluated keeps its slot (the first argument of an
    /// `@InlineOnly` function).
    pub(crate) keep_vararg_array: bool,
    /// Set by `argument` for a `vararg` argument of a call, read by `vararg_array`: the array is cast to its erasure,
    /// `Object[]`, when its elements are arrays and the parameter's element is generic.
    pub(crate) vararg_argument: bool,
    /// The marker suffix of each lambda inlined so far, by the lambda's address.
    pub(crate) lambda_markers: HashMap<usize, String>,
    /// The slot of each library-inlined lambda's marker by the lambda's address, from its first copy.
    pub(crate) lambda_marker_slots: HashMap<usize, u16>,
    /// The name base (`main$lambda$1`) of each library-inlined lambda so far, by the lambda's address: a lambda the
    /// body calls twice (`minByOrNull`'s selector) takes one number, as kotlinc numbers the lambdas of the source.
    pub(crate) lambda_bases: HashMap<usize, String>,
    /// The lambdas of a user inline function's parameter that a library inline call takes by name (`xs.map(f)`),
    /// by the lambda's address: the marker of the user call that gave the lambda (numbered when it is inlined)
    /// and the user function's name, which the marker is named after.
    pub(crate) by_name_lambdas: HashMap<usize, (PendingMarker, String)>,
    /// The addresses in `lambda_markers` of the lambdas made from callable references, which live
    /// only as long as their call's expansion: another reference made later may take the address.
    pub(crate) reference_markers: Vec<usize>,
    /// Set by `library::expand` for a value argument of an `@InlineOnly` call, which an expansion takes.
    pub(crate) inline_only_argument: bool,
    /// How many calls' receivers and arguments enclose the expression being lowered.
    pub(crate) call_nesting: u32,
    /// The index of the optional `nop` that ends the last `@InlineOnly` expansion with a lambda.
    pub(crate) expansion_end_nop: Option<usize>,
    /// The end label of an elvis whose left value is the elvis being lowered.
    pub(crate) elvis_end: Option<usize>,
    /// The descriptors of the values that an enclosing operation has pushed and not yet consumed, bottom
    /// first: an inline lambda call under them spills them while its body runs, as kotlinc does.
    pub(crate) operands: Vec<String>,
    /// The descriptors of the receiver and of the arguments that a call has pushed and not yet consumed, bottom
    /// first, for a `break` or `continue` inside one of them: it pops them down to its loop's depth first (derived
    /// from kotlinc output, sweep `d12`: `out.add(x ?: continue)` is `aload_1; aload 4; dup; ifnonnull; pop; pop;
    /// goto`, the second `pop` is the receiver). Unlike `operands`, it is read only by the jump.
    pub(crate) jump_stack: Vec<String>,
    /// The `jump_stack` depth when each loop began, by its key.
    pub(crate) loop_jump_base: HashMap<u32, usize>,
    /// Whether an operator has its left operand on the stack while its right operand is lowered (the
    /// `Long` operators, which do not push `operands`); it keeps a call's line from moving before its
    /// first constant argument (`line_before_non_load`).
    pub(crate) left_pushed: bool,
    /// The source line of the operator or constructor whose operand is being lowered with nothing pushed yet
    /// (an `Int` operator's left operand, a constructor's arguments after `new; dup`). An inline call on that
    /// line writes no `nop` of its own (`library.rs`: `expand_call`).
    pub(crate) operand_line: Option<u32>,
    /// The labels of line entries that an inline call on `operand_line` writes again at the same position
    /// (`s.substring(1).toInt() + 1`): kotlinc keeps both, so `drop_duplicate_lines` does not drop them.
    pub(crate) kept_line_labels: HashSet<usize>,
    /// The labels of line entries that an `@InlineOnly` call's end wrote (`raw_line` of its return): the entry at
    /// the end of the code is kept when a value is stored after it, as kotlinc's `markLineNumberAfterInlineIfNeeded`
    /// writes the line again at the next instruction (`letalso15u46bcaab`, `a`: `line 2: 8` at the `lstore`).
    pub(crate) inline_end_lines: HashSet<usize>,
    /// The labels of line entries in dead code that kotlinc keeps at offset 0 (its `goto` after a `return` in a
    /// discarded safe inline lambda, `early` of fixture `discardlet15u43j1`); `eliminate_dead_code` keeps them.
    pub(crate) unvisited_lines: HashSet<usize>,
    /// The line of the statement after the one being lowered, if it is an expression on a line (`None` for the last
    /// statement of a block, and inside a statement that is not in a block).
    pub(crate) next_statement_line: Option<u32>,
    /// Whether the next lambda call is the last expression of an inline body, which its value ends with.
    pub(crate) lambda_tail: bool,
    /// The number of `return`s lowered so far, which tells whether a lambda body returns.
    pub(crate) returns: usize,
    /// Whether the last library expansion was of an `@InlineOnly` function, whose value ends with a `nop`
    /// that a `return` of the value drops.
    pub expansion_inline_only: bool,
    /// Instruction index of a trailing `@InlineOnly` expansion `nop`, elided if immediately
    /// followed by `goto` (moving its line number onto the `goto`, matching kotlinc).
    pub trailing_inline_only_nop: Option<usize>,
    /// Whether the last inlined `@InlineOnly` lambda's value was an inline call, so that its
    /// `return` marked its line again (on a `nop`).
    pub lambda_return_line: bool,
    /// Whether that `nop` is the lambda's own, in its scope, so the expansion adds none after it.
    pub lambda_value_nop: bool,
    /// Whether the last inline expansion has a jump, which kotlinc writes its own line for.
    pub last_expansion_jumps: bool,
    /// Whether the code is the body of a lambda, whose lambdas are named after it (`main$lambda$0$0`).
    pub is_lambda: bool,
    /// Whether the code is the `invokeSuspend` body of a suspend lambda's state machine (`suspend.rs:general_body`):
    /// a call of a suspend member takes the state machine as its continuation, and returns `Object`, which
    /// `suspend/transform.rs` turns into the suspension point.
    pub suspend_state: bool,
    /// The first slot that is free: locals and temporaries are allocated from it, and a scope frees
    /// the slots of its locals when it ends.
    next_slot: u16,
    /// The end of the parameters' slots, which are used whether or not the body reads them.
    parameter_end: u16,
    /// The slots that a spill of an inlined lambda keeps occupied (see `reserve_spilled`).
    pub(crate) reserved: Vec<u16>,
    /// The slots of locals that a freed temporary lies below (see `hole_local`).
    pub(crate) holes: Vec<u16>,
    /// The gap slots reserved for an inlined `let`-like receiver (`reserve_gap`): `finish` drops each one that no
    /// instruction or table entry of the method uses.
    pub(crate) unused_gaps: Vec<u16>,
    /// The gap of an inlined `let`-like receiver that is a call with a vararg argument (`with(listOf("a", "bb")) { }`):
    /// the receiver's first vararg array takes it, as kotlinc's array temporary does (`vararg_array`).
    pub(crate) vararg_gap: Option<u16>,
    /// Variables whose scope has ended, in the order their scopes ended (the table's order).
    closed: Vec<LocalVariableNode>,
    /// The end index in `closed` of each scope that closed variables (the variables of one scope are written together).
    closed_batches: Vec<usize>,
    /// Variables whose scope is open, in declaration order.
    pub(crate) open: Vec<LocalVariableNode>,
    /// The parameters, which the table lists last.
    parameters: Vec<LocalVariableNode>,
    /// The continue and break labels of each loop, by its key.
    loops: HashMap<u32, (usize, usize)>,
    /// The class of an instance method, whose own fields are read directly.
    pub(crate) this_class: Option<String>,
    /// The slot that holds the `this` of `this_class`: slot 0 in an instance method, the captured
    /// `this` in a lambda that captures it.
    pub(crate) this_slot: Option<u16>,
    /// The `this` of a value class member: the slot of its first parameter and the underlying descriptor
    /// (`this.raw` is the value itself, derived from kotlinc output: `lload_0` in `Cents.plus-Xx5qc34`).
    pub(crate) value_this: Option<(u16, String)>,
    /// The name a lambda of a value class member takes its method's name from: the member's JVM name with `-`
    /// as `_` (`scaled_impl$lambda$0` for `scaled-impl`, `add_Xx5qc34$lambda$0` for `add-Xx5qc34`; derived from
    /// kotlinc output, probes `target/probe-15u39e7/p3`, `p4`). `None` outside a value class member. A suspend
    /// lambda's body names them after `invokeSuspend` (`$this$invokeSuspend$lambda$0`, `suspend.rs:general_body`).
    pub(crate) value_member_lambda_base: Option<String>,
    /// The class that the lambda methods of this code are methods of, when it is not the file facade: the state
    /// machine of a suspend lambda, whose lambdas are its own private static methods (`invokeSuspend$lambda$0`, derived
    /// from kotlinc output, pending `tests/pending/seqlam15h254e2`). `None` is the code's owner.
    pub(crate) lambda_owner: Option<String>,
    /// In a member of an anonymous object, the `this$0` field that holds the enclosing class's
    /// `this`: the enclosing class, the field's name and its descriptor.
    pub(crate) outer_field: Option<(String, String, String)>,
    /// The `this$0` fields that lead from `this_class` to each enclosing class (row 15u20d).
    pub(crate) outer_chain: Vec<(String, String, String)>,
    /// Whether `this` is the enclosing class's, taken by a lambda that is a method of an anonymous
    /// object: its properties are read through their getters.
    pub(crate) foreign_this: bool,
    /// The line of the last type operator that kotlinc's `TypeOperatorLowering` lowered (a platform
    /// value's not-null check, an `Any` member called on another type): its builder keeps that
    /// position, which the not-null check of an enclosing value then takes.
    pub(crate) type_op_line: Option<u32>,
    /// In a member of an anonymous object, the captured locals, read from its fields: the field's
    /// name and descriptor.
    pub(crate) captured_fields: HashMap<LocalId, (String, String)>,
    /// The declared types of the captured locals of an anonymous object, by id: a shared local's
    /// `ObjectRef` cell is read as its declared type (row 15r44g3).
    pub(crate) captured_types: HashMap<LocalId, Type>,
    /// The parameter slots of the captured locals of a local class's constructor, by their function ids, with
    /// their descriptors: a superclass call reads them there, as the constructor's parameters take the ids
    /// `0..` too (`index_id`), which collide with a captured local's id (row 15h258b).
    pub(crate) captured_slots: HashMap<LocalId, (u16, String)>,
    /// The name of the function whose extension receiver this is (`$this_name` for a capture).
    pub(crate) receiver_name: Option<String>,
    /// In a member of an anonymous object, the extension receivers it reads from fields, by key.
    pub(crate) receiver_fields: HashMap<u32, (String, String)>,
    /// The captured extension receivers of an anonymous object's member that an inlined lambda reads, by key,
    /// hoisted into a local of the expansion (`aload_0; getfield $this_wrap; astore_3`) with the slot and descriptor.
    pub(crate) receiver_hoists: HashMap<u32, (u16, String)>,
    /// The enclosing class's `this` (read from `this$0`) that an inlined lambda reads, hoisted into a local of
    /// the expansion before the lambda's receiver: the class, the slot and the descriptor (row 15u42a3).
    pub(crate) outer_hoist: Option<(String, u16, String)>,
    /// The extension receivers of the lambdas being inlined, by the lambda's key, with the slot that
    /// holds each one in the expansion.
    pub(crate) inline_receivers: HashMap<u32, (u16, String)>,
    /// The keys of the extension receivers of the user inline functions being expanded whose receiver is a
    /// type parameter (`fun <T> T.f()`): their copy's receiver local is declared with the caller's class, not
    /// the erasure kotlinc uses, so a receiver lambda called in their body is refused (row 15u21a4).
    pub(crate) generic_inline_receivers: HashSet<u32>,
    /// The descriptor of a receiver that is already on the stack, read by the next `STACKED` load.
    pub(crate) stacked: Option<String>,
    /// The descriptor of the value that the call being lowered is expected to have, for an inlined
    /// library call whose lambda result stays unboxed.
    pub(crate) call_result: Option<String>,
    /// The address of a `when` branch body whose `when` has an `Object` result: an inlined call there is read as
    /// `Object`, so it is not cast to its own type (`'s' -> raw.ifEmpty { null }` of an `Any?` `when`, fixture
    /// 15u43m1; derived from kotlinc output, no `checkcast String` after the inlined body).
    pub(crate) object_branch: usize,
    /// The exception handlers of the method, in the order they were added.
    pub(crate) handlers: Vec<TryCatchNode>,
    /// Whether the code being lowered is the body of a reference to a function, which an inline
    /// expansion inside it does not end with a `nop`.
    pub(crate) in_reference: bool,
    /// Whether the lambda being lowered implements a SAM whose method returns `kotlin.Result` (mangled, `h-IoAF18A`):
    /// its method returns the underlying value, which is not boxed (derived from kotlinc output, probe `p9`).
    pub(crate) sam_mangled_result: bool,
    /// Whether the code being lowered is the body of a public inline function, whose reference classes
    /// are public, so that a call site in another class can use them.
    pub(crate) public_inline: bool,
    /// Whether the code being lowered is the method of an inline function itself (not an expansion of one): its
    /// copies of a `finally` block are wrapped in `InlineMarker.finallyStart(1)` and `finallyEnd(1)`
    /// (`println.rs:finally_marker`).
    pub(crate) inline_method: bool,
    /// The open scope that the variables split around the copies of the `finally` blocks of a return start from,
    /// when the return leaves an expansion (`println.rs:unwind_finally`); `None` otherwise.
    pub(crate) copy_split_base: Option<usize>,
    /// Whether the code has a `reifiedOperationMarker` of a class literal or an operation of an inline
    /// call, and whether it has one of the enum operation (5), which needs the class reified in a static
    /// initializer.
    pub(crate) reified_marker: bool,
    /// The number of the file's committed inline ranges when the outermost source expansion began
    /// (`BodyLines::with_committed`).
    pub(crate) outer_ranges_start: usize,
    /// The number of the file's inline ranges when the method's first library expansion was mapped:
    /// kotlinc maps each method's lines with a source mapper of its own, so the first range of a
    /// source that a later expansion of the method can reuse is the method's first.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/FunctionCodegen.kt:doGenerate
    pub(crate) smap_start: Option<usize>,
    /// The null exit of the safe-call chain whose next link is being lowered (`a?.b` of `a?.b?.c`).
    pub(crate) chain_null: Option<usize>,
    /// The links of a safe-call chain keep their receivers in temporaries (`astore t; aload t;
    /// ifnull; aload t`), as one link of the chain cannot be folded into `dup`s.
    pub(crate) chain_temps: bool,
    /// The inlined lambdas whose body is being lowered, innermost last: the lambda's key, which a
    /// `return@label` to it names, the label after its value where such a return jumps with its
    /// value, the value's descriptor, and whether a return jumped there.
    /// The inlined lambdas being lowered: the key of each, its end label, its result descriptor, whether a
    /// `return@label` of it was lowered, and the `try_frames` depth when its body began (row 15u22f1).
    pub(crate) lambda_returns: Vec<(u32, usize, String, bool, usize)>,
    /// The `try`s (with a `catch` or a `finally`) that the code being lowered is in, innermost last, outside
    /// the copies of their `finally` blocks. A jump out of one with a `finally` copies it before the jump
    /// (`unwind_finally`, row 15u22f).
    pub(crate) try_frames: Vec<TryFrame<'a>>,
    /// The gaps of each `try` in `try_frames` by its id: the `finally` copies and the jumps that end
    /// with them (kotlinc's `TryInfo.gaps`), which its exception ranges leave out.
    pub(crate) try_gaps: HashMap<u32, Vec<(usize, usize)>>,
    /// The number of `try`s that were started, which gives each one its id.
    try_seq: u32,
    /// The `try_frames` depth at each loop, by key: a jump to the loop unwinds the `try`s above it.
    loop_depth: HashMap<u32, usize>,
    /// The gaps of the `finally` copies in each local variable's scope, by its slot and start label:
    /// kotlinc splits the variable's range around the copy (`splitLocalVariableRangesByFinallyBlocks`).
    local_gaps: HashMap<(i32, usize), Vec<(usize, usize)>>,
    /// The locals of the library bodies inlined now that are in scope, with the `try` count when each one
    /// started: a copy of a `finally` splits those declared after its `try` began (`split_library_locals_at_copy`).
    library_open: Vec<(u32, LocalVariableNode)>,
    /// The labels of the line entries that are not written: a `return` out of an inlined body after copies
    /// marks its line for the passes, as kotlinc does, and kotlinc writes no entry (row 15u22f1).
    hidden_lines: Vec<usize>,
    /// Where the locals of a return's copies split inside an inlined body, when the value is stored before the
    /// copies: kotlinc's split starts at the store, not after it (`copy_locals_from`, row 15u22f1).
    copy_local_start: Option<usize>,
    /// The number of `try` bodies (with a `catch`) that the code being lowered is in.
    pub(crate) try_bodies: u32,
    /// The safe-call chain whose last link is being lowered started with an inline call's value.
    pub(crate) chain_from_inline: bool,
    /// The library expansion being lowered is the value of an erased parameter of another
    /// expansion (`Object`), which takes its erased result without a cast.
    pub(crate) erased_inline_argument: bool,
    /// The next link of a safe-call chain asks the link that is its receiver for its temporary,
    /// which that link takes once its own receiver is tested, before its access.
    pub(crate) link_temp_request: bool,
    /// The primitive value that the access of a safe call is compared with (`a?.f() == true`).
    pub(crate) safe_compare: Option<(Expr<'a>, u32)>,
    /// The bodies of inlined lambdas, innermost first: their start and end labels and the first
    /// slot of their own locals, which `finish` numbers in the order they are first used.
    pub(crate) renumber_regions: Vec<(usize, usize, u16)>,
    pub(crate) link_temp_granted: Option<u16>,
    pub(crate) reified_enum: bool,
    /// How many references with a class the body being lowered has made, in order: the ordinal of the
    /// next one, which names it in the body of a public inline function (`Module::inline_reference`).
    pub(crate) reference_ordinal: u32,
    /// The wrapper methods of function values made in this method so far: each takes a lambda ordinal, which
    /// the lambdas after it count on from (`lambda.rs:lambda_with`).
    pub(crate) function_value_wrappers: u32,
    /// Whether the safe access being lowered fuses with its elvis: its value is never null, so it
    /// needs no temporary of its own (`IfNullExpressionsFusionLowering`).
    pub(crate) safe_fused: bool,
    /// Whether the safe access being lowered calls an inline function (`p?.pick(..)`), whose
    /// receiver is a local read in place: no temporary is kept for it (`safe_access_link`).
    pub(crate) safe_inline_access: bool,
    /// Whether the safe call being lowered is an inline `let` without an elvis whose block returns from the function
    /// (`memo[n]?.let { return it }`): its receiver is kept in a temporary when a branch precedes it (`safe_access_link`).
    pub(crate) safe_let_return: bool,
    /// Whether the access lowered next reads the stacked receiver of a safe call whose receiver is an inline call
    /// (`xs.maxByOrNull { }?.let { }`): the `let`'s receiver is then the inline call's result, which keeps its gap.
    pub(crate) stacked_inline_receiver: bool,
    /// Whether the safe access being lowered is `String.plus` (`p?.plus("a")`), which starts with a
    /// `StringBuilder` and not with a load of its receiver.
    pub(crate) safe_builder_access: bool,
    /// The temporary of a `String.plus` access whose builder is made before the temporary is read: the
    /// slot and descriptor, loaded by the `STACKED` read of the access's first part.
    pub(crate) stacked_temp: Option<(u16, String)>,
    /// The receiver link of a `String.plus` whose temporary stays: its own receiver is a local tested and read again.
    pub(crate) chain_builder: bool,
}

/// The local that stands for a receiver already on the stack, in a safe call.
pub(crate) const STACKED: LocalId = LocalId::MAX;

thread_local! {
    /// Set while the access of a safe-call link whose receiver link reads a local (`header?.toLongOrNull()`
    /// in `header?.toLongOrNull()?.let { }`) is lowered; read by `expand_call` for the `let`'s frame.
    pub(crate) static STACKED_LOCAL_LINK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The methods (`method_key`) with a `print`/`println` of a local, which leaves an orphan in-place
    /// end marker, and the methods with an inline call kept in place (`note_inplace_used`), of this pass.
    static ORPHAN_PRINT_METHODS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static INPLACE_METHODS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// The methods of the module whose inline calls are stored, kept from a pass that found them
    /// (`block_inplace`); the module is lowered again with them.
    static INPLACE_BLOCKED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// The locals of an inlined lambda's body, numbered in the order the body first uses them: kotlinc
/// inlines the lambda's own method through a `LocalVariablesSorter`, which gives each local of the
/// method a new slot when it first meets it. A body whose locals are used outside it (a slot kept
/// across it) keeps its numbers.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
/// The first placeholder slot of a wide captured `var` (`Code::captured_wide_slot`); the method's slots stay below it.
/// The most slots a method holds: `max_locals` is a `u2` (JVMS 4.11).
const MAX_SLOTS: u32 = 65_535;

const CAPTURED_WIDE_BASE: u16 = 0xFE00;

/// The most wide captured `var`s one method holds: the placeholder range of `is_captured_wide_slot`. Past it the
/// placeholders would not be recognized, so the method is refused (rmt reason, row 15r44c7e2a).
const CAPTURED_WIDE_LIMIT: usize = 0x100;

/// The flag of an `inner_spills` offset of a value that `expand` spilled into a slot it reserved.
pub(crate) const EXPAND_SPILL: u16 = 0x8000;

/// A `try` that the code being lowered is in: its id, its `finally` block (copied before a jump out of
/// it) and the number of open locals when it began.
#[derive(Clone)]
pub(crate) struct TryFrame<'a> {
    id: u32,
    finally: Option<Expr<'a>>,
    /// The `finally` of a library body's `try` (`use`), as its own bytecode with the caller's slots, copied
    /// before a jump out of it (row 15h243b1). `Err` when the bytecode cannot be copied: the copy is refused.
    library_finally: Option<Result<Vec<Insn>, String>>,
    open_base: usize,
}

/// The state that a scope restores when it closes.
#[derive(Clone, Copy)]
pub struct Scope {
    open: usize,
    slot: u16,
}

thread_local! {
    /// The upper bounds of the type parameters of the module being lowered, by id. A type parameter
    /// is erased to its first bound (`Object` for `Any` or none). Set by `set_type_param_bounds`.
    static TYPE_PARAM_BOUNDS: RefCell<Vec<Vec<Type>>> = const { RefCell::new(Vec::new()) };
    /// Whether each type parameter of the module, by id, is `reified`. Set by `set_type_param_bounds`.
    static TYPE_PARAM_REIFIED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// The number of type parameters of each class of the module, by internal name.
    static CLASS_TYPE_PARAMS: RefCell<HashMap<String, u32>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// The module's value classes, by internal name, with the descriptor of their underlying value.
    /// Set by `set_value_classes`; a non-null value of such a class is that descriptor.
    static VALUE_CLASSES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static OBJECT_CLASSES: RefCell<HashMap<String, (String, String)>> = RefCell::new(HashMap::new());
    /// The module's value classes whose underlying value is declared non-null (`val raw: String`).
    static NON_NULL_UNDERLYING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

thread_local! {
    /// The own type parameter ids of each class the check loaded, by internal name. Set by `set_class_type_param_ids`.
    static CLASS_TYPE_PARAM_IDS: RefCell<HashMap<String, Vec<kt_front::types::TypeParamId>>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// The metadata id of the first own type parameter of the class being lowered: the type parameters of its
    /// enclosing classes come first, also for a nested class that is not inner (`Check.Ok`'s `T` is `TP#1` after
    /// `Check`'s `T`). A `TypeParamRef::Class` index is written relative to this base.
    static METADATA_TYPE_PARAM_BASE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// Restores the metadata id base saved by `enter_metadata_type_param_base` when dropped.
pub struct MetadataTypeParamBase(i32);

impl Drop for MetadataTypeParamBase {
    fn drop(&mut self) {
        METADATA_TYPE_PARAM_BASE.with(|cell| cell.set(self.0));
    }
}

thread_local! {
    /// Mangled module name suffix for `internal` class members (`http4k_core` or `main`).
    static MODULE_SUFFIX: std::cell::RefCell<String> = std::cell::RefCell::new("main".to_owned());
}

thread_local! {
    /// The part class of each multifile file, by file index (`Util__MainKt`), for the private
    /// top-level functions of the parts.
    static MULTIFILE_PARTS: std::cell::RefCell<std::collections::HashMap<usize, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// The internal names of the part classes of the module (`p/q/Util__MainKt`).
    static MULTIFILE_PART_CLASSES: std::cell::RefCell<std::collections::HashSet<String>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

/// Resolves the value of a `const val` that an initializer reads, if it is already known.
pub type ConstLookup<'l> = &'l dyn Fn(&kt_front::symbols::PropertySymbol<'_>) -> Option<Constant>;

/// The kind a `compareTo` of two primitives compares as: `I` (`Intrinsics.compare(II)I`), `J`
/// (`Intrinsics.compare(JJ)I`), `F` (`Float.compare(FF)I`) or `D` (`Double.compare(DD)I`). `Short`, `Byte` and
/// `Char` are `int`s; a `Char` is compared with a `Char` only.
/// A numeric constant of a comparison: an `Int` or `Long` by its value, or a `Float` or `Double`.
#[derive(Clone, Copy)]
enum ConstantNumber {
    Integral(i64),
    Floating(f64),
}

/// What a `lateinit` local may hold: `null` (its declaration, or a `null` store), a non-null constant (a `String`
/// or `Int` literal), or any other value (row 15u40k).
pub(crate) const LATE_NULL: u8 = 1;

pub(crate) const LATE_CONST: u8 = 2;

pub(crate) const LATE_OTHER: u8 = 4;

/// The flow of the `lateinit` locals across the two branches of an `if`: the state before them, and the state
/// after the `then` branch (row 15u40k).
pub(crate) struct LateinitSplit {
    start: HashMap<LocalId, u8>,
    then: Option<HashMap<LocalId, u8>>,
}

/// The value that a call pushes for a parameter it leaves to its default: `0` for a primitive
/// that is an `int` on the JVM, and `null` for a reference.
/// A platform value's not-null check at a return: kotlinc's `irLetS` takes a temporary for the value
/// before computing it, and `TypeOperatorLowering`'s builder keeps the position of the last type
/// operator lowered inside the value, which the check and its temporary take. The temporary is left
/// out (`dup`) unless that position is another line than the last one, which is then marked between
/// the store and the load.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:transform
pub(crate) struct PlatformCheck {
    slot: u16,
    outer: Option<u32>,
    inner: Option<u32>,
}

const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";

/// The marker that a synthetic constructor with defaults takes last.
const MARKER_DESCRIPTOR: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";

const UNIT_OBJECT: &str = "Lkotlin/Unit;";

/// The pseudo-opcode of an optional `nop` (`Code::optional_nop`); none is left after `finish`.
pub const OPTIONAL_NOP: i32 = -2;

/// The pseudo-opcode of an `instanceof` that is statically true (a primitive's box whose wrapper is a
/// subtype of the target, `i as? Number` of a local). kotlinc's boxing pass writes it as `iconst_1`, after
/// its constant condition pass, so the test is no constant to that pass: `finish` writes `iconst_1` after
/// `constant_condition::fold_constant_conditions` (`constant_condition::write_instanceof_true`).
pub const INSTANCEOF_TRUE: i32 = -3;

/// `try`/`catch`/`finally`, as kotlinc compiles it. A `nop` at the start holds the line of the `try`.
/// The body's value goes to a temporary, then the `finally` block is copied after it, and `goto`s
/// the end. Each handler stores its exception in a local, then its value in the same temporary, and
/// the `finally` block is copied after it too. With a `finally`, a catch-all handler copies it, then
/// rethrows. The end loads the temporary.
/// The parts of a `try` expression: its body, handlers and `finally` block, its value type and line.
struct TryParts<'r, 'a> {
    body: &'r Expr<'a>,
    catches: &'r [kt_front::fir::Catch<'a>],
    finally: Option<&'r Expr<'a>>,
    result: &'r str,
    line: u32,
    copy_line: bool,
    /// Whether the `try` has type `Nothing` (its value is `V`, but kotlinc still takes a slot for it).
    nothing: bool,
    /// The descriptor of a statement `try` whose type is not `Unit` nor `Nothing` (the common supertype
    /// of its parts, `Any` for an `Int` body and a `Unit` catch): kotlinc takes a temporary for its value.
    statement_value: Option<String>,
}

/// The cases of a `String` switch: each constant with the index of its branch.
type StringCases = Vec<(String, usize)>;

/// One `is` or `!is` condition on the subject temporary: the class checked, and whether negated.
/// A condition of a `when` over a class value: a type check, or an equality with an object.
enum InstanceCheck<'r, 'a> {
    /// `is C` (or `!is C` when negated).
    Type(String, bool),
    /// `is T` of a type parameter (or `!is T`): a reified `T` is its marker or class, as `instance_test` writes it.
    Param(Type, bool),
    /// `== obj` (or `!=` when negated): `Intrinsics.areEqual` with the object.
    Equals(&'r Expr<'a>, bool),
}

/// The target of an `is`, `as` or `as?` on a reified type parameter.
enum ReifiedOperand {
    /// The function is compiled on its own: kotlinc's marker names the parameter, and the check is of
    /// `Object` until the function is inlined.
    Marker(String),
    /// The function is inlined with this type argument: the check is of its class.
    Bound(Type),
}

/// The progression of a `for` loop that kotlinc lowers to a counted loop (`ForLoopsLowering`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ForLoopsLowering.kt:ForLoopsLowering
struct Progression<'e, 'a> {
    kind: Kind,
    /// The descriptor of the elements: `I`, `J` or `C`.
    elem: &'static str,
    /// The first element; `None` is `0` (`array.indices`, `list.indices`).
    first: Option<&'e Expr<'a>>,
    last: Bound<'e, 'a>,
    /// The progression value that a `Kind::Value` loop reads, and `last` is the iterable itself.
    value: Option<ValueSource<'e, 'a>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// `first..last`: the last element is included.
    Up,
    /// `first until last`: the last element is excluded.
    Until,
    /// `first downTo last`.
    Down,
    /// `first..last step c`, with a constant `c` from 1 to 127 (an `iinc`). A negative `c` is a
    /// `downTo` progression with a `step`.
    Step(i32),
    /// A progression value, read through `getFirst`, `getLast` (and `getStep`, unless `range`: an
    /// `IntRange` has step 1 and increases).
    Value { range: bool },
    /// A last-inclusive progression with step -1 and a constant last that cannot overflow: `(a..b).reversed()`,
    /// `s.indices.reversed()`, `b downTo a step 1`. The payload is the constant last (`Int.MIN_VALUE` too).
    Reversed(i32),
    /// `(a..b step c).reversed()` on `Int` with a positive constant `c`: the counter starts at
    /// `getProgressionLastElement(a, b, c)` and steps by `-c`. `first` is `b`, `last` is `a` (a constant, or a
    /// local read in place by `reversed_step_loop`). Derived from kotlinc output (`(0..n step 2).reversed()`).
    ReversedStep(i32),
    /// `a..b step 1` with a constant `b` that cannot overflow (`0..4 step 1`): kotlinc keeps the last-inclusive
    /// header of `..` (no `until` conversion), an if-guarded do-while that steps the counter by +1 before the
    /// body. The payload is the constant last (not `Int.MAX_VALUE`, which can overflow).
    Inclusive(i32),
    /// `(a downTo b step c).reversed()` with a positive constant `c`, `a` and `b` read in place (`Int`, `Char`, `Long`): the
    /// counter starts at `getProgressionLastElement(a, b, -c)`, the step is `c` in a temporary, and the loop ascends to `a`
    /// (`reversed_down_step_loop`). The payload is `c`. Derived from kotlinc output (probes k1, k2, k3, k5). `first` is `b`, `last` is `a`.
    ReversedDownStep(i32),
    /// `a..b step s` on `Int` with a constant `a` and a local `b`, and a non-constant `s` (kotlinc's `StepHandler`, probe t1):
    /// the step is checked, then the loop is the loop-variable form. The step is the `ValueSource::StepBy` payload.
    StepBy,
}

/// Where a progression value comes from: a `val` local (read in place), or `reversed()` of an
/// `until` progression, which kotlinc stores in a temporary.
#[derive(Clone, Copy)]
enum ValueSource<'e, 'a> {
    Local(LocalId),
    Reversed(&'e Expr<'a>),
    /// A `val` of `IntProgression` initialized by an `IntRange` (`val r: IntProgression = 0..n`): kotlinc
    /// copies `checkcast IntRange` of the local to a temporary, and the loop reads that.
    Widened(LocalId),
    /// `0 until n step c` (`RangesKt.step(until, c)`, stored in a temporary): the `until` expression and the step.
    /// Derived from kotlinc output (`0 until n step 2`, `(0 until n) step 2`).
    Stepped(&'e Expr<'a>, i32),
    /// `0 until n step k` with a non-constant `Int` step `k`: `RangesKt.step(until, k)` with the step expression
    /// (probe s1: `iload_1; invokestatic RangesKt.step`, the same form as the constant step). Derived from kotlinc output.
    SteppedBy(&'e Expr<'a>, &'e Expr<'a>),
    /// The non-constant step of a `Kind::StepBy` progression.
    StepBy(&'e Expr<'a>),
    /// `a..b step c` or `a downTo b step c` with a constant `c` below 1 (`0..n step 0`, `5 downTo 0 step -1`): kotlinc's
    /// `StepHandler` throws `IllegalArgumentException("Step must be positive, was: $c.")` as the loop's first statement,
    /// so the loop is the throw (`progression_loop`). The payload is `c`.
    StepBelowOne(i64),
    /// A call whose `IntRange` value is stored in a temporary before the loop (`for (i in f())`, probe v6).
    Computed(&'e Expr<'a>),
}

enum Bound<'e, 'a> {
    Expr(&'e Expr<'a>),
    /// A bound that is not a local or a constant, stored in a temporary before the counter is set (kotlinc's
    /// `lastVariableIfCanCacheLast` for a reversed or descending progression). Derived from kotlinc output
    /// (`(g()..n).reversed()`, `n downTo g() step 2`, `n downTo n - 5 step 2`).
    Early(&'e Expr<'a>),
    /// `receiver.indices`: the `size` of a collection, an array's `arraylength`, or a `String`'s `length`.
    Size {
        receiver: &'e Expr<'a>,
        sized: Sized,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Sized {
    Array,
    Collection,
    /// A `String` receiver, read through `CharSequence.length`.
    Chars,
}

/// The (declared, initializer) descriptors of a progression local whose declared type is a supertype of its
/// initializer's range (`val r: IntProgression = 0..n`).
const WIDENED_PROGRESSIONS: [(&str, &str); 3] = [
    ("Lkotlin/ranges/IntProgression;", "Lkotlin/ranges/IntRange;"),
    (
        "Lkotlin/ranges/LongProgression;",
        "Lkotlin/ranges/LongRange;",
    ),
    (
        "Lkotlin/ranges/CharProgression;",
        "Lkotlin/ranges/CharRange;",
    ),
];

/// How a loop's bound is read: a constant folded into the test, a slot that holds it, or a captured `val` that is a
/// field of the class (read in the test at each iteration, as kotlinc reads it; row 15u35f2h1).
enum Operand {
    Const(i32),
    Slot(u16),
    Captured(LocalId),
}

/// The character sequence a `for` loop indexes: a `String` caches its length, a `CharSequence` reads
/// `length()` at each test, and a `StringBuilder` is read as a `CharSequence` (a `checkcast` at each use).
#[derive(Clone, Copy, PartialEq)]
enum CharSeq {
    String,
    Sequence,
    Builder,
}

/// `if`'s condition, its then-branch and its line.
type TailIf<'r, 'a> = (&'r [Statement<'a>], &'r Expr<'a>, &'r Expr<'a>, u32);

/// The `TypeMappingMode` a `Signature` maps a type with: which declaration-site wildcards it
/// writes, and the mode of each type argument.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:TypeMappingMode
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingModeExtensions.kt:getOptimalModeForSignaturePart
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappingMode {
    /// No wildcards at all (a type mapped without the module's declarations).
    Plain,
    /// `GENERIC_ARGUMENT`: every declaration-site wildcard is written.
    Generic,
    /// `getOptimalModeForValueParameter`: declaration-site wildcards unless the argument cannot be
    /// more precise; an invariant argument is mapped in the return-type mode.
    Parameter,
    /// `getOptimalModeForReturnType`: no declaration-site wildcards, except under a contravariant
    /// argument.
    Return,
    /// The contravariant argument mode of a return type: declaration-site wildcards unless the
    /// argument cannot be more precise.
    Contravariant,
}

/// The `init` argument of an array constructor: a lambda literal (its body is inlined), a reference to a top-level
/// function of one `Int` or an `Int` extension (called directly), a bound reference to a member (its receiver read in
/// place), or a function value of `Function1` (`invoke`): a local read in place, or a call result computed once.
enum ArrayInit<'a, 'b> {
    Lambda(&'b Lambda<'a>),
    /// A top-level function of one `Int` (`::f`) or an extension of `Int` without parameters (`Int::f`); the flag is
    /// whether it is the extension. The type arguments are those of a generic `inline` function (empty otherwise).
    Function(Rc<FunctionSymbol<'a>>, bool, Vec<Type>),
    /// A bound reference `bx::f` to a member of a `val` local with a non-null type: the receiver is read in place on
    /// each index (derived from kotlinc output, `aload_0; iload; invokevirtual Box.f`).
    /// The flag is whether the receiver is read in place: a `val` local is; a `var` local or a computed receiver is
    /// copied to a temporary once, before the loop (derived from kotlinc output, `Array(3, bx::f)` with `var bx`:
    /// `aload_0; astore 4` after the array is created).
    Bound(Rc<FunctionSymbol<'a>>, Box<Expr<'a>>, bool),
    Value(&'b Expr<'a>),
}

/// The local that the argument of a bound reference reads: an alias of the index of the array constructor's loop.
const ARRAY_INIT_ARGUMENT: LocalId = LocalId::MAX - 1;

/// The local that the receiver of a bound reference reads when it is copied to a temporary (see `ArrayInit::Bound`).
const ARRAY_INIT_RECEIVER: LocalId = LocalId::MAX - 2;

#[cfg(test)]
mod slot_tests {
    use super::*;

    /// Row 15r44c7e1: 40000 long temporaries need 80000 slots, past the 65535 the JVM holds. The
    /// counter stops at 65535 and latches `slot_overflow`, and `finish` hands the flag to the class
    /// writer, which refuses the method.
    #[test]
    fn more_than_65535_slots_latch_an_overflow() {
        let mut code = Code::default();
        for _ in 0..40_000 {
            code.temporary("J");
        }
        assert!(code.slot_overflow, "the slot counter latched");
        assert!(
            code.finish(0).slot_overflow,
            "the method is flagged for the class writer"
        );
    }

    /// Row 15r44c7e1: exactly 65535 slots fit the JVM's `max_locals` and do not latch.
    #[test]
    fn exactly_65535_slots_do_not_latch() {
        let mut code = Code::default();
        for _ in 0..65_535 {
            code.temporary("I");
        }
        assert_eq!(code.next_slot(), 65_535);
        assert!(!code.slot_overflow);
        assert!(!code.finish(0).slot_overflow);
    }

    /// Row 15r44c7e2a: the placeholders of wide captured `var`s are `CAPTURED_WIDE_LIMIT` (256) slots from
    /// `CAPTURED_WIDE_BASE`, and the 257th is an error, not a wrapped placeholder.
    #[test]
    fn captured_wide_placeholders_stop_at_the_limit() {
        let mut code = Code::default();
        let mut slots = Vec::new();
        for _ in 0..CAPTURED_WIDE_LIMIT {
            slots.push(code.captured_wide_slot().expect("within the limit"));
        }
        assert_eq!(slots.first(), Some(&CAPTURED_WIDE_BASE));
        assert_eq!(slots.last(), Some(&0xFEFF));
        assert!(
            slots
                .iter()
                .all(|slot| is_captured_wide_slot(i32::from(*slot)))
        );
        let error = code.captured_wide_slot().expect_err("past the limit");
        assert!(error.contains("row 15r44c7e2a"), "{error}");
    }

    /// Row 15r44c7e2a: `place_captured_wide` places the wide `var`s after `max_locals` and refuses a
    /// placement past 65535 slots without the `u16` arithmetic that overflowed at 65534.
    #[test]
    fn placed_wide_captured_vars_stop_at_65535_slots() {
        let placeholders = [CAPTURED_WIDE_BASE];
        assert!(place_captured_wide(Vec::new(), Vec::new(), &[], 65_535).is_some());
        let (insns, _) = place_captured_wide(
            vec![Insn::Var(op::LSTORE, i32::from(CAPTURED_WIDE_BASE))],
            Vec::new(),
            &placeholders,
            65_533,
        )
        .expect("the last wide slot ends at 65535");
        assert!(matches!(insns[0], Insn::Var(op::LSTORE, 65_533)));
        assert!(
            place_captured_wide(Vec::new(), Vec::new(), &placeholders, 65_534).is_none(),
            "a wide slot at 65534 needs a 65536th slot"
        );
        assert!(place_captured_wide(Vec::new(), Vec::new(), &placeholders, 65_535).is_none());
    }

    /// Row 15r44c7e2a: `holes_from` takes the frame base as a `u32`. A base past 65535 has no holes, where
    /// the old `base as u16` (4464 here) found the hole at 4464.
    #[test]
    fn holes_from_does_not_wrap_the_base() {
        let mut code = Code::default();
        code.holes.push(4_464);
        assert_eq!(code.holes_from(4_000), vec![4_464]);
        assert!(code.holes_from(70_000).is_empty());
    }

    /// Row 15r44c7e2a: a scope closed at a node whose index is past 65535 does not remove the hole of the
    /// slot it wraps to (`node.index as u16` made 65541 the slot 5).
    #[test]
    fn closing_a_scope_keeps_a_hole_of_a_wrapped_index() {
        let mut code = Code::default();
        code.holes.push(5);
        let scope = code.open_scope();
        code.open.push(LocalVariableNode {
            name: "x".to_owned(),
            descriptor: "I".to_owned(),
            signature: None,
            start: 0,
            end: usize::MAX,
            index: 65_541,
        });
        code.close_scope(scope, 0);
        assert_eq!(code.holes, vec![5], "the hole of slot 5 stays");
    }

    /// Row 15r44c7e2a: `reserve_more` takes any count. A count past `u32` latches the overflow rather
    /// than wrapping or panicking.
    #[test]
    fn reserving_a_huge_count_latches_the_overflow() {
        let mut code = Code::default();
        code.reserve_more(usize::MAX);
        assert!(code.slot_overflow);
        assert_eq!(code.next_slot(), 65_535);
    }
}
