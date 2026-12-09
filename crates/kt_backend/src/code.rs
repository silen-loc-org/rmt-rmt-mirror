//! Code of one method: the instructions over labels, built from the checked tree. Each expression
//! leaves its value on the stack and reports the JVM descriptor of the value (`V` for none).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{CodeNode, Insn, LocalVariableNode, TryCatchNode};
use kt_front::fir::{Argument, Capture, Expr, Lambda, LocalId, Statement};
use kt_front::names::ClassId;
use kt_front::symbols::{FunctionSymbol, Origin, Owner, ValueParam};
use kt_front::types::{Type, TypeArg, TypeParamId, Variance};

use crate::module::{LineRun, Module};

/// The state of the code that an inline function's expansion stands in front of: the caller's
/// locals and mapping, which come back when the expansion is done.
pub struct Frame<'a> {
    /// The key of the expansion's function, which a `return` of it (or of a lambda inside it) names, the
    /// label its value goes to, and its descriptor.
    pub(crate) return_key: Option<u32>,
    pub(crate) return_label: usize,
    pub(crate) return_descriptor: String,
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

impl BodyLines {
    pub fn new(counter: Rc<std::cell::Cell<u32>>, source: u32, call_line: u32) -> Self {
        BodyLines {
            counter,
            source,
            call_line,
            map: HashMap::new(),
            runs: Vec::new(),
            last: None,
            committed: Vec::new(),
            visited: Vec::new(),
        }
    }

    /// The ranges that the file's earlier expansions committed: a line that the first or the last
    /// range of the same source made at the same call line covers keeps its virtual line, as
    /// kotlinc's `FileMapping` reuses a range (`4#2:24` for two calls of `make` on one line).
    // Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
    ///
    /// The ranges committed since the outermost expansion began (`since`) are the lines kotlinc's
    /// copier of that expansion has visited already (`SourceMapCopier.visitedLines`): a nested
    /// expansion that maps the same lines again reuses them (the dead `else` of a folded `$default`).
    pub fn with_committed(mut self, ranges: Vec<crate::module::InlineRange>, since: usize) -> Self {
        self.visited = ranges
            .iter()
            .skip(since)
            .filter(|range| range.file == self.source)
            .copied()
            .collect();
        self.committed = ranges
            .into_iter()
            .filter(|range| range.file == self.source)
            .collect();
        self
    }

    /// A committed range (the last one only while this expansion has no run of its own, or one this
    /// outermost expansion visited) that covers `line` at the same call line.
    fn committed_virt(&self, line: u32) -> Option<u32> {
        let last = self
            .runs
            .is_empty()
            .then(|| self.committed.last())
            .flatten();
        [last, self.committed.first()]
            .into_iter()
            .flatten()
            .chain(&self.visited)
            .find(|range| {
                range.call_line == self.call_line
                    && line >= range.first
                    && line < range.first + range.count
            })
            .map(|range| range.virt + (line - range.first))
    }

    /// The last committed range of the source, when it is the last one allocated (ends at `next`), has this
    /// call line, and `line` is at most 10 lines past its end: the range grows over the lines in between.
    // Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
    fn extendable(&self, line: u32, next: u32) -> Option<crate::module::InlineRange> {
        let last = *self.committed.last()?;
        (last.call_line == self.call_line
            && last.virt + last.count == next
            && line >= last.first
            && line - last.first < last.count + 10)
            .then_some(last)
    }

    /// Whether a source line of the body has its virtual line already.
    fn is_mapped(&self, line: u32) -> bool {
        self.map.contains_key(&line)
    }

    /// Undoes the mapping of the last line mapped, when it is `virt` and nothing was mapped since: the
    /// line entry it was for is replaced before any instruction, so the line never reaches kotlinc's
    /// bytecode, whose source map copier maps only the lines it visits (derived from kotlinc output:
    /// `= wrap(\n if (..) ..` maps the `if` line first).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SourceMapper.kt:mapLineNumber
    fn unmap(&mut self, virt: u32) {
        if let Some((line, mapped, runs, before, after)) = self.last.take()
            && mapped == virt
            && self.counter.get() == after
        {
            self.map.remove(&line);
            self.runs = runs;
            self.counter.set(before);
        }
    }

    /// The virtual line of a source line of the body: the line's own, or the next free one.
    fn map_line(&mut self, line: u32) -> u32 {
        if let Some(&virt) = self.map.get(&line) {
            return virt;
        }
        let next = self.counter.get();
        let saved = self.runs.clone();
        let committed = self.committed_virt(line);
        let extend = if self.runs.is_empty() {
            self.extendable(line, next)
        } else {
            None
        };
        // A later line of the body extends the run that is the last one allocated, over the lines in between
        // (which have no code), as kotlinc's ranges do.
        let virt = match self.runs.last_mut() {
            Some(run) if run.virt + run.count == next && line >= run.first + run.count => {
                run.count = line - run.first + 1;
                run.virt + (line - run.first)
            }
            _ if let Some(virt) = committed => {
                self.map.insert(line, virt);
                self.last = None;
                return virt;
            }
            _ if let Some(range) = extend => {
                // The file's last range, from an earlier expansion, grows: this body's run starts at its
                // first line, and `commit_runs` extends the range instead of adding one.
                self.runs.push(LineRun {
                    source: self.source,
                    first: range.first,
                    count: line - range.first + 1,
                    virt: range.virt,
                });
                range.virt + (line - range.first)
            }
            _ => {
                self.runs.push(LineRun {
                    source: self.source,
                    first: line,
                    count: 1,
                    virt: next,
                });
                next
            }
        };
        let end = self.runs.last().map_or(next, |run| run.virt + run.count);
        self.counter.set(end.max(next + 1));
        self.map.insert(line, virt);
        self.last = Some((line, virt, saved, next, self.counter.get()));
        virt
    }

    pub(crate) fn into_runs(self) -> Vec<LineRun> {
        self.runs
    }
}

/// The fields of an anonymous object that its members read: the captured locals, by id, with the
/// field's name and descriptor, and the `this$0` field of the enclosing class's `this`.
#[derive(Default, Clone)]
pub struct Fields {
    pub captured: HashMap<LocalId, (String, String)>,
    pub outer: Option<(String, String, String)>,
    pub receivers: HashMap<u32, (String, String)>,
    /// The type parameters of the class whose member this is, with their names.
    pub type_params: TypeScope,
    /// Whether the member overrides a generic member of a function type, so that its result is
    /// boxed (`invoke(String)Integer` for `(String) -> Int`).
    pub boxed_return: bool,
    /// Whether this function overrides an `operator` function (inheriting `IS_OPERATOR` in metadata).
    pub inherited_operator: bool,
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
}

/// The instructions of a method under construction.
#[derive(Default)]
pub struct Code<'a> {
    /// The backing field of a custom setter: its block's `field` local is read and stored as the field,
    /// with no slot (row 15r19j).
    pub(crate) backing_field: Option<BackingField>,
    insns: Vec<Insn>,
    label_count: usize,
    lines: Vec<(usize, u32)>,
    /// Whether the previous statement of the block is an expression of type `Unit`: kotlinc then
    /// numbers the next statement even when it is on the line of that one.
    after_unit: bool,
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
    /// The descriptor of the method being lowered, which a callable reference names as its
    /// enclosing method.
    pub function_descriptor: String,
    /// Whether the function being lowered returns a non-null class type: a platform value it returns
    /// with `return` is checked (`return sb.toString()`).
    pub(crate) returns_non_null: bool,
    /// Whether the lambda being lowered has a non-null class result.
    pub(crate) lambda_returns_non_null: bool,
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
    /// The number of line entries when a source inline function's value expansion with a lambda
    /// ended: kotlinc's last line is reset, so a constant or a getter call after it marks its line.
    pub(crate) source_reset_at: Option<usize>,
    /// The line written again after a merged primitive value of an inline call is unboxed.
    pub(crate) unbox_line: Option<u32>,
    /// The number of line entries when the last inline expansion ended: kotlinc forgets its last
    /// line there, so the next mark of any line writes an entry.
    pub(crate) line_reset_at: Option<usize>,
    /// The number of line entries when an iterator loop ended: kotlinc marks the line of the statement after it
    /// again, even when it is the loop's line (`for (x in xs) print(x); println("")` on one line).
    pub(crate) loop_exit_at: Option<usize>,
    /// Set by a call with an inline receiver just before its arguments are generated; taken by
    /// `arguments_with_lines` (row 15s7g4).
    pub(crate) args_after_inline: bool,
    /// The number of line entries when the last `Char.code` expansion ended (see `line_return`).
    pub(crate) char_code_reset_at: Option<usize>,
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
    /// Set by `platform_equality` for a local of a platform type compared with a primitive: the local is
    /// read as its wrapper, without the unboxing a read does (the `null` test needs the wrapper).
    pub(crate) keep_platform_wrapper: bool,
    /// Whether the inline call being lowered is such an argument (`library::expand`).
    pub(crate) erased_result: bool,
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
    /// Whether the next call is the value of a statement (set by the statement, taken by the call).
    pub(crate) statement_call: bool,
    /// The address of the expression statement being lowered, when it is a call (`statement_after`),
    /// so that a Java generic call that is a statement is recognised at its own lowering.
    pub(crate) discarded_java_call: usize,
    /// The address of the argument of `println` being lowered, so that a `getOrDefault` of a Java map is
    /// checked under its text before it is unboxed (only there; a template reads it unchecked).
    pub(crate) println_call: usize,
    /// The address of a template's single part being lowered (read without the platform check).
    pub(crate) template_part: usize,
    /// Whether the increment lowered next is a statement (its value is discarded): a postfix `count++`
    /// then loads no value after its store (`increment_property`).
    pub(crate) statement_increment: bool,
    /// The locals that a lambda body takes as captured parameters (by value): an increment of one is
    /// refused, since its write would not reach the enclosing function (row 15r44b).
    pub(crate) captured_parameters: std::collections::HashSet<LocalId>,
    /// Whether the call being lowered is a branch's value of an `if` statement that is a wide inline result
    /// (`use { it.available().toLong() }`): kotlinc boxes it and stores the box, with nothing loaded.
    pub(crate) boxed_branch: bool,
    /// Whether the expression lowered next is an elvis that is a statement (its value is discarded).
    pub(crate) elvis_statement: bool,
    /// Whether the safe access lowered next is the left side of an elvis statement.
    pub(crate) safe_discard: bool,
    /// Whether the call being lowered is the value of a statement, whose value is discarded.
    pub(crate) call_discarded: bool,
    /// The key of the receiver in `receiver` (a receiver lambda's own key, or `None` for a method's).
    pub(crate) receiver_key: Option<u32>,
    /// The receivers that a receiver lambda hides, innermost last, with their keys.
    pub(crate) outer_receivers: Vec<(Option<u16>, Option<u32>)>,
    /// The slots of platform-typed locals already checked not null (`check_platform_local`).
    pub(crate) checked_platform_slots: HashSet<i32>,
    /// The parameters of a lambda converted to a Java SAM method, which are platform types though the
    /// front end gives them a non-null type (`check_platform_local`).
    pub(crate) platform_parameters: HashSet<LocalId>,
    /// The primitive parameters of a function value (a lambda given through a wrapper) that are
    /// `Integer`-like in its method: each load unboxes them (`load_local`).
    pub(crate) boxed_locals: HashSet<LocalId>,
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
    /// Whether the inline call being lowered is the initializer of a variable (a local's declaration or
    /// a safe access's receiver temporary), whose line kotlinc marks before the value's cast.
    pub(crate) initializer_expansion: bool,
    /// Whether the value being lowered is a Java generic call stored in a local of a platform type
    /// of a primitive wrapper (`val already = ref.get()` with `AtomicReference<Boolean>`): the local
    /// keeps the wrapper, and the value is not unboxed (`expression_value` takes it).
    pub(crate) boxed_store: bool,
    /// Set by `if_value` for a branch that is a block: the block's locals end where its value is computed.
    pub(crate) branch_block: bool,
    /// Set by `library::expand` for the value of one of its parameters, which `expression` takes.
    pub(crate) direct_inline_value: bool,
    /// The `vararg` array of the value being evaluated keeps its slot (the first argument of an
    /// `@InlineOnly` function).
    pub(crate) keep_vararg_array: bool,
    /// The marker suffix of each lambda inlined so far, by the lambda's address.
    pub(crate) lambda_markers: HashMap<usize, String>,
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
    /// The first slot that is free: locals and temporaries are allocated from it, and a scope frees
    /// the slots of its locals when it ends.
    next_slot: u16,
    /// The end of the parameters' slots, which are used whether or not the body reads them.
    parameter_end: u16,
    /// The slots that a spill of an inlined lambda keeps occupied (see `reserve_spilled`).
    pub(crate) reserved: Vec<u16>,
    /// The slots of locals that a freed temporary lies below (see `hole_local`).
    pub(crate) holes: Vec<u16>,
    /// Variables whose scope has ended, in the order their scopes ended (the table's order).
    closed: Vec<LocalVariableNode>,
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
    /// In a member of an anonymous object, the `this$0` field that holds the enclosing class's
    /// `this`: the enclosing class, the field's name and its descriptor.
    pub(crate) outer_field: Option<(String, String, String)>,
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
    /// The name of the function whose extension receiver this is (`$this_name` for a capture).
    pub(crate) receiver_name: Option<String>,
    /// In a member of an anonymous object, the extension receivers it reads from fields, by key.
    pub(crate) receiver_fields: HashMap<u32, (String, String)>,
    /// The captured extension receivers of an anonymous object's member that an inlined lambda reads, by key,
    /// hoisted into a local of the expansion (`aload_0; getfield $this_wrap; astore_3`) with the slot and descriptor.
    pub(crate) receiver_hoists: HashMap<u32, (u16, String)>,
    /// The extension receivers of the lambdas being inlined, by the lambda's key, with the slot that
    /// holds each one in the expansion.
    pub(crate) inline_receivers: HashMap<u32, (u16, String)>,
    /// The descriptor of a receiver that is already on the stack, read by the next `STACKED` load.
    pub(crate) stacked: Option<String>,
    /// The descriptor of the value that the call being lowered is expected to have, for an inlined
    /// library call whose lambda result stays unboxed.
    pub(crate) call_result: Option<String>,
    /// The exception handlers of the method, in the order they were added.
    pub(crate) handlers: Vec<TryCatchNode>,
    /// Whether the code being lowered is the body of a reference to a function, which an inline
    /// expansion inside it does not end with a `nop`.
    pub(crate) in_reference: bool,
    /// Whether the code being lowered is the body of a public inline function, whose reference classes
    /// are public, so that a call site in another class can use them.
    pub(crate) public_inline: bool,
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
    pub(crate) lambda_returns: Vec<(u32, usize, String, bool)>,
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
}

impl<'a> Code<'a> {
    /// The inline function whose expansion the code is in first, with its class and descriptor: kotlinc
    /// inlines the bytecode of that function, so a class that its body refers to is copied under its name.
    /// Whether the outermost expansion passes a defaulted argument.
    pub fn outermost_defaulted(&self) -> bool {
        match self.frames.get(1) {
            Some(frame) => frame.callee_defaulted,
            None => self.callee_defaulted,
        }
    }

    pub fn outermost_callee(&self) -> (String, String, String) {
        match self.frames.get(1) {
            Some(frame) => (
                frame.callee.clone(),
                frame.callee_owner.clone(),
                frame.callee_descriptor.clone(),
            ),
            None => (
                self.callee.clone(),
                self.callee_owner.clone(),
                self.callee_descriptor.clone(),
            ),
        }
    }
}

impl<'a> Code<'a> {
    /// Next lambda ordinal for the current method (shared across overloads of the same name via
    /// `Module::next_lambda`, or local to this lambda body when nested inside a lambda).
    pub fn next_lambda_index(&mut self, facades: &Module<'_>) -> u32 {
        if self.is_lambda {
            let index = self.lambda_count;
            self.lambda_count += 1;
            index
        } else if self.anonymous_class {
            facades.next_lambda(&self.owner, "")
        } else {
            facades.next_lambda(&self.owner, &self.function_name)
        }
    }

    pub fn new_label(&mut self) -> usize {
        self.label_count += 1;
        self.label_count - 1
    }

    pub fn mark(&mut self, label: usize) {
        self.insns.push(Insn::Label(label));
    }

    /// A label at the current position.
    pub fn here(&mut self) -> usize {
        let label = self.new_label();
        self.mark(label);
        label
    }

    /// Starts a line: a label at the current position, with the line number. Returns the label.
    pub fn line(&mut self, line: u32) -> usize {
        let label = self.here();
        // A pending entry at this position that a new line of the body replaces gives its virtual
        // line back.
        if self.line_map.is_none()
            && let Some(&(prev_label, prev_line)) = self.lines.last()
            && self.pinned_line != Some(self.lines.len() - 1)
            && self
                .body_lines
                .as_ref()
                .is_some_and(|body| !body.is_mapped(line))
            && self
                .insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == prev_label))
            && !self.lines[..self.lines.len() - 1]
                .iter()
                .any(|&(_, other)| other == prev_line)
            && let Some(body) = self.body_lines.as_mut()
        {
            body.unmap(prev_line);
        }
        let mapped = self.map_line(line);
        self.line_at(label, mapped);
        label
    }

    /// The virtual line of a line of the inline function being expanded; other lines are unchanged.
    pub fn map_line(&mut self, line: u32) -> u32 {
        if let Some((first, virt)) = self.line_map {
            return virt + line.saturating_sub(first);
        }
        match self.body_lines.as_mut() {
            Some(body) => body.map_line(line),
            None => line,
        }
    }

    /// Exchanges the locals and the line mapping of the code with those of the caller, while the
    /// code of the caller is lowered in the middle of an expansion (a lambda's body).
    pub fn swap_with_caller(&mut self) {
        let Some(frame) = self.frames.last_mut() else {
            self.swap_names_with_caller();
            return;
        };
        std::mem::swap(&mut self.slots, &mut frame.slots);
        std::mem::swap(&mut self.names, &mut frame.names);
        std::mem::swap(&mut self.line_map, &mut frame.line_map);
        std::mem::swap(&mut self.body_lines, &mut frame.body_lines);
        std::mem::swap(&mut self.params, &mut frame.params);
    }

    /// Exchanges the names with the caller's names of a lambda body of a call-site copy, which has no frame:
    /// its own names keep their ids, and the caller's names are in `caller_names`.
    fn swap_names_with_caller(&mut self) {
        if let Some(names) = self.caller_names.as_mut() {
            std::mem::swap(&mut self.names, names);
        }
    }

    /// A line entry written even when it repeats the line before it: the implicit return of a lambda
    /// has one of its own.
    /// Boxes the wide result of an inlined lambda on the stack (`Long.valueOf`). The box goes before the
    /// line the lambda's end wrote (its label is among the labels at the end), so that line follows the
    /// box, at the store (kotlinc's `astore`); the scopes that end there end before the box.
    pub(crate) fn box_wide_result(&mut self, primitive: &str) {
        // The lambda's return may be boxed already (a nullable expected type, `boxes` in `expand`).
        let already_boxed = self
            .insns
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)));
        if matches!(already_boxed, Some(Insn::Method(op::INVOKESTATIC, owner, name, _, _)) if owner == "java/lang/Long" && name == "valueOf")
        {
            return;
        }
        let boxed = crate::lambda::boxed(primitive);
        let insn = Insn::Method(
            op::INVOKESTATIC,
            boxed[1..boxed.len() - 1].to_owned(),
            "valueOf".to_owned(),
            format!("({primitive}){boxed}"),
            false,
        );
        let line = self.lines.last().map(|&(label, _)| label);
        let at = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Label(found) if Some(*found) == line))
            .filter(|&at| {
                self.insns[at..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_)))
            })
            .unwrap_or(self.insns.len());
        self.insns.insert(at, insn);
    }

    pub fn line_forced(&mut self, line: u32) {
        let label = self.here();
        self.lines.push((label, line));
    }

    /// A line at the current position that replaces the line entry the expansion wrote at the same
    /// position: kotlinc keeps one entry per position (`p5` in `allnop15s8a`).
    pub fn line_replace_here(&mut self, line: u32) {
        // The entry's label is at the same position when only labels follow it.
        let same_position = self.lines.last().is_some_and(|&(at, _)| {
            self.insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(label) if *label == at))
        });
        if same_position {
            self.lines.pop();
        }
        self.line_forced(line);
    }

    /// A line that starts at an existing label, such as the increment of a loop. A line that is the
    /// same as the one before it is not written again, as kotlinc does.
    /// A line entry at the current position even when the line is the last one, as kotlinc writes
    /// the return of an inline expansion on the call's line again.
    pub fn line_again(&mut self, line: u32) {
        let label = self.here();
        let mapped = self.map_line(line);
        self.lines.push((label, mapped));
    }

    /// A line entry at an expansion's end that repeats the line of the entry before it, with only
    /// labels and `nop`s between, one of them an optional `nop`: the entry before it is the lambda's
    /// end line, which kotlinc does not write here. It is replaced, so the cleanup drops the `nop`
    /// (derived from kotlinc output: `g(value.takeIf(predicate), check())`, `tri15g6hi`).
    pub fn line_again_after_nop(&mut self, line: u32) {
        let mapped = self.map_line(line);
        if let Some(&(previous, previous_line)) = self.lines.last()
            && previous_line == mapped
            && self.pinned_line != Some(self.lines.len() - 1)
            && let Some(start) = self
                .insns
                .iter()
                .position(|insn| matches!(insn, Insn::Label(found) if *found == previous))
            && self.insns[start + 1..]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP)))
            && self.insns[start + 1..]
                .iter()
                .any(|insn| matches!(insn, Insn::Op(OPTIONAL_NOP)))
        {
            self.lines.pop();
        }
        self.line_again(line);
    }

    /// The return of an inline call that is the value of a lambda: kotlinc writes that line at the
    /// return alone, so the entry the expansion wrote at its end (for the same line) is replaced.
    /// The number of line entries so far.
    /// Drops the line entries written since `before` that only repeat the line of the entry before
    /// them.
    pub fn drop_repeated_line(&mut self, before: usize) {
        if before == 0 || before > self.lines.len() {
            return;
        }
        let previous = self.lines[before - 1].1;
        if self.lines[before..]
            .iter()
            .all(|(_, line)| *line == previous)
        {
            self.lines.truncate(before);
        }
    }

    /// A mark of `line` as kotlinc's `markLineNumber` does it: written when it differs from the last
    /// line, or when an inline expansion has ended since the last entry (kotlinc resets its last line
    /// after inlining).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    pub fn line_mark(&mut self, line: u32) {
        let reset = self.line_reset_at == Some(self.lines.len());
        if reset || self.lines.last().is_none_or(|&(_, last)| last != line) {
            self.line_forced(line);
        }
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The line of a `return`. kotlinc's `markLineNumber` writes it again when the last inline
    /// expansion reset its last line and no entry was written since, even when the line is the same:
    /// `fun f(c: Char): Int = c.code` (`Char.code` is `@InlineOnly`) has `line 1: 0` and `line 1: 1`.
    /// Other expansions do not force it here (their returns are handled by `line_again` and the
    /// expansion's own marks; forcing them all breaks `cmp15g7d` and five more fixtures).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
    pub fn line_return(&mut self, line: u32) {
        if self.char_code_reset_at == Some(self.lines.len()) {
            let label = self.here();
            let mapped = self.map_line(line);
            self.lines.push((label, mapped));
        } else {
            self.line(line);
        }
    }

    pub fn line_at_return(&mut self, line: u32) {
        let mapped = self.map_line(line);
        if self.lines.last().is_some_and(|(_, last)| *last == mapped) {
            self.lines.pop();
        }
        self.line_again(line);
    }

    /// Moves the line entries at instruction index `from` past the instructions `from..to` written since, so
    /// a line that starts at a hoist (a field read into a local) starts at the hoist's end instead.
    pub fn move_lines_past(&mut self, from: usize, to: usize) {
        if to == from || to > self.insns.len() {
            return;
        }
        let labels: Vec<usize> = self.insns[..from]
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        if !self.lines.iter().any(|(label, _)| labels.contains(label)) {
            return;
        }
        let end = self.new_label();
        self.insns.insert(to, Insn::Label(end));
        for entry in self.lines.iter_mut() {
            if labels.contains(&entry.0) {
                entry.0 = end;
            }
        }
    }

    /// Drops the line entry of `line` that is at the end of the code, so the next instruction gets the line
    /// instead (a value that is stored first, as kotlinc does).
    pub fn drop_line_at_end(&mut self, line: u32) {
        let Some(&(label, entry)) = self.lines.last() else {
            return;
        };
        if entry != line {
            return;
        }
        // The label of the entry is followed by labels only: no instruction is after it.
        let at_end = self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == label));
        if at_end {
            self.lines.pop();
        }
    }

    /// The instructions written so far.
    pub(crate) fn insns(&self) -> &[Insn] {
        &self.insns
    }

    /// Replaces the instructions from `from` on with what `rewrite` returns for them; `None` keeps them.
    pub(crate) fn rewrite_insns_from(
        &mut self,
        from: usize,
        rewrite: impl FnOnce(&[Insn]) -> Option<Vec<Insn>>,
    ) {
        if let Some(insns) = rewrite(&self.insns[from..]) {
            self.insns.truncate(from);
            self.insns.extend(insns);
        }
    }

    /// Moves the instruction indices that `finish` reads (spill and late sites, the trailing nops) after
    /// instructions were removed from `from..` (`removed[i]` is for instruction `from + i`): an index
    /// past a removed instruction moves down by the number removed before it.
    pub(crate) fn shift_sites_after_removal(&mut self, from: usize, removed: &[bool]) {
        let mut kept_before = Vec::with_capacity(removed.len() + 1);
        let mut kept = 0usize;
        for gone in removed {
            kept_before.push(kept);
            if !gone {
                kept += 1;
            }
        }
        let gone_total = removed.len() - kept;
        let shift = |index: usize| {
            if index < from {
                index
            } else if index - from < removed.len() {
                from + kept_before[index - from]
            } else {
                index - gone_total
            }
        };
        for site in self
            .spill_sites
            .iter_mut()
            .chain(self.late_sites.iter_mut())
            .chain(self.inner_spills.iter_mut())
        {
            site.0 = shift(site.0);
        }
        self.expansion_end_nop = self.expansion_end_nop.map(shift);
        self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
    }

    /// Replaces the instruction at `index` (an emitted instruction, not a label).
    pub(crate) fn replace_insn(&mut self, index: usize, insn: Insn) {
        self.insns[index] = insn;
    }

    /// Removes the last instruction.
    pub(crate) fn pop_insn(&mut self) -> Option<Insn> {
        self.insns.pop()
    }

    /// Whether the last line entry is at the end of the code: no instruction follows its label.
    /// Whether a jump other than the last `ifnonnull` (an elvis's own) targets a label that is not
    /// placed yet: the code is inside a branch of an `if` or a `when`.
    pub fn inside_open_branch(&self) -> bool {
        let placed: HashSet<usize> = self
            .insns
            .iter()
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        let own = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Jump(op::IFNONNULL, _)));
        self.insns.iter().enumerate().any(|(index, insn)| {
            Some(index) != own
                && match insn {
                    Insn::Jump(_, target) => !placed.contains(target),
                    Insn::TableSwitch {
                        default, labels, ..
                    }
                    | Insn::LookupSwitch {
                        default, labels, ..
                    } => {
                        !placed.contains(default)
                            || labels.iter().any(|label| !placed.contains(label))
                    }
                    _ => false,
                }
        })
    }

    pub fn line_is_at_end(&self) -> bool {
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        self.insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == label))
    }

    /// Whether the last line entry repeats the line of the entry before it.
    pub fn end_line_repeats(&self) -> bool {
        let count = self.lines.len();
        count >= 2 && self.lines[count - 1].1 == self.lines[count - 2].1
    }

    /// Removes the line entry of `line` that is at the end of the code, and reports whether it did.
    pub fn take_line_at_end(&mut self, line: u32) -> bool {
        let before = self.lines.len();
        let mapped = self.map_line(line);
        self.drop_line_at_end(mapped);
        self.lines.len() < before
    }

    pub fn line_at(&mut self, label: usize, line: u32) {
        // Drop any pending line entry at the exact same instruction position (no instructions
        // emitted since it) when the new line differs from it, matching kotlinc's LineNumberTable
        // (0 same-PC entries) while preserving `line_again`/`line_forced` entries for the same line.
        if let Some(&(prev_label, prev_line)) = self.lines.last()
            && prev_line != line
            && self.pinned_line != Some(self.lines.len() - 1)
            && self
                .insns
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == prev_label))
        {
            self.lines.pop();
        }
        if self.lines.last().is_none_or(|&(_, last)| last != line) {
            self.lines.push((label, line));
        }
    }

    /// A line entry at the current place unless the line is the last one's; an entry of another
    /// line at the same offset is kept.
    pub fn line_keeping(&mut self, line: u32) {
        let label = self.here();
        let mapped = self.map_line(line);
        if self.lines.last().is_none_or(|&(_, last)| last != mapped) {
            self.lines.push((label, mapped));
        }
    }

    /// A line entry at the current place, even when the line is the last one's.
    /// Whether the last instruction is a `nop` (an expansion's end).
    /// Whether the last line entry is followed only by labels and one `checkcast` (the result cast
    /// of an inline call whose line was written again after its expansion).
    pub fn line_is_before_end_cast(&self) -> bool {
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        let mut rev = self.insns.iter().rev();
        let mut seen_cast = false;
        for insn in rev.by_ref() {
            match insn {
                Insn::Label(found) if *found == label => return seen_cast,
                Insn::Label(_) => {}
                Insn::Type(op::CHECKCAST, _) if !seen_cast => seen_cast = true,
                _ => return false,
            }
        }
        false
    }

    pub fn ends_with_nop(&self) -> bool {
        matches!(
            self.insns
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_))),
            Some(Insn::Op(op::NOP | OPTIONAL_NOP))
        )
    }

    /// Drops the `nop` at the end of the code when the last line entry starts at it, so the next line
    /// replaces that entry. Reports whether it did.
    pub fn drop_line_start_nop(&mut self) -> bool {
        let Some(last) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        let Some(&(label, _)) = self.lines.last() else {
            return false;
        };
        let starts_here = matches!(self.insns[last], Insn::Op(op::NOP | OPTIONAL_NOP))
            && self.insns[..last]
                .iter()
                .rev()
                .take_while(|insn| matches!(insn, Insn::Label(_)))
                .any(|insn| matches!(insn, Insn::Label(found) if *found == label));
        if starts_here {
            self.insns[last] = Insn::Label(self.new_label());
        }
        starts_here
    }

    /// Drops the `nop` that ends the last `@InlineOnly` expansion (its optional end `nop`, or the `nop`
    /// of its value) when nothing but labels follows it; its line entry stays, for the next instruction.
    pub fn drop_expansion_end_nop(&mut self) {
        for nop in [self.expansion_end_nop, self.trailing_inline_only_nop]
            .into_iter()
            .flatten()
        {
            if matches!(self.insns.get(nop), Some(Insn::Op(op::NOP | OPTIONAL_NOP)))
                && self.insns[nop + 1..]
                    .iter()
                    .all(|insn| matches!(insn, Insn::Label(_)))
            {
                let label = self.new_label();
                self.insns[nop] = Insn::Label(label);
                self.expansion_end_nop = None;
                self.trailing_inline_only_nop = None;
                // The line stays on the next instruction (the cast), not after it.
                self.line_after_expansion = false;
                return;
            }
        }
    }

    /// Whether the code ends with the null branch of an elvis over a local (`aload; dup; ifnonnull L;
    /// pop`).
    pub fn at_local_elvis_null_branch(&self) -> bool {
        let mut real = self
            .insns
            .iter()
            .rev()
            .filter(|insn| !matches!(insn, Insn::Label(_)));
        matches!(
            (real.next(), real.next(), real.next(), real.next()),
            (
                Some(Insn::Op(op::POP)),
                Some(Insn::Jump(op::IFNONNULL, _)),
                Some(Insn::Op(op::DUP)),
                Some(Insn::Var(op::ALOAD, _))
            )
        )
    }

    /// Whether the code ends with the null branch of an elvis over any value (`dup; ifnonnull L; pop`).
    pub fn at_elvis_null_branch(&self) -> bool {
        let mut real = self
            .insns
            .iter()
            .rev()
            .filter(|insn| !matches!(insn, Insn::Label(_)));
        matches!(
            (real.next(), real.next(), real.next()),
            (
                Some(Insn::Op(op::POP)),
                Some(Insn::Jump(op::IFNONNULL, _)),
                Some(Insn::Op(op::DUP))
            )
        )
    }

    /// A line entry at the method's first label (offset 0), in table order after the entries so far.
    pub fn line_at_method_start(&mut self, line: u32) {
        if let Some(Insn::Label(first)) = self.insns.first() {
            let first = *first;
            self.lines.push((first, line));
        }
    }

    /// Drops a `getstatic Unit.INSTANCE` that is the last instruction; whether there was one.
    /// kotlinc's pop-backward propagation for a discarded safe call of `Unit` value
    /// (`getstatic Unit.INSTANCE; goto end; null: pop; aconst_null; end: pop`): the `Unit` push goes,
    /// the null path's `aconst_null` becomes a `nop`, and the value's `pop` goes.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/PopBackwardPropagationTransformer.kt:transform
    pub fn drop_safe_unit_value(&mut self) -> bool {
        let real: Vec<usize> = self
            .insns
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, insn)| !matches!(insn, Insn::Label(_)))
            .take(4)
            .map(|(index, _)| index)
            .collect();
        let [null_value, pop, jump, unit] = real[..] else {
            return false;
        };
        let (Insn::Jump(op::GOTO, end), Insn::Op(op::POP), Insn::Op(op::ACONST_NULL)) =
            (&self.insns[jump], &self.insns[pop], &self.insns[null_value])
        else {
            return false;
        };
        let end = *end;
        if !matches!(&self.insns[unit], Insn::Field(op::GETSTATIC, owner, name, _) if owner == "kotlin/Unit" && name == "INSTANCE")
            || !self.insns[null_value + 1..]
                .iter()
                .any(|insn| matches!(insn, Insn::Label(label) if *label == end))
        {
            return false;
        }
        self.insns[null_value] = Insn::Op(op::NOP);
        self.insns.remove(unit);
        true
    }

    /// Takes the labels at the end of the code off, to be written back with `restore_end_labels`, so that
    /// an instruction written between them and the end is before them.
    pub fn take_end_labels(&mut self) -> Vec<Insn> {
        let mut labels = Vec::new();
        while let Some(Insn::Label(label)) = self.insns.last() {
            labels.push(Insn::Label(*label));
            self.insns.pop();
        }
        labels.reverse();
        labels
    }

    /// Takes the last line entry off when its label is one of `labels` (a line that starts at the end, which
    /// the instructions written next come before).
    pub fn take_line_at_labels(&mut self, labels: &[Insn]) -> Option<(usize, u32)> {
        let &(label, _) = self.lines.last()?;
        if labels
            .iter()
            .any(|insn| matches!(insn, Insn::Label(l) if *l == label))
        {
            self.lines.pop()
        } else {
            None
        }
    }

    pub fn restore_line_entry(&mut self, entry: Option<(usize, u32)>) {
        if let Some(entry) = entry {
            self.lines.push(entry);
        }
    }

    pub fn restore_end_labels(&mut self, labels: Vec<Insn>) {
        self.insns.extend(labels);
    }

    pub fn drop_last_unit_push(&mut self) -> bool {
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(&self.insns[at], Insn::Field(op::GETSTATIC, owner, name, _) if owner == "kotlin/Unit" && name == "INSTANCE")
        {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// The line of the last line entry.
    /// Drops the last line entry, wherever it is.
    pub fn pop_line(&mut self) {
        self.lines.pop();
    }

    /// The line entries written so far, which an inline lambda's mapper rewrites when its body ends
    /// (`Module::end_lambda_scope`).
    pub(crate) fn line_entries_mut(&mut self) -> &mut [(usize, u32)] {
        &mut self.lines
    }

    /// Moves the last line entry past the instruction just written (a value's `valueOf` in `box_value`).
    pub(crate) fn move_line_after_box(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        let label = self.here();
        if let Some(last) = self.lines.last_mut() {
            last.0 = label;
        }
    }

    /// Moves the method's first line entry (the expression body's return line, at offset 0) to the
    /// current position, writing `line` there, when only plain local loads were emitted since it and
    /// the entry is on `line`. kotlinc marks an `@InlineOnly` call's line before the first argument
    /// that is not a plain parameter load: `fun f(x: Int): Int = maxOf(x, 0)` has `line 1: 1` at
    /// `iconst_0` (pc 1) and no entry at pc 0. Returns whether it moved.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    pub fn line_before_non_load(&mut self, line: u32) -> bool {
        self.move_line_before_loads(line, false)
    }

    /// `line_before_non_load` for an in-place argument: the body's `new; dup` and its parameter checks
    /// may come before the entry (`String(this, Charsets.UTF_8)`: `line 1: 11` at the `getstatic`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
    pub fn line_before_in_place_argument(&mut self, line: u32) -> bool {
        self.move_line_before_loads(line, true)
    }

    fn move_line_before_loads(&mut self, line: u32, in_place: bool) -> bool {
        let mapped = self.map_line(line);
        let Some(&(label, last)) = self.lines.last() else {
            return false;
        };
        if last != mapped {
            return false;
        }
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Label(found) if *found == label))
        else {
            return false;
        };
        let only_loads = self.insns[at + 1..].iter().all(|insn| {
            matches!(insn, Insn::Label(_))
                || (in_place && matches!(insn, Insn::Type(op::NEW, _) | Insn::Op(op::DUP)))
                || matches!(insn, Insn::Var(op, _) if matches!(*op, op::ILOAD | op::LLOAD | op::FLOAD | op::DLOAD | op::ALOAD))
        });
        // Only the method's first entry: the expression body's return line at offset 0.
        let at_start = self.insns[..at].iter().all(|insn| match insn {
            Insn::Label(_) => true,
            // A parameter check before it (`this`'s `checkNotNullParameter`) is not a statement.
            Insn::Var(op::ALOAD, _) | Insn::Ldc(_) => in_place,
            Insn::Method(op::INVOKESTATIC, owner, name, _, _) => {
                in_place
                    && owner == "kotlin/jvm/internal/Intrinsics"
                    && name == "checkNotNullParameter"
            }
            _ => false,
        });
        if !only_loads || !at_start || self.insns.len() == at + 1 {
            return false;
        }
        // Written again even when the entry before it has the same line.
        self.lines.pop();
        let label = self.here();
        self.lines.push((label, mapped));
        true
    }

    pub fn last_line(&self) -> Option<u32> {
        self.lines.last().map(|&(_, line)| line)
    }

    pub fn raw_line(&mut self, line: u32) {
        let label = self.here();
        self.lines.push((label, line));
    }

    /// A line entry for a statement that follows a `Unit` statement, even on the same line.
    fn statement_line(&mut self, line: u32) {
        let mapped = self.map_line(line);
        self.line_mark(mapped);
    }

    pub fn op(&mut self, opcode: i32) {
        self.trailing_inline_only_nop = None;
        self.line_after_expansion = false;
        if opcode != op::DUP {
            self.write_carried_line();
        }
        self.insns.push(Insn::Op(opcode));
    }

    /// Writes the carried line entry (`carried_line`) at the current position.
    fn write_carried_line(&mut self) {
        if let Some((line, count)) = self.carried_line.take()
            && count == self.lines.len()
        {
            let label = self.here();
            self.lines.push((label, line));
        }
    }

    /// Takes the line entry at the end of the code off, to be written at the next expression's
    /// instruction (`carried_line`); whether there was one.
    pub fn carry_line_at_end(&mut self) -> bool {
        if !self.line_is_at_end() {
            return false;
        }
        let Some((_, line)) = self.lines.pop() else {
            return false;
        };
        self.carried_line = Some((line, self.lines.len()));
        true
    }

    pub fn insn(&mut self, insn: Insn) {
        // kotlinc compiles a source inline function in its own class's codegen and copies its
        // bytecode, so the caller lists no `InnerClasses` entry for a class that only the body names
        // (`LensGet$Companion` in `ZipkinTraces`), as for a library body.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrSourceCompilerForInline.kt:compileInlineFunction
        if self.body_lines.is_some() {
            self.inlined_names.extend(
                crate::referenced_names(&insn)
                    .into_iter()
                    .filter(|name| name.contains('$')),
            );
        }
        if let Some(line) = self.trailing_unit_line.take()
            && matches!(insn, Insn::Jump(op::GOTO, _))
        {
            self.raw_line(line);
        }
        if let Insn::Method(op::INVOKESTATIC | op::INVOKEVIRTUAL, owner, name, _, _) = &insn
            && ((owner == "kotlin/jvm/internal/Intrinsics"
                && name == "checkNotNullExpressionValue")
                || (owner == "java/lang/Object"
                    && matches!(name.as_str(), "toString" | "hashCode" | "equals")))
        {
            self.type_op_line = self.last_line();
        }
        if !matches!(
            insn,
            Insn::Label(_) | Insn::Type(op::NEW, _) | Insn::Op(op::DUP)
        ) && !matches!(
            insn,
            Insn::Var(
                op::ASTORE | op::ISTORE | op::LSTORE | op::FSTORE | op::DSTORE,
                _
            )
        ) {
            self.write_carried_line();
        }
        // kotlinc writes the line after an inline call when the next expression or the call
        // instruction marks it, after the value's coercion (derived from kotlinc output:
        // `xs.map { .. } + ys.map { .. }` has the line at `ys`'s load, after `checkcast`).
        if std::mem::take(&mut self.line_after_expansion)
            && matches!(insn, Insn::Type(op::CHECKCAST, _))
            && self.line_is_at_end()
            && let Some((_, line)) = self.lines.pop()
        {
            self.insns.push(insn);
            let label = self.here();
            self.lines.push((label, line));
            self.line_after_expansion = true;
            return;
        }
        // A call after an inline expansion (its end `nop` or an `@InlineOnly` trailing `nop`) marks its line again (kotlinc's last line is unknown
        // after an expansion), so that a `nop` before it keeps its own line.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
        if matches!(insn, Insn::Method(..) | Insn::Field(op::PUTSTATIC, ..))
            && let last_real = self
                .insns
                .iter()
                .rposition(|insn| !matches!(insn, Insn::Label(_)))
            && (last_real.is_some() && last_real == self.expansion_end_nop
                || last_real.is_some() && last_real == self.trailing_inline_only_nop)
            && let Some(&(_, line)) = self.lines.last()
        {
            let label = self.here();
            self.lines.push((label, line));
        }
        // A `goto` marks no line: the line an expansion wrote right before it (a `when` branch's
        // value) is kotlinc's next mark, which comes after the jump.
        if matches!(insn, Insn::Jump(op::GOTO, _))
            && self.line_after_expansion
            && let Some(last) = self.last_line()
        {
            self.drop_line_at_end(last);
        }
        if let Some(nop_idx) = self.trailing_inline_only_nop.take()
            && matches!(insn, Insn::Jump(op::GOTO, _))
            && matches!(self.insns.get(nop_idx), Some(Insn::Op(op::NOP)))
            && self.insns[nop_idx + 1..]
                .iter()
                .all(|i| matches!(i, Insn::Label(_)))
            // A line at the `goto` (an elvis's test after the call) keeps the `nop` before it.
            && !self.lines.last().is_some_and(|(label, _)| {
                self.insns[nop_idx + 1..]
                    .iter()
                    .any(|i| matches!(i, Insn::Label(found) if found == label))
            })
        {
            self.insns.remove(nop_idx);
        }
        self.insns.push(insn);
    }

    /// Whether the most recently emitted non-label instruction is `pop` or `pop2`.
    pub fn last_real_is_pop(&self) -> bool {
        self.insns
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| matches!(insn, Insn::Op(op::POP | op::POP2)))
    }

    /// Whether at least one real instruction has been emitted since the most recent line entry.
    /// Whether the value on top of the stack is an object just made (`new C; dup; ..; invokespecial
    /// C.<init>`, then only `nop`s), which is never null.
    pub fn top_is_new_object(&self) -> bool {
        matches!(
            self.insns
                .iter()
                .rev()
                .find(|insn| !matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP))),
            Some(Insn::Method(op::INVOKESPECIAL, _, name, _, _)) if name == "<init>"
        )
    }

    /// Whether the value that ends the code so far is the load of a local that kotlinc's bytecode
    /// nullability analysis knows is not null: a parameter checked by `checkNotNullParameter`, a
    /// value tested by `dup; ifnull` before it is stored, or a copy of either. Only locals stored
    /// once are followed.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    // (derived from kotlinc output: `o?.let { t } ?: ""` jumps over the elvis's test, `o?.let {
    // foo(t) } ?: ""` keeps it)
    pub fn top_is_non_null_local(&self) -> bool {
        let real = |insn: &Insn| !matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP));
        let Some(mut end) = self.insns.iter().rposition(real) else {
            return false;
        };
        for _ in 0..8 {
            // A `checkcast` passes the value on unchanged: `(x as String?)` of a known non-null `x` is
            // not null (derived from kotlinc output, `(x as String?) ?: error("c")` with `x: Any`
            // parameter folds to `aload; checkcast`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/NullabilityInterpreter.kt:unaryOperation
            if let Insn::Type(op::CHECKCAST, _) = self.insns[end] {
                let Some(before) = self.insns[..end].iter().rposition(real) else {
                    return false;
                };
                end = before;
            }
            let Insn::Var(op::ALOAD, slot) = self.insns[end] else {
                return false;
            };
            let stores: Vec<usize> = self.insns[..end]
                .iter()
                .enumerate()
                .filter(|(_, insn)| matches!(insn, Insn::Var(op::ASTORE, s) if *s == slot))
                .map(|(at, _)| at)
                .collect();
            match stores.as_slice() {
                [] => {
                    return self.insns[..end].windows(3).any(|w| {
                        matches!(&w[0], Insn::Var(op::ALOAD, s) if *s == slot)
                            && matches!(&w[2], Insn::Method(op::INVOKESTATIC, owner, name, ..)
                                if owner == "kotlin/jvm/internal/Intrinsics"
                                    && name == "checkNotNullParameter")
                    });
                }
                [store] => {
                    let Some(before) = self.insns[..*store].iter().rposition(real) else {
                        return false;
                    };
                    match &self.insns[before] {
                        // A value stored after its own `dup; ifnull` is known not null only in the
                        // method's own code: inside an inlined lambda's body (`m.let { raw?.let { r -> r }
                        // ?: path }`) kotlinc keeps the elvis's `dup; ifnonnull` (derived from kotlinc
                        // output, `flatspill15s7c` and the `w4`..`w14` probes of round 15s7c-5).
                        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:injectAssumptionsForNullCheck
                        Insn::Jump(op::IFNULL, _) => {
                            return self.lambda_scope.is_empty()
                                && before > 0
                                && matches!(self.insns[before - 1], Insn::Op(op::DUP));
                        }
                        Insn::Var(op::ALOAD, _) => end = before,
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
        false
    }

    pub fn has_insn_since_last_line(&self) -> bool {
        let Some(&(last_label, _)) = self.lines.last() else {
            return true;
        };
        !self
            .insns
            .iter()
            .rev()
            .take_while(|insn| matches!(insn, Insn::Label(_)))
            .any(|insn| matches!(insn, Insn::Label(found) if *found == last_label))
    }

    /// Removes the load of `slot` that ends the code so far, if there is one, and says whether it did.
    pub fn drop_last_load(&mut self, slot: u16) -> bool {
        if matches!(self.insns.last(), Some(Insn::Var(op::ALOAD, last)) if *last == i32::from(slot))
        {
            self.insns.pop();
            return true;
        }
        false
    }

    /// Removes the cast that ends the code so far, if there is one, and says whether it did.
    /// Drops the cast of an erased call result (`invoke` of a function value, `Object` returned)
    /// whose value is discarded: kotlinc casts a call's value only where it is used.
    pub fn drop_discarded_result_cast(&mut self) {
        let mut real = self
            .insns
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, insn)| !matches!(insn, Insn::Label(_)));
        let (Some((_, Insn::Type(op::CHECKCAST, _))), Some((_, Insn::Method(_, _, _, called, _)))) =
            (real.next(), real.next())
        else {
            return;
        };
        if called.ends_with(")Ljava/lang/Object;") {
            self.drop_checkcast();
        }
    }

    /// Removes a trailing unboxing (`checkcast Number; invokevirtual Number.intValue()`), leaving
    /// the boxed value; whether there was one.
    pub fn drop_unbox(&mut self) -> bool {
        let n = self.insns.len();
        if n >= 2
            && let (
                Insn::Type(op::CHECKCAST, cast),
                Insn::Method(op::INVOKEVIRTUAL, owner, name, ..),
            ) = (&self.insns[n - 2], &self.insns[n - 1])
            && cast == owner
            && name.ends_with("Value")
        {
            self.insns.truncate(n - 2);
            return true;
        }
        false
    }

    pub fn drop_checkcast(&mut self) -> bool {
        // The cast is the last instruction, with only labels after it.
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(self.insns[at], Insn::Type(op::CHECKCAST, _)) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    pub fn set_names(&mut self, locals: &[kt_front::fir::Local]) {
        self.var_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| matches!(local.kind, kt_front::fir::LocalKind::Var))
            .map(|(index, _)| index as LocalId)
            .collect();
        self.names = locals
            .iter()
            .enumerate()
            .map(|(index, local)| (index as LocalId, local.name.clone()))
            .collect();
        self.types = locals
            .iter()
            .enumerate()
            .map(|(index, local)| (index as LocalId, local.ty.clone()))
            .collect();
        self.shared_locals = locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.shared)
            .map(|(index, _)| index as LocalId)
            .collect();
    }

    /// The receiver of an instance method: slot 0, from the start of the method. The class of the
    /// method is then the class whose fields it reads directly.
    pub fn this_local(&mut self, class: &str, start: usize) {
        self.parameters.push(LocalVariableNode {
            name: "this".to_owned(),
            descriptor: format!("L{class};"),
            signature: None,
            start,
            end: usize::MAX,
            index: 0,
        });
        self.next_slot = 1;
        self.parameter_end = self.parameter_end.max(1);
        self.this_class = Some(class.to_owned());
        self.this_slot = Some(0);
    }

    /// A parameter that no body refers to by its id (a constructor parameter): its slot is the next
    /// free one, and it is listed in the table.
    pub fn anonymous_parameter(&mut self, name: &str, descriptor: &str, start: usize) -> u16 {
        let slot = self.skip_holes();
        self.parameters.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
        self.next_slot += width(descriptor);
        self.parameter_end = self.parameter_end.max(self.next_slot);
        slot
    }

    /// Ends the parameters of a synthetic method whose slots are temporaries (a `$default` method
    /// or constructor): its unused slots, such as the marker, stay, as JVM parameters do.
    pub fn end_parameters(&mut self) {
        self.parameter_end = self.parameter_end.max(self.next_slot);
    }

    /// Declares a parameter in the next free slot, from the start of the method.
    pub fn parameter(&mut self, id: LocalId, descriptor: &str, start: usize) {
        self.declare(id, descriptor, start, true);
    }

    /// Allocates a parameter slot without adding a `LocalVariableTable` entry (for unused `_`
    /// lambda parameters).
    pub fn unnamed_parameter(&mut self, id: LocalId, descriptor: &str) {
        let slot = self.skip_holes();
        self.slots.insert(id, (slot, descriptor.to_owned()));
        self.next_slot += width(descriptor);
        self.parameter_end = self.parameter_end.max(self.next_slot);
    }

    /// Declares a local whose value is in its slot, from `start` (after its store). Returns the slot.
    pub fn declare(&mut self, id: LocalId, descriptor: &str, start: usize, parameter: bool) -> u16 {
        let slot = self.skip_holes();
        self.slots.insert(id, (slot, descriptor.to_owned()));
        let node = LocalVariableNode {
            name: match self.names.get(&id).map(String::as_str) {
                // An unused local is named `<unused var>` in the table, as kotlinc names it.
                Some("_") => "<unused var>".to_owned(),
                Some(name) => name.to_owned(),
                None => "<local>".to_owned(),
            },
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        };
        if parameter {
            self.parameter_end = self.parameter_end.max(slot + width(descriptor));
            // A destructured lambda parameter (`<destruct>`) is not in the table.
            if node.name.starts_with('<') && node.name != "<unused var>" {
                self.next_slot += width(descriptor);
                return slot;
            }
            self.parameters.push(node);
        } else if !node.name.starts_with('<') || node.name == "<unused var>" {
            // A temporary (`<tmp>`) has no entry in the table.
            self.open.push(node);
        }
        self.next_slot += width(descriptor);
        slot
    }

    /// The slot and descriptor of a local that has been declared.
    pub fn slot_of(&self, id: LocalId) -> (u16, String) {
        self.slots
            .get(&id)
            .cloned()
            .expect("a local is declared before it is used")
    }

    /// Makes a temporary read a slot that already holds its value (a `when` over a local).
    pub fn alias(&mut self, id: LocalId, slot: u16, descriptor: &str) {
        self.slots.insert(id, (slot, descriptor.to_owned()));
    }

    /// The slot that the next local or temporary gets.
    pub fn next_slot(&self) -> u16 {
        let mut slot = self.next_slot;
        while self.reserved.contains(&slot) || self.holes.contains(&slot) {
            slot += 1;
        }
        slot
    }

    /// Opens a scope: its locals end where it is closed, and its slots are freed then.
    pub fn open_scope(&self) -> Scope {
        Scope {
            open: self.open.len(),
            slot: self.next_slot,
        }
    }

    /// Reserves the slots of a value that an inlined lambda spilled (the receiver under a `map` lambda
    /// inside a `let`). It stays occupied after the lambda and its expansion end: the locals that come
    /// later take the free slots below it, and skip it (`temporary`). Derived from kotlinc output
    /// (`letmarker15g6dw`: slot 12 kept, the next lambda's marker is 13).
    pub fn reserve_spilled(&mut self, slot: u16, width: u16) {
        self.reserved.extend(slot..slot + width);
    }

    /// Advances the first free slot past the reserved ones, and returns it.
    pub fn skip_holes(&mut self) -> u16 {
        while self.reserved.contains(&self.next_slot) || self.holes.contains(&self.next_slot) {
            self.next_slot += 1;
        }
        self.next_slot
    }

    /// Keeps the slot of a local occupied after the slots of its value's temporaries are freed: the
    /// temporaries below it (the `vararg` array of a `split("/", limit = 2)` local initializer) are
    /// freed, and the local's slot is skipped by the locals that follow until its scope ends.
    /// Derived from kotlinc output (`InspectionKt`: `parts` is slot 12, the array slot 11 is reused).
    pub fn hole_local(&mut self, slot: u16) {
        self.holes.push(slot);
    }

    /// Closes a scope at `label`: its variables end there, and its slots are free again.
    pub fn close_scope(&mut self, scope: Scope, label: usize) {
        for mut node in self.open.split_off(scope.open) {
            node.end = label;
            self.holes.retain(|slot| *slot != node.index as u16);
            self.closed.push(node);
        }
        self.next_slot = scope.slot;
    }

    /// Closes a scope whose variables that `read` does not name end at `unread`, the others at `label`.
    pub fn close_scope_split(&mut self, scope: Scope, unread: usize, label: usize, read: &[i32]) {
        for mut node in self.open.split_off(scope.open) {
            node.end = if read.contains(&node.index) {
                label
            } else {
                unread
            };
            self.holes.retain(|slot| *slot != node.index as u16);
            self.closed.push(node);
        }
        self.next_slot = scope.slot;
    }

    /// Closes the scope of an inlined lambda: its parameters (the variables that start at
    /// `parameters`) are listed after its other locals, as the table of the lambda's own method
    /// lists them.
    pub fn close_lambda_scope(&mut self, scope: Scope, label: usize, parameters: usize) {
        let mut nodes = self.open.split_off(scope.open);
        let (mut params, others): (Vec<_>, Vec<_>) =
            nodes.drain(..).partition(|node| node.start == parameters);
        let mut ordered = others;
        ordered.append(&mut params);
        for mut node in ordered {
            node.end = label;
            self.holes.retain(|slot| *slot != node.index as u16);
            self.closed.push(node);
        }
        self.next_slot = scope.slot;
    }

    /// Whether the last `checkcast` casts a value that a branch merged with a `null` (the `null` of an
    /// inline call with jumps, as `pick` returns it): kotlinc writes no line before that cast.
    pub fn cast_of_null_merge(&self) -> bool {
        let Some(cast) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Type(op::CHECKCAST, _)))
        else {
            return false;
        };
        self.insns[..cast]
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| matches!(insn, Insn::Op(op::ACONST_NULL)))
    }

    /// Drops the lines written at the labels just before the last `checkcast`.
    pub fn drop_lines_before_last_cast(&mut self) {
        let Some(cast) = self
            .insns
            .iter()
            .rposition(|insn| matches!(insn, Insn::Type(op::CHECKCAST, _)))
        else {
            return;
        };
        let labels: Vec<usize> = self.insns[..cast]
            .iter()
            .rev()
            .map_while(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect();
        self.lines.retain(|(label, _)| !labels.contains(label));
    }

    /// Moves the end of the variables that end at the labels just before instruction `nop` to `label`.
    pub fn extend_scope_ends_to(&mut self, nop: usize, label: usize) {
        let mut ends = Vec::new();
        let mut at = nop;
        while at > 0 {
            match self.insns[at - 1] {
                Insn::Label(found) => ends.push(found),
                _ => break,
            }
            at -= 1;
        }
        for node in self.closed.iter_mut() {
            if ends.contains(&node.end) {
                node.end = label;
            }
        }
    }

    /// Sets the first free slot (an inlined lambda's frame that starts below the body's
    /// reserved locals).
    pub fn set_next_slot(&mut self, slot: u16) {
        self.next_slot = slot;
    }

    pub fn save_slots(&self) -> u16 {
        self.next_slot()
    }

    pub fn free_temporaries(&mut self, saved: u16) {
        self.next_slot = saved;
    }

    /// The code of a lambda's method: the same owner and local names, and no slots or lambdas yet.
    /// The `this` of the enclosing class is read through `this_slot`, which the lambda sets when it
    /// captures `this`.
    /// The base of the marker of the next inline lambda: the enclosing inline lambda's marker, or the
    /// method (`MainKt$f`), followed by the local that the value initializes, if any.
    pub fn marker_base(&self) -> String {
        let outer = match self.marker_scope.last() {
            Some(scope) => scope.clone(),
            None if !self.frames.is_empty() => format!(
                "{}${}",
                self.callee_owner.rsplit('/').next().unwrap_or_default(),
                self.callee
            ),
            None => {
                let name = if self.is_lambda {
                    // The class name kotlinc invents for the lambda, when kt_front numbered it.
                    self.invented
                        .clone()
                        .unwrap_or_else(|| lambda_class_name(&self.function_name))
                } else {
                    self.accessor_marker
                        .clone()
                        .unwrap_or_else(|| self.function_name.clone())
                };
                // A constructor (its superclass call, an `init` block) names its local classes in
                // the class's own scope (`FormField$1`, not `FormField$_init_$1`).
                // (derived from kotlinc output: `FormField$1$1`, `C$1` in an `init` block)
                let name = name
                    .strip_prefix("_init_")
                    .map_or(name.as_str(), |rest| rest.trim_start_matches('$'));
                let owner = self.owner.rsplit('/').next().unwrap_or_default();
                if name.is_empty() {
                    owner.to_owned()
                } else {
                    format!("{owner}${name}")
                }
            }
        };
        match &self.marker_local {
            Some(local) => format!("{outer}${local}"),
            None => outer,
        }
    }

    /// The suffix of the next marker of the base, and its number. The method's own markers without a
    /// local are numbered together with its lambdas; the others are numbered within their base.
    /// The marker of an inline lambda whose number the front end gave (`local_number`, counted per
    /// enclosing name, so that overloads of one name share it, as kotlinc's
    /// `InventNamesForLocalClasses` counts); other lambdas are numbered here.
    pub fn next_marker_for(&mut self, local_number: u32) -> (String, u32) {
        if local_number != 0
            && self.marker_scope.is_empty()
            && self.marker_local.is_none()
            && self.frames.is_empty()
            && !self.is_lambda
        {
            let base = self.marker_base();
            self.method_markers = self.method_markers.max(local_number);
            return (format!("{base}${local_number}"), local_number);
        }
        self.next_marker()
    }

    pub fn next_marker(&mut self) -> (String, u32) {
        let pending = self.pending_marker();
        self.number_marker(&pending)
    }

    /// The base and depth of the marker of an inline lambda that is inlined now. `number_marker`
    /// numbers it later, when the lambda is called in the body.
    pub fn pending_marker(&self) -> PendingMarker {
        PendingMarker {
            base: self.marker_base(),
            top: self.marker_scope.is_empty()
                && self.marker_local.is_none()
                && self.frames.is_empty(),
            depth: self.frames.len(),
        }
    }

    /// The number of a marker, taken when its lambda is called. kotlinc numbers the markers in the
    /// order the lambdas are called in the body: `preferred`'s `forEach` marker `$1`, then `match`
    /// `$2` and `by` `$3` (derived from kotlinc output: `accepting15s8b`).
    pub fn number_marker(&mut self, pending: &PendingMarker) -> (String, u32) {
        if pending.top {
            // The method's counter and the counter of its base are one: a `forEach` marker opened in the
            // body of an inline function named as the method takes the number before its lambda's.
            let base_count = self
                .marker_counts
                .get(&pending.base)
                .or_else(|| self.top_marker_counts.get(&pending.base))
                .copied()
                .unwrap_or(0);
            self.method_markers = self.method_markers.max(base_count) + 1;
            self.marker_counts
                .insert(pending.base.clone(), self.method_markers);
            self.top_marker_counts
                .insert(pending.base.clone(), self.method_markers);
            return (
                format!("{}${}", pending.base, self.method_markers),
                self.method_markers,
            );
        }
        // In an expansion of an inline function, the markers are numbered within its base, with a `$iv` per depth.
        let ivs = "$iv".repeat(pending.depth);
        let count = self.marker_counts.entry(pending.base.clone()).or_insert(0);
        *count += 1;
        (format!("{}${count}{ivs}", pending.base), *count)
    }

    pub fn lambda_child(&self, name: &str) -> Code<'a> {
        Code {
            owner: self.owner.clone(),
            function_name: name.to_owned(),
            class_scope: Some(
                self.class_scope
                    .clone()
                    .unwrap_or_else(|| self.function_name.clone()),
            ),
            scope_enclosing: Some(self.scope_enclosing.clone().unwrap_or_else(|| {
                Some((
                    self.enclosing_method
                        .clone()
                        .unwrap_or_else(|| self.function_name.clone()),
                    self.function_descriptor.clone(),
                ))
            })),
            is_lambda: true,
            types: self.types.clone(),
            shared_locals: self.shared_locals.clone(),
            names: self.names.clone(),
            this_class: self.this_class.clone(),
            outer_field: self.outer_field.clone(),
            receiver_name: self.receiver_name.clone(),
            reified: self.reified.clone(),
            // The classes made in a lambda's body (a callable reference's class) are in the scope of
            // the enclosing function's type parameters, which their `Signature`s name.
            type_names: self.type_names.clone(),
            file: self.file,
            ..Code::default()
        }
    }

    /// Declares a captured local as a parameter of a lambda: its table name is the captured
    /// value's (`$name`), and it is in the next free slot from `start`.
    pub fn captured_parameter(
        &mut self,
        id: LocalId,
        name: String,
        descriptor: &str,
        start: usize,
    ) -> u16 {
        let slot = self.skip_holes();
        self.captured_parameters.insert(id);
        self.slots.insert(id, (slot, descriptor.to_owned()));
        self.parameters.push(LocalVariableNode {
            name,
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
        self.next_slot += width(descriptor);
        slot
    }

    /// Names a slot that was allocated with `temporary`: a local variable of the table, from `start`
    /// to the end of the method.
    pub fn name_local(&mut self, name: &str, descriptor: &str, slot: u16, start: usize) {
        self.open.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        });
    }

    /// Reserves `count` slots after the slots in use, and returns the first of them.
    pub fn reserve(&mut self, count: u32) -> u32 {
        let base = u32::from(self.skip_holes());
        self.next_slot += count as u16;
        base
    }

    /// The slots at or after `base` that a local keeps over a freed temporary below it
    /// (`hole_local`), in order: an inline call's frame from `base` skips them.
    pub fn holes_from(&self, base: u16) -> Vec<u16> {
        let mut holes: Vec<u16> = self
            .holes
            .iter()
            .copied()
            .filter(|slot| *slot >= base)
            .collect();
        holes.sort_unstable();
        holes
    }

    /// Advances the first free slot past `count` more slots of a frame that skips `holes`.
    pub fn reserve_more(&mut self, count: u16) {
        self.next_slot += count;
    }

    /// Adds a local variable whose range has ended, to the table in the order of its ending.
    pub fn push_closed(&mut self, node: LocalVariableNode) {
        self.closed.push(node);
    }

    /// The number of closed local table entries written so far.
    pub(crate) fn closed_count(&self) -> usize {
        self.closed.len()
    }

    /// Moves the slot of each closed entry written from `from` on, as a wide unboxed local moves the slots above
    /// it (`library.rs`'s `shift_past`).
    pub(crate) fn shift_closed_slots_from(&mut self, from: usize, shift: impl Fn(i32) -> i32) {
        for node in &mut self.closed[from..] {
            node.index = shift(node.index);
        }
    }

    /// Declares a local that is in `slot`, from `start` (after its store), with the name of the
    /// local.
    pub fn declare_at(&mut self, id: LocalId, descriptor: &str, slot: u16, start: usize) {
        self.slots.insert(id, (slot, descriptor.to_owned()));
        let name = self
            .names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "<local>".to_owned());
        // A temporary (`<destruct>`, a destructured parameter) has no name in the table.
        if name.starts_with('<') {
            return;
        }
        let node = LocalVariableNode {
            name,
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end: usize::MAX,
            index: i32::from(slot),
        };
        self.open.push(node);
    }

    /// Allocates a temporary of the given descriptor; it is freed by the enclosing scope.
    pub fn temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.skip_holes();
        self.next_slot += width(descriptor);
        self.frame_high = self.frame_high.max(slot + width(descriptor) - 1);
        slot
    }

    /// The slot of an inline marker: a temporary that does not count in `frame_high`.
    pub fn marker_temporary(&mut self) -> u16 {
        let slot = self.skip_holes();
        self.next_slot += 1;
        slot
    }

    /// The slot of an inline call's result temporary in an inlined lambda: the highest slot of a value
    /// used so far in the method, when that is above the first free slot. Derived from kotlinc output
    /// (`spillslot15s2`/`spillgrow15s2a`: `map` result in slot 20 after `mapTo`'s spill in slot 20, where
    /// the lambda's parameter in slot 19 is free; `ServerFilters$Cors`: result 22 after the spill in 22).
    pub fn result_temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.skip_holes().max(self.frame_high);
        let size = width(descriptor);
        self.next_slot = slot + size;
        self.frame_high = self.frame_high.max(slot + size - 1);
        slot
    }

    /// The slot of a value spilled under an inlined lambda: a slot that an earlier lambda's spill keeps
    /// (`reserve_spilled`) is taken again, which other temporaries skip (derived from kotlinc output:
    /// `run { map { }.map { } }` spills both maps' destinations in slot 11, while `filterNot`'s
    /// marker after a `map` skips the kept slot, `letmarker15g6dw`).
    pub fn spill_temporary(&mut self, descriptor: &str) -> u16 {
        let slot = self.next_slot;
        let width = width(descriptor);
        if (slot..slot + width)
            .all(|taken| self.reserved.contains(&taken) && !self.holes.contains(&taken))
        {
            self.next_slot += width;
            return slot;
        }
        self.temporary(descriptor)
    }

    pub fn set_loop(&mut self, key: u32, continue_label: usize, break_label: usize) {
        self.loops.insert(key, (continue_label, break_label));
    }

    pub fn loop_labels(&self, key: u32) -> Result<(usize, usize), String> {
        self.loops
            .get(&key)
            .copied()
            .ok_or_else(|| "a jump out of a loop is not lowered yet".to_owned())
    }

    /// The code, whose variables end at the label `end` (the end of the method) unless their scope
    /// closed before. The table lists the closed scopes first, then the open locals, then the
    /// parameters, as kotlinc writes it.
    /// Removes the `nop` that ends the code so far, if there is one, and says whether it did.
    pub fn drop_last_nop(&mut self) -> bool {
        // The labels after the `nop` (the end of its expansion) stay where they are.
        let Some(at) = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        else {
            return false;
        };
        if matches!(self.insns[at], Insn::Op(op::NOP)) {
            self.insns.remove(at);
            return true;
        }
        false
    }

    /// The number of instructions so far, which names the place of the next one.
    pub fn insn_count(&self) -> usize {
        self.insns.len()
    }

    /// Records that an inline lambda's marker is at a slot.
    pub fn note_marker(&mut self, slot: u16) {
        self.marker_max = self.marker_max.max(slot);
    }

    /// kotlinc's temporary-value elimination for the store at `store`: when the next instruction
    /// (after labels that no jump goes to, and `nop`s) loads the stored slot, and nothing reads the
    /// slot again before it is written, both go and the value stays on the stack.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
    pub fn eliminate_temporary(&mut self, store: usize, allow_swap: bool) -> bool {
        let Some(Insn::Var(store_opcode, slot)) = self.insns.get(store).cloned() else {
            return false;
        };
        if !(op::ISTORE..=op::ASTORE).contains(&store_opcode) {
            return false;
        }
        let load_opcode = store_opcode - (op::ISTORE - op::ILOAD);
        let targets: HashSet<usize> = self
            .insns
            .iter()
            .flat_map(|insn| match insn {
                Insn::Jump(_, label) => vec![*label],
                Insn::TableSwitch {
                    default, labels, ..
                }
                | Insn::LookupSwitch {
                    default, labels, ..
                } => std::iter::once(*default)
                    .chain(labels.iter().copied())
                    .collect(),
                _ => Vec::new(),
            })
            .chain(self.handlers.iter().map(|handler| handler.handler))
            .collect();
        // A line entry between the store and another load keeps the temporary from becoming a
        // `swap` (derived from kotlinc output: `?.let(lookup)` on a line of its own stores the
        // receiver, marks the line, then loads `lookup` and the receiver).
        let line_labels: HashSet<usize> = self.lines.iter().map(|&(label, _)| label).collect();
        let mut lined = false;
        let mut load = store + 1;
        while let Some(insn) = self.insns.get(load) {
            match insn {
                Insn::Label(label) if !targets.contains(label) => {
                    lined |= line_labels.contains(label);
                }
                Insn::Op(op::NOP | OPTIONAL_NOP) => {}
                _ => break,
            }
            load += 1;
        }
        // `astore t; aload x; aload t` is `aload x; swap`.
        let mut swap_after: Option<usize> = None;
        if allow_swap
            && !lined
            && store_opcode == op::ASTORE
            && matches!(self.insns.get(load), Some(Insn::Var(op::ALOAD, x)) if *x != slot)
            && matches!(self.insns.get(load + 1), Some(Insn::Var(op::ALOAD, s)) if *s == slot)
        {
            swap_after = Some(load);
            load += 1;
        }
        if !matches!(self.insns.get(load), Some(Insn::Var(opcode, s)) if *opcode == load_opcode && *s == slot)
        {
            return false;
        }
        for insn in &self.insns[load + 1..] {
            match insn {
                Insn::Var(opcode, s) if *s == slot => {
                    if (op::ILOAD..=op::ALOAD).contains(opcode) {
                        return false;
                    }
                    break;
                }
                Insn::Iinc(s, _) if *s == slot => return false,
                _ => {}
            }
        }
        if let Some(at) = swap_after {
            // The load of `t` becomes the `swap`.
            self.insns[load] = Insn::Op(op::SWAP);
            let _ = at;
            self.insns.remove(store);
            let shift = |index: usize| if index > store { index - 1 } else { index };
            for site in self
                .spill_sites
                .iter_mut()
                .chain(self.inner_spills.iter_mut())
            {
                site.0 = shift(site.0);
            }
            self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
            return true;
        }
        self.insns.remove(load);
        self.insns.remove(store);
        let shift = |index: usize| {
            if index > load {
                index - 2
            } else if index > store {
                index - 1
            } else {
                index
            }
        };
        for site in self
            .spill_sites
            .iter_mut()
            .chain(self.inner_spills.iter_mut())
        {
            site.0 = shift(site.0);
        }
        self.trailing_inline_only_nop = self.trailing_inline_only_nop.map(shift);
        true
    }

    /// Whether the value on top of the stack is known not to be null on every path that reaches
    /// the end of the code, as kotlinc's nullability analysis knows it: a new object, a string
    /// constant, a local whose last store is one of those, or a local read where its `ifnonnull`
    /// test jumped (`getOrPut(k) { N() }`'s merged value). Straight-line paths only.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    pub fn stack_top_not_null(&self) -> bool {
        let insns = &self.insns;
        let skippable =
            |insn: &Insn| matches!(insn, Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP));
        let jumps_to = |label: usize| -> Vec<usize> {
            insns
                .iter()
                .enumerate()
                .filter(|(_, insn)| matches!(insn, Insn::Jump(_, target) if *target == label))
                .map(|(at, _)| at)
                .collect()
        };
        // The producers of the value at `end` (exclusive): the fallthrough one and those of the
        // `goto`s to the labels passed on the way back.
        fn producers(
            insns: &[Insn],
            end: usize,
            skippable: &dyn Fn(&Insn) -> bool,
            jumps_to: &dyn Fn(usize) -> Vec<usize>,
        ) -> Option<Vec<usize>> {
            let mut at = end;
            let mut found = Vec::new();
            while at > 0 {
                at -= 1;
                let insn = &insns[at];
                if let Insn::Label(label) = insn {
                    for jump in jumps_to(*label) {
                        if !matches!(insns[jump], Insn::Jump(op::GOTO, _)) {
                            return None;
                        }
                        let before = insns[..jump].iter().rposition(|insn| !skippable(insn))?;
                        found.push(before);
                    }
                    continue;
                }
                if skippable(insn) {
                    continue;
                }
                if matches!(insn, Insn::Jump(op::GOTO, _)) {
                    return Some(found);
                }
                found.push(at);
                return Some(found);
            }
            None
        }
        fn not_null(
            insns: &[Insn],
            at: usize,
            skippable: &dyn Fn(&Insn) -> bool,
            jumps_to: &dyn Fn(usize) -> Vec<usize>,
        ) -> bool {
            match &insns[at] {
                Insn::Ldc(kt_asm::symbols::Constant::String(_)) => true,
                Insn::Method(op::INVOKESPECIAL, _, name, _, _) if name == "<init>" => true,
                Insn::Var(op::ALOAD, slot) => {
                    // Reached only from `aload slot; ifnonnull` jumps (after an unconditional
                    // jump), or after the last store of a known value.
                    let start = insns[..at]
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)));
                    let labels: Vec<usize> = insns[start.map_or(0, |s| s + 1)..at]
                        .iter()
                        .filter_map(|insn| match insn {
                            Insn::Label(label) => Some(*label),
                            _ => None,
                        })
                        .collect();
                    let entries: Vec<usize> = labels.iter().flat_map(|l| jumps_to(*l)).collect();
                    let unreachable_before = start.is_some_and(|s| {
                        matches!(
                            insns[s],
                            Insn::Jump(op::GOTO, _) | Insn::Op(op::ARETURN | op::ATHROW)
                        )
                    });
                    if unreachable_before && !entries.is_empty() {
                        return entries.iter().all(|jump| {
                            matches!(insns[*jump], Insn::Jump(op::IFNONNULL, _))
                                && insns[..*jump]
                                    .iter()
                                    .rposition(|insn| !skippable(insn))
                                    .is_some_and(|b| matches!(insns[b], Insn::Var(op::ALOAD, s) if s == *slot))
                        });
                    }
                    if !entries.is_empty() {
                        return false;
                    }
                    // The last store of the slot, on straight-line code.
                    let mut back = at;
                    while back > 0 {
                        back -= 1;
                        match &insns[back] {
                            Insn::Label(label) if !jumps_to(*label).is_empty() => return false,
                            Insn::Jump(..)
                            | Insn::TableSwitch { .. }
                            | Insn::LookupSwitch { .. } => {
                                return false;
                            }
                            Insn::Var(op::ASTORE, s) if s == slot => {
                                return insns[..back]
                                    .iter()
                                    .rposition(|insn| !skippable(insn))
                                    .is_some_and(|b| {
                                        !matches!(insns[b], Insn::Var(op::ALOAD, _))
                                            && not_null(insns, b, skippable, jumps_to)
                                    });
                            }
                            _ => {}
                        }
                    }
                    false
                }
                _ => false,
            }
        }
        match producers(insns, insns.len(), &skippable, &jumps_to) {
            Some(found) if !found.is_empty() => found
                .into_iter()
                .all(|at| not_null(insns, at, &skippable, &jumps_to)),
            _ => false,
        }
    }

    /// A `nop` that kotlinc writes before its cleanup (the end of an inlined lambda or of an inline
    /// body's `return`), which `finish` keeps only where the debugger needs it.
    /// Moves the line just written (its label, last) before the labels that precede it, right after
    /// the last instruction.
    pub fn move_line_before_labels(&mut self) {
        let Some(Insn::Label(label)) = self.insns.last().cloned() else {
            return;
        };
        let at = self
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            .map_or(0, |at| at + 1);
        self.insns.pop();
        self.insns.insert(at, Insn::Label(label));
    }

    pub fn optional_nop(&mut self) {
        self.insns.push(Insn::Op(OPTIONAL_NOP));
    }

    pub fn finish(self, end: usize) -> CodeNode {
        let mut locals = self.closed;
        for mut node in self.open.into_iter().chain(self.parameters) {
            node.end = end;
            locals.push(node);
        }

        // The spilled values of the top-level inline calls take the slots after the highest marker of
        // the method, and after every other local, as kotlinc's `FixStackMethodTransformer` numbers
        // them from the method's `maxLocals`.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
        // The inlined lambda bodies are renumbered first, as kotlinc's inliner does when it copies
        // them (`LocalVariablesSorter`); the widened boxes shift every slot above them afterwards,
        // in the whole method (`RedundantBoxingMethodTransformer.buildVariablesRemapping`), so a body
        // before the box keeps the hole the shift makes.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:buildVariablesRemapping
        let spill_indices: std::collections::HashSet<usize> = self
            .spill_sites
            .iter()
            .chain(&self.late_sites)
            .map(|(index, _)| *index)
            .collect();
        let shift = wide_box_shift(&self.wide_boxes);
        // kotlinc's `maxLocals` counts the inlined frames as they were before the lambda bodies were
        // renumbered.
        let max_locals = self
            .insns
            .iter()
            .enumerate()
            .filter(|(index, _)| !spill_indices.contains(index))
            .filter_map(|(_, insn)| match insn {
                Insn::Var(opcode, slot) => Some(
                    shift(*slot) as u16
                        + if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                            2
                        } else {
                            1
                        },
                ),
                Insn::Iinc(slot, _) => Some(shift(*slot) as u16 + 1),
                _ => None,
            })
            .chain(locals.iter().map(|local| {
                shift(local.index) as u16
                    + if matches!(local.descriptor.as_str(), "J" | "D") {
                        2
                    } else {
                        1
                    }
            }))
            .max()
            .unwrap_or(0);
        let line_labels: HashSet<usize> = self.lines.iter().map(|&(label, _)| label).collect();
        let (insns, locals, remap) = renumber_lambda_bodies(
            self.insns,
            locals,
            &self.renumber_regions,
            &line_labels,
            &spill_indices,
            &self.inner_spills,
            &self.wide_boxes,
        );
        let mut spill_sites = self.spill_sites;
        let mut late_sites = self.late_sites;
        for site in spill_sites.iter_mut().chain(late_sites.iter_mut()) {
            site.0 = remap.get(site.0).copied().unwrap_or(site.0);
        }
        let (mut insns, locals) = widen_wide_boxes(insns, locals, &shift);
        // The body's locals are numbered by now: the top-level spills start above them too.
        let renumbered_max = insns
            .iter()
            .enumerate()
            .filter(|(index, _)| !spill_sites.iter().any(|(site, _)| site == index))
            .filter_map(|(_, insn)| match insn {
                Insn::Var(opcode, slot) => {
                    Some(*slot as u16 + if wide_op(*opcode) { 2 } else { 1 })
                }
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let spill_base = (self.marker_max + 1).max(max_locals).max(renumbered_max);
        let mut spill_end = spill_base;
        for (index, offset) in &spill_sites {
            if let Insn::Var(opcode, slot) = &mut insns[*index] {
                *slot = i32::from(spill_base + offset);
                let wide = matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE);
                spill_end = spill_end.max(spill_base + offset + if wide { 2 } else { 1 });
            }
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/UninitializedStoresProcessor.kt:run
        for (index, offset) in &late_sites {
            if let Insn::Var(_, slot) = &mut insns[*index] {
                *slot = i32::from(spill_end + offset);
            }
        }
        // The spill sites are instruction indices, so the `nop`s go after they are rewritten.
        let insns = remove_box_unbox(insns);
        let (insns, locals) = remove_boxed_locals(insns, locals, self.parameter_end);
        let insns = remove_null_casts(insns);
        let insns = simplify_known_safe_call_patterns(insns, &self.lines, &self.handlers);
        let insns = fold_constant_locals(insns, self.parameter_end);
        let insns = optimize_temporary_vals(insns, &locals, &self.handlers, self.parameter_end);
        let insns = remove_new_object_null_tests(insns, &locals);
        let (insns, locals) = remove_unused_local_variables(insns, locals, self.parameter_end);
        let (insns, lines, handlers) = eliminate_dead_code(insns, self.lines, self.handlers);
        let insns = remove_redundant_gotos(insns, &lines);
        let (insns, lines, handlers) = eliminate_dead_code(insns, lines, handlers);
        let lines = drop_duplicate_lines(&insns, lines);
        let insns = remove_redundant_nops(insns, &lines, &locals, &handlers);
        let insns = negate_jumps_over_gotos(insns);
        // kotlinc's redundant-cast elimination runs last, and not in a method with a reified marker.
        let insns = if self.reified_marker {
            insns
        } else {
            crate::redundant_cast::remove_redundant_checkcasts(
                insns,
                &locals,
                &handlers,
                &lines,
                self.parameter_end,
            )
        };
        CodeNode {
            label_count: self.label_count,
            insns,
            handlers,
            lines,
            locals,
        }
    }

    pub fn push_int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insn(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insn(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insn(Insn::Ldc(Constant::Int(value))),
        }
    }

    pub fn load(&mut self, descriptor: &str, slot: u16) {
        self.insn(Insn::Var(load_opcode(descriptor), i32::from(slot)));
    }

    pub fn store(&mut self, descriptor: &str, slot: u16) {
        // A new value of the slot is not known to be checked.
        self.checked_platform_slots.remove(&i32::from(slot));
        self.insn(Insn::Var(store_opcode(descriptor), i32::from(slot)));
    }

    /// The return of a value of this descriptor (`RETURN` for `V`).
    pub fn return_value(&mut self, descriptor: &str) {
        // The value of an `@InlineOnly` call is returned without the `nop` that ends its expansion.
        if std::mem::take(&mut self.expansion_inline_only) {
            self.drop_last_nop();
        }
        self.op(match descriptor {
            "V" => op::RETURN,
            "J" => op::LRETURN,
            "F" => op::FRETURN,
            "D" => op::DRETURN,
            d if is_primitive_int(d) => op::IRETURN,
            _ => op::ARETURN,
        });
    }
}

/// The locals of an inlined lambda's body, numbered in the order the body first uses them: kotlinc
/// inlines the lambda's own method through a `LocalVariablesSorter`, which gives each local of the
/// method a new slot when it first meets it. A body whose locals are used outside it (a slot kept
/// across it) keeps its numbers.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
fn wide_op(opcode: i32) -> bool {
    matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE)
}

/// The flag of an `inner_spills` offset of a value that `expand` spilled into a slot it reserved.
pub(crate) const EXPAND_SPILL: u16 = 0x8000;

fn renumber_lambda_bodies(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    regions: &[(usize, usize, u16)],
    line_labels: &HashSet<usize>,
    spilled: &HashSet<usize>,
    inner_spills: &[(usize, u16)],
    wide_boxes: &[u16],
) -> (Vec<Insn>, Vec<LocalVariableNode>, Vec<usize>) {
    let position = |insns: &[Insn], label: usize| {
        insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(l) if *l == label))
    };
    let wide = |opcode: i32| matches!(opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE);
    // The spills of a body are numbered before its locals are mapped: at the node's `maxLocals` (the
    // highest slot of the body's own locals, which the spills do not count) plus their offset.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/FixStackMethodTransformer.kt:transform
    let mut numbered: HashSet<usize> = HashSet::new();
    for &(start, end, base) in regions {
        let (Some(from), Some(to)) = (position(&insns, start), position(&insns, end)) else {
            continue;
        };
        let base = i32::from(base);
        let inner: HashMap<usize, u16> = inner_spills
            .iter()
            .filter(|(index, _)| (from..to).contains(index) && !numbered.contains(index))
            .copied()
            .collect();
        // The eager slots of the spills, kept when the body is not renumbered.
        let mut eager: Vec<(usize, i32)> = Vec::new();
        // Those of `expand`'s spills, whose slots the body's locals already skip (`Code::reserve`).
        let mut reserved_eager: Vec<(usize, i32)> = Vec::new();
        if !inner.is_empty() {
            let mut node_max = base;
            for (index, insn) in insns.iter().enumerate().take(to).skip(from) {
                if inner.contains_key(&index) {
                    continue;
                }
                if let Insn::Var(opcode, slot) = insn {
                    node_max = node_max.max(*slot + if wide(*opcode) { 2 } else { 1 });
                }
            }
            for (&index, &offset) in &inner {
                if let Insn::Var(_, slot) = &mut insns[index] {
                    if offset & EXPAND_SPILL == 0 {
                        eager.push((index, *slot));
                    } else {
                        reserved_eager.push((index, *slot));
                    }
                    *slot = node_max + i32::from(offset & !EXPAND_SPILL);
                }
                numbered.insert(index);
            }
        }
        // ASM's `LocalVariablesSorter.remap` keys a local by its index and its size, so a slot that
        // the body uses first for an `int` and later for a `long` gets two new slots.
        let mut mapping: HashMap<(i32, i32), i32> = HashMap::new();
        let mut next = base;
        for (index, insn) in insns.iter().enumerate().take(to).skip(from) {
            // A spilled value is numbered by `Code::finish`, not by the body's sorter.
            if spilled.contains(&index) {
                continue;
            }
            // A `Long` or `Double` result that kotlinc keeps boxed until the method is optimized
            // (`RedundantBoxingMethodTransformer`) is one slot wide when the sorter meets it: it takes
            // the slot of the lambda's parameter it is stored over (`usenested15s7`: the inner `use`'s
            // result over `it`).
            let (slot, size) = match insn {
                Insn::Var(opcode, slot)
                    if wide(*opcode)
                        && u16::try_from(*slot).is_ok_and(|slot| wide_boxes.contains(&slot)) =>
                {
                    (*slot, 1)
                }
                Insn::Var(opcode, slot) => (*slot, if wide(*opcode) { 2 } else { 1 }),
                Insn::Iinc(slot, _) => (*slot, 1),
                _ => continue,
            };
            if slot >= base && !mapping.contains_key(&(slot, size)) {
                mapping.insert((slot, size), next);
                next += size;
            }
        }
        if mapping.iter().all(|((old, _), new)| old == new) {
            continue;
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/LocalVarRemapper.kt (derived from
        // kotlinc output, letcap15s7f). A mapped slot used before the body is the outer code's. After it, only
        // a read that no store in the body's end precedes reads a value from before the body: a store starts
        // a new local there, as a later named local does.
        let is_store = |opcode: i32| {
            matches!(
                opcode,
                op::ISTORE | op::LSTORE | op::FSTORE | op::ASTORE | op::DSTORE
            )
        };
        let used_outside = insns.iter().enumerate().any(|(index, insn)| {
            if (from..to).contains(&index) || spilled.contains(&index) {
                return false;
            }
            let (slot, read) = match insn {
                Insn::Var(opcode, slot) => (*slot, !is_store(*opcode)),
                Insn::Iinc(slot, _) => (*slot, true),
                _ => return false,
            };
            if !(mapping.contains_key(&(slot, 1)) || mapping.contains_key(&(slot, 2))) {
                return false;
            }
            index < from
                || (read
                    && !insns[to..index].iter().any(|other| {
                        matches!(other, Insn::Var(opcode, s) if *s == slot && is_store(*opcode))
                    }))
        });
        let label_inside = |insns: &[Insn], label: usize| {
            position(insns, label).is_some_and(|at| at >= from && at <= to)
        };
        let local_size = |local: &LocalVariableNode| {
            if matches!(local.descriptor.as_str(), "J" | "D") {
                2
            } else {
                1
            }
        };
        // An outer local counts only when it is live over the body (it starts before it and ends after its start).
        let local_outside = locals.iter().any(|local| {
            mapping.contains_key(&(local.index, local_size(local)))
                && !label_inside(&insns, local.start)
                && position(&insns, local.start).is_some_and(|at| at < from)
                && position(&insns, local.end).is_none_or(|at| at > from)
        });
        if used_outside || local_outside {
            for &(index, slot) in &reserved_eager {
                if let Insn::Var(_, at) = &mut insns[index] {
                    *at = slot;
                }
            }
            for &(index, slot) in &eager {
                if let Insn::Var(_, at) = &mut insns[index] {
                    *at = slot;
                }
                // The spill stays the inner body's: an outer body maps it as one of its locals.
            }
            // The body keeps its numbers: a spill then holds its slot from its store on, and the
            // locals stored after it at or above that slot move up by its width, as if it had been
            // reserved when it was made.
            let placed: HashSet<usize> = eager.iter().map(|&(index, _)| index).collect();
            let mut stores: Vec<(usize, i32, i32)> = eager
                .iter()
                .filter_map(|&(index, slot)| match insns[index] {
                    Insn::Var(opcode, _) if is_store(opcode) => {
                        Some((index, slot, if wide(opcode) { 2 } else { 1 }))
                    }
                    _ => None,
                })
                .collect();
            stores.sort();
            // A later spill in a slot already held takes it again (`Code::spill_temporary`).
            let mut held: HashSet<i32> = HashSet::new();
            stores.retain(|&(_, slot, _)| held.insert(slot));
            let mut shifts: HashMap<usize, i32> = HashMap::new();
            let mut local_shifts: HashMap<usize, i32> = HashMap::new();
            for &(store, slot, size) in &stores {
                for (index, insn) in insns.iter().enumerate().take(to).skip(store + 1) {
                    if placed.contains(&index) {
                        continue;
                    }
                    if let Insn::Var(_, at) | Insn::Iinc(at, _) = insn
                        && *at >= slot
                    {
                        *shifts.entry(index).or_default() += size;
                    }
                }
                for (at, local) in locals.iter().enumerate() {
                    if local.index >= slot
                        && position(&insns, local.start).is_some_and(|p| p > store && p < to)
                    {
                        *local_shifts.entry(at).or_default() += size;
                    }
                }
            }
            for (index, shift) in shifts {
                if let Insn::Var(_, at) | Insn::Iinc(at, _) = &mut insns[index] {
                    *at += shift;
                }
            }
            for (at, shift) in local_shifts {
                locals[at].index += shift;
            }
            continue;
        }
        for (index, insn) in insns.iter_mut().enumerate().take(to).skip(from) {
            if spilled.contains(&index) {
                continue;
            }
            match insn {
                Insn::Var(opcode, slot) => {
                    let boxed = u16::try_from(*slot).is_ok_and(|slot| wide_boxes.contains(&slot));
                    let size = if wide(*opcode) && !boxed { 2 } else { 1 };
                    if let Some(new) = mapping.get(&(*slot, size)) {
                        *slot = *new;
                    }
                }
                Insn::Iinc(slot, _) => {
                    if let Some(new) = mapping.get(&(*slot, 1)) {
                        *slot = *new;
                    }
                }
                _ => {}
            }
        }
        for local in &mut locals {
            if let Some(new) = mapping.get(&(local.index, local_size(local)))
                && label_inside(&insns, local.start)
            {
                local.index = *new;
            }
        }
    }
    // The end labels mark nothing else: they go, so that the passes after see the body's value next
    // to what follows it.
    let ends: HashSet<usize> = regions
        .iter()
        .map(|&(_, end, _)| end)
        .filter(|end| {
            !line_labels.contains(end)
                && !locals
                    .iter()
                    .any(|local| local.start == *end || local.end == *end)
                && !insns
                    .iter()
                    .any(|insn| matches!(insn, Insn::Jump(_, target) if target == end))
        })
        .collect();
    // The old index of each kept instruction, for the spill sites recorded by index.
    let mut remap = Vec::with_capacity(insns.len());
    let mut kept = 0;
    for insn in &insns {
        remap.push(kept);
        if !matches!(insn, Insn::Label(label) if ends.contains(label)) {
            kept += 1;
        }
    }
    insns.retain(|insn| !matches!(insn, Insn::Label(label) if ends.contains(label)));
    (insns, locals, remap)
}

/// The slots that no instruction and no table entry uses are left out, and the slots above them
/// move down (a temporary whose store and load were folded leaves its slot unused). The parameters'
/// slots are always used.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
/// kotlinc's removal of a temporary stored and loaded once with nothing in between but line numbers,
/// `nop`s and labels that no jump reaches (`astore t; aload t` of a safe call's receiver after the
/// safe-call simplification): the value stays on the stack. Only a safe call's reference receiver
/// with no local variable entry is handled.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:optimizeTemporaryVals
fn optimize_temporary_vals(
    insns: Vec<Insn>,
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
    parameter_end: u16,
) -> Vec<Insn> {
    let mut targets: HashSet<usize> = HashSet::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, target) => {
                targets.insert(*target);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                targets.insert(*default);
                targets.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    for handler in handlers {
        targets.insert(handler.handler);
    }
    let mut uses: HashMap<i32, Vec<usize>> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Var(opcode, slot) => {
                uses.entry(*slot).or_default().push(index);
                if matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE) {
                    uses.entry(*slot + 1).or_default().push(index);
                }
            }
            Insn::Iinc(slot, _) => uses.entry(*slot).or_default().push(index),
            _ => {}
        }
    }
    let mut removed: HashSet<usize> = HashSet::new();
    for (slot, at) in &uses {
        if *slot < i32::from(parameter_end)
            || at.len() != 2
            || locals.iter().any(|local| local.index == *slot)
        {
            continue;
        }
        let (store, load) = (at[0], at[1]);
        if !matches!(insns[store], Insn::Var(op::ASTORE, _))
            || !matches!(insns[load], Insn::Var(op::ALOAD, _))
        {
            continue;
        }
        // Only a safe call's receiver, which the safe-call simplification left as `aload t; dup;
        // ifnull` (an inlined parameter's store, `astore t; aload t` of `by lazy`'s `getValue`, is
        // kept by kotlinc; derived from kotlinc output).
        if !matches!(insns.get(load + 1), Some(Insn::Op(op::DUP)))
            || !matches!(
                insns.get(load + 2),
                Some(Insn::Jump(op::IFNULL | op::IFNONNULL, _))
            )
        {
            continue;
        }
        let clear = insns[store + 1..load].iter().all(|insn| match insn {
            Insn::Label(label) => !targets.contains(label),
            Insn::Op(op::NOP) => true,
            _ => false,
        });
        if clear {
            removed.insert(store);
            removed.insert(load);
        }
    }
    if removed.is_empty() {
        return insns;
    }
    insns
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !removed.contains(index))
        .map(|(_, insn)| insn)
        .collect()
}

/// kotlinc's removal of the null test of a value that is known not to be null: a temporary tested
/// with `astore t; aload t; ifnull L; aload t` whose value is a new object, built there or read from
/// a local whose last store is a new object (`filter`'s or `associate`'s `destination` as the value of
/// a safe-call link or an elvis's left side). The value stays on the stack; the line entries in
/// between stay at the same place. The null path is kept only when other jumps reach it.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
fn remove_new_object_null_tests(insns: Vec<Insn>, locals: &[LocalVariableNode]) -> Vec<Insn> {
    let skippable = |insn: &Insn| {
        matches!(
            insn,
            Insn::Label(_) | Insn::Op(op::NOP | OPTIONAL_NOP) | Insn::Type(op::CHECKCAST, _)
        )
    };
    let is_init = |insn: Option<&Insn>| matches!(insn, Some(Insn::Method(op::INVOKESPECIAL, _, name, _, _)) if name == "<init>");
    let mut jumps: HashMap<usize, usize> = HashMap::new();
    for insn in &insns {
        match insn {
            Insn::Jump(_, label) => *jumps.entry(*label).or_default() += 1,
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                for label in std::iter::once(default).chain(labels.iter()) {
                    *jumps.entry(*label).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let next_real = |from: usize| -> Option<usize> {
        let mut at = from + 1;
        while let Some(insn) = insns.get(at) {
            match insn {
                Insn::Label(label) if jumps.contains_key(label) => return None,
                Insn::Label(_) => at += 1,
                _ => return Some(at),
            }
        }
        None
    };
    let label_at: HashMap<usize, usize> = insns
        .iter()
        .enumerate()
        .filter_map(|(at, insn)| match insn {
            Insn::Label(label) => Some((*label, at)),
            _ => None,
        })
        .collect();
    let mut removed: HashSet<usize> = HashSet::new();
    let known_new = |value: usize| match &insns[value] {
        insn @ Insn::Method(..) => is_init(Some(insn)),
        Insn::Var(op::ALOAD, local) => insns[..value]
            .iter()
            .rposition(|insn| matches!(insn, Insn::Var(op::ASTORE, s) if s == local))
            .is_some_and(|local_store| {
                is_init(
                    insns[..local_store]
                        .iter()
                        .rev()
                        .find(|insn| !skippable(insn)),
                )
            }),
        _ => false,
    };
    for (store, insn) in insns.iter().enumerate() {
        // A link of a chain folded into `dup`s: `dup; ifnull` of a new object goes.
        if let Insn::Op(op::DUP) = insn
            && let Some(test) = next_real(store)
            && let Insn::Jump(op::IFNULL, _) = &insns[test]
            && let Some(value) = insns[..store].iter().rposition(|insn| !skippable(insn))
            && known_new(value)
        {
            removed.extend([store, test]);
            continue;
        }
        let Insn::Var(op::ASTORE, slot) = insn else {
            continue;
        };
        let Some(load) = next_real(store) else {
            continue;
        };
        let Some(test) = next_real(load) else {
            continue;
        };
        let Some(reload) = next_real(test) else {
            continue;
        };
        let (Insn::Var(op::ALOAD, a), Insn::Jump(op::IFNULL, null), Insn::Var(op::ALOAD, b)) =
            (&insns[load], &insns[test], &insns[reload])
        else {
            continue;
        };
        if a != slot || b != slot || jumps.get(null).copied().unwrap_or(0) < 2 {
            continue;
        }
        // A slot that a named local holds here is not a temporary (a temporary may reuse the slot
        // of a local whose scope has ended).
        if locals.iter().any(|local| {
            local.index == *slot
                && label_at
                    .get(&local.start)
                    .is_none_or(|&start| start <= reload)
                && label_at.get(&local.end).is_none_or(|&end| store < end)
        }) {
            continue;
        }
        // The temporary is read nowhere else before it is stored again.
        let read_later = insns[reload + 1..]
            .iter()
            .take_while(|insn| !matches!(insn, Insn::Var(op::ASTORE, s) if s == slot))
            .any(|insn| matches!(insn, Insn::Var(op::ALOAD, s) if s == slot));
        if read_later {
            continue;
        }
        let Some(value) = insns[..store].iter().rposition(|insn| !skippable(insn)) else {
            continue;
        };
        if known_new(value) {
            removed.extend([store, load, test, reload]);
        }
    }
    if removed.is_empty() {
        return insns;
    }
    insns
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !removed.contains(index))
        .map(|(_, insn)| insn)
        .collect()
}

fn remove_unused_local_variables(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    parameter_end: u16,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let mut used = vec![true; usize::from(parameter_end)];
    let mut mark = |slot: usize, wide: bool| {
        let end = slot + 1 + usize::from(wide);
        if used.len() < end {
            used.resize(end, false);
        }
        used[slot] = true;
        if wide {
            used[slot + 1] = true;
        }
    };
    for insn in &insns {
        match insn {
            Insn::Var(opcode, slot) => mark(
                *slot as usize,
                matches!(*opcode, op::LLOAD | op::DLOAD | op::LSTORE | op::DSTORE),
            ),
            Insn::Iinc(slot, _) => mark(*slot as usize, false),
            _ => {}
        }
    }
    for local in &locals {
        mark(
            local.index as usize,
            matches!(local.descriptor.as_str(), "J" | "D"),
        );
    }
    if used.iter().all(|used| *used) {
        return (insns, locals);
    }
    let mut remapping = Vec::with_capacity(used.len());
    let mut next = 0;
    for used in &used {
        remapping.push(next);
        if *used {
            next += 1;
        }
    }
    for insn in &mut insns {
        match insn {
            Insn::Var(_, slot) | Insn::Iinc(slot, _) => *slot = remapping[*slot as usize],
            _ => {}
        }
    }
    for local in &mut locals {
        local.index = remapping[local.index as usize];
    }
    (insns, locals)
}

/// The state that a scope restores when it closes.
#[derive(Clone, Copy)]
pub struct Scope {
    open: usize,
    slot: u16,
}

fn width(descriptor: &str) -> u16 {
    match descriptor {
        "V" => 0,
        "J" | "D" => 2,
        _ => 1,
    }
}

fn is_primitive_int(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "Z" | "C" | "B" | "S")
}

pub fn load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        d if is_primitive_int(d) => op::ILOAD,
        _ => op::ALOAD,
    }
}

fn store_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "J" => op::LSTORE,
        "F" => op::FSTORE,
        "D" => op::DSTORE,
        d if is_primitive_int(d) => op::ISTORE,
        _ => op::ASTORE,
    }
}

/// Whether the type admits `null`.
/// Whether a type is nullable as the source writes it (a type parameter's `?`), which the metadata
/// records.
pub fn is_marked_nullable(ty: &Type) -> bool {
    match ty {
        Type::Class { nullable, .. } | Type::Param { nullable, .. } => *nullable,
        _ => true,
    }
}

pub fn is_nullable(ty: &Type) -> bool {
    match ty {
        Type::Class { nullable, .. } => *nullable,
        // A type parameter is nullable unless its first bound is not (an absent bound is `Any?`).
        Type::Param { id, nullable, .. } => *nullable || type_parameter_nullable(*id),
        _ => true,
    }
}

/// Whether a type parameter's values may be null: every bound may be (an absent bound is `Any?`;
/// `where T : CharSequence?, T : Comparable<T>` is not nullable).
fn type_parameter_nullable(id: TypeParamId) -> bool {
    let bounds = TYPE_PARAM_BOUNDS.with(|table| {
        table
            .borrow()
            .get(id.0 as usize)
            .cloned()
            .unwrap_or_default()
    });
    bounds.iter().all(|bound| match bound {
        Type::Class { nullable, .. } => *nullable,
        Type::Param { id, nullable, .. } => *nullable || type_parameter_nullable(*id),
        _ => true,
    })
}

thread_local! {
    /// The upper bounds of the type parameters of the module being lowered, by id. A type parameter
    /// is erased to its first bound (`Object` for `Any` or none). Set by `set_type_param_bounds`.
    static TYPE_PARAM_BOUNDS: RefCell<Vec<Vec<Type>>> = const { RefCell::new(Vec::new()) };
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
}

/// Sets the singleton classes of the module: an `object` is its own `INSTANCE`, and a companion is
/// its outer class's field (`Companion`). Each class maps to the owner and the field of its singleton.
pub fn set_object_classes(classes: HashMap<String, (String, String)>) {
    OBJECT_CLASSES.with(|table| *table.borrow_mut() = classes);
}

/// The owner and the static field that hold a singleton class's instance, if it is one.
pub fn object_singleton(internal: &str) -> Option<(String, String)> {
    OBJECT_CLASSES.with(|table| table.borrow().get(internal).cloned())
}

/// Whether a class is an `object` (its own singleton), as opposed to a companion (a field of its outer class).
pub fn is_object_class(internal: &str) -> bool {
    object_singleton(internal)
        .is_some_and(|(owner, field)| owner == internal && field == "INSTANCE")
}

/// Sets the value classes of the module: each with the descriptor of its underlying value.
pub fn set_value_classes(classes: HashMap<String, String>) {
    VALUE_CLASSES.with(|table| *table.borrow_mut() = classes);
}

/// Sets the number of type parameters of each class of the module.
pub fn set_class_type_params(counts: HashMap<String, u32>) {
    CLASS_TYPE_PARAMS.with(|table| *table.borrow_mut() = counts);
}

/// The type parameters of the classes that enclose a class (`BiDiMapping` for `BiDiMapping$Companion`): they
/// come before a member's own type parameters in the metadata's numbering.
pub fn enclosing_type_parameter_count(internal: &str) -> u32 {
    CLASS_TYPE_PARAMS.with(|table| {
        let table = table.borrow();
        let mut count = 0;
        let mut name = internal;
        while let Some((outer, _)) = name.rsplit_once('$') {
            count += table.get(outer).copied().unwrap_or(0);
            name = outer;
        }
        count
    })
}

thread_local! {
    /// Mangled module name suffix for `internal` class members (`http4k_core` or `main`).
    static MODULE_SUFFIX: std::cell::RefCell<String> = std::cell::RefCell::new("main".to_owned());
}

/// Sets the mangled module suffix used for `internal` member function names.
pub fn set_module_suffix(suffix: String) {
    MODULE_SUFFIX.with(|cell| *cell.borrow_mut() = suffix);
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

/// Sets the part class of each multifile file, by file index, and the internal names of the parts.
pub fn set_multifile_parts(
    parts: std::collections::HashMap<usize, String>,
    classes: std::collections::HashSet<String>,
) {
    MULTIFILE_PARTS.with(|cell| *cell.borrow_mut() = parts);
    MULTIFILE_PART_CLASSES.with(|cell| *cell.borrow_mut() = classes);
}

/// The JVM name of a lambda's method in `owner`: a multifile part's lambda methods are private, so
/// they take the part's simple name as suffix (`apply3$lambda$0$Util__MainKt`).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mangleMemberNameIfRequired
// (`isInvisibleInMultifilePart`: a private member of a part, lambda bodies included).
pub fn lambda_method_name(owner: &str, name: &str) -> String {
    let part = MULTIFILE_PART_CLASSES.with(|classes| classes.borrow().contains(owner));
    match owner.rsplit('/').next() {
        Some(simple) if part => format!("{name}${simple}"),
        _ => name.to_owned(),
    }
}

/// The JVM name of a built-in member whose name on the JVM differs from its Kotlin name: `removeAt(index)` of
/// a `List` is `remove(int)` (on a Java list, too), `CharSequence.get(index)` is `charAt`, and `Number.toInt()`
/// is `intValue()` (`toByte`, `toShort`, `toLong`, `toFloat` and `toDouble` alike).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt:SIGNATURE_TO_JVM_REPRESENTATION_NAME
// (`NAME_AND_SIGNATURE_TO_JVM_REPRESENTATION_NAME_MAP`: `REMOVE_AT_NAME_AND_SIGNATURE` to `remove`, `CharSequence.get(I)C`
// to `charAt`, the `Number` conversions to their `xValue`)
fn renamed_builtin_method(function: &FunctionSymbol<'_>) -> Option<&'static str> {
    if function.name == "removeAt" && matches!(function.origin, Origin::Builtin | Origin::Java) {
        return Some("remove");
    }
    let Owner::Class(owner) = &function.owner else {
        return None;
    };
    if !matches!(function.origin, Origin::Builtin) {
        return None;
    }
    match (owner.internal_name().as_str(), function.name.as_str()) {
        ("kotlin/CharSequence", "get") => Some("charAt"),
        ("kotlin/Number", "toByte") => Some("byteValue"),
        ("kotlin/Number", "toShort") => Some("shortValue"),
        ("kotlin/Number", "toInt") => Some("intValue"),
        ("kotlin/Number", "toLong") => Some("longValue"),
        ("kotlin/Number", "toFloat") => Some("floatValue"),
        ("kotlin/Number", "toDouble") => Some("doubleValue"),
        (
            "kotlin/concurrent/atomics/AtomicInt"
            | "kotlin/concurrent/atomics/AtomicLong"
            | "kotlin/concurrent/atomics/AtomicBoolean"
            | "kotlin/concurrent/atomics/AtomicReference"
            | "kotlin/concurrent/atomics/AtomicIntArray"
            | "kotlin/concurrent/atomics/AtomicLongArray"
            | "kotlin/concurrent/atomics/AtomicArray",
            _,
        ) => atomic_jvm_name(function.name.as_str()),
        _ => None,
    }
}

/// The JDK name of a member of a mapped atomic class (`AtomicInt.load()` is `AtomicInteger.get()`).
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt:NAME_AND_SIGNATURE_TO_JVM_REPRESENTATION_NAME_MAP
fn atomic_jvm_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "load" | "loadAt" => "get",
        "store" | "storeAt" => "set",
        "exchange" | "exchangeAt" => "getAndSet",
        "compareAndSetAt" => "compareAndSet",
        "compareAndExchangeAt" => "compareAndExchange",
        "fetchAndAdd" | "fetchAndAddAt" => "getAndAdd",
        "addAndFetch" | "addAndFetchAt" => "addAndGet",
        _ => return None,
    })
}

/// The JVM name of a function: its name, with the mangling suffix when a parameter is a value class
/// (`show-75PUH38`, see `mangle`) or when it is an `internal` member of a source class (`foo$mod`).
pub fn method_name(function: &FunctionSymbol<'_>) -> String {
    // A function of a library may have its JVM name in its metadata, which is final (a mangled
    // name carries its suffix already).
    if let Some(name) = &function.jvm_name {
        return name.clone();
    }
    // `String.get(index)` is `charAt` on the JVM (kotlin.String is mapped to java.lang.String).
    if function.name == "get"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
    {
        return "charAt".to_owned();
    }
    if let Some(renamed) = renamed_builtin_method(function) {
        return renamed.to_owned();
    }
    let mut name = match crate::mangle::suffix(
        function
            .receiver
            .iter()
            .chain(function.params.iter().map(|parameter| &parameter.ty)),
        &Type::unit(),
    ) {
        Some(suffix) => format!("{}-{suffix}", function.name),
        None => function.name.clone(),
    };
    // A private top-level function of a multifile part is named `name$Part` (`hidden$Util__MainKt`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mangleMemberNameIfRequired
    // (`isInvisibleInMultifilePart`: a private top-level function of a part, with the part's simple name as suffix).
    if let Origin::Source { file } = function.origin
        && !matches!(function.owner, Owner::Class(_))
        && function.visibility == kt_front::symbols::Visibility::Private
        && let Some(part) = MULTIFILE_PARTS.with(|parts| parts.borrow().get(&file).cloned())
    {
        name = format!("{name}${part}");
    }
    if matches!(function.origin, Origin::Source { .. })
        && matches!(function.owner, Owner::Class(_))
        && function.visibility == kt_front::symbols::Visibility::Internal
        && !function
            .declaration
            .is_some_and(|d| d.modifiers.has("override"))
    {
        MODULE_SUFFIX.with(|suffix| {
            name = format!("{name}${}", suffix.borrow());
        });
    }
    name
}

/// The underlying descriptor of a value class of the module, if the class is one.
pub fn value_class_underlying(id: &ClassId) -> Option<String> {
    VALUE_CLASSES
        .with(|table| table.borrow().get(&id.internal_name()).cloned())
        .or_else(|| {
            kt_front::symbols::library_value_class(&id.internal_name())
                .and_then(|ty| descriptor(&ty).ok())
        })
}

/// Whether a type is a non-null value class of the module: its values are the underlying value.
pub fn is_value_class_type(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: false, .. } if value_class_underlying(id).is_some())
}

/// A value class over a primitive (`UInt`, `Duration`), whose values are the primitive. `Result` is a value
/// class over an `Object`, which is a reference like any other, so it is not one.
pub fn is_primitive_value_class(ty: &Type) -> bool {
    is_value_class_type(ty) && descriptor(ty).is_ok_and(|d| !d.starts_with(['L', '[']))
}

/// Sets the upper bounds of the type parameters of the module, by id, for their erasure.
pub fn set_type_param_bounds(params: &[kt_front::symbols::TypeParamData]) {
    TYPE_PARAM_BOUNDS.with(|table| {
        *table.borrow_mut() = params.iter().map(|param| param.bounds.clone()).collect();
    });
}

/// The erasure of a type parameter: the descriptor of its first bound that is not `Any`.
fn type_parameter_descriptor(id: TypeParamId) -> Result<String, String> {
    let bound = TYPE_PARAM_BOUNDS.with(|table| {
        table
            .borrow()
            .get(id.0 as usize)
            .and_then(|bounds| bounds.first().cloned())
    });
    match bound {
        Some(bound) if !matches!(&bound, Type::Class { id, .. } if id.internal_name() == "kotlin/Any") => {
            descriptor(&bound)
        }
        _ => Ok(OBJECT_DESCRIPTOR.to_owned()),
    }
}

/// The JVM descriptor of a value type, as far as the back end lowers types so far.
pub fn descriptor(ty: &Type) -> Result<String, String> {
    match ty {
        // A type parameter is erased to its first bound (`Object` unless declared otherwise).
        Type::Param { id, .. } => type_parameter_descriptor(*id),
        Type::Flexible(lower, _) => descriptor(lower),
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => Ok(format!(
            "[{}",
            match args.first() {
                // An `in` projection erases to `Object`, as an unknown element type does.
                Some(TypeArg::Type(Variance::In, _)) => OBJECT_DESCRIPTOR.to_owned(),
                // An `Array<Int>` holds the wrappers: `Array<T>` is a reference array, so `Integer[]` (derived
                // from kotlinc output, `arrayOf(n)` of an `Int` is `Integer[]`).
                Some(TypeArg::Type(_, element)) => {
                    let element = descriptor(element)?;
                    if element.starts_with(['L', '[']) {
                        element
                    } else {
                        crate::lambda::boxed(&element)
                    }
                }
                _ => OBJECT_DESCRIPTOR.to_owned(),
            }
        )),
        Type::Class {
            id,
            nullable: false,
            ..
        } if value_class_underlying(id).is_some() => {
            Ok(value_class_underlying(id).unwrap_or_default())
        }
        // A function type of reflection (`KFunction1<CT, String>`) is `KFunction` in the class file, as kotlinc writes it.
        Type::Class { id, .. } if is_reflect_function(id) => {
            Ok("Lkotlin/reflect/KFunction;".to_owned())
        }
        Type::Class { id, nullable, .. } => Ok(match id.internal_name().as_str() {
            "kotlin/ByteArray" => "[B".to_owned(),
            "kotlin/ShortArray" => "[S".to_owned(),
            "kotlin/IntArray" => "[I".to_owned(),
            "kotlin/LongArray" => "[J".to_owned(),
            "kotlin/CharArray" => "[C".to_owned(),
            "kotlin/BooleanArray" => "[Z".to_owned(),
            "kotlin/FloatArray" => "[F".to_owned(),
            "kotlin/DoubleArray" => "[D".to_owned(),
            // The companion of `String` is the `StringCompanionObject` of the runtime, as kotlinc writes it.
            "kotlin/String$Companion" => "Lkotlin/jvm/internal/StringCompanionObject;".to_owned(),
            "kotlin/Int" if *nullable => "Ljava/lang/Integer;".to_owned(),
            "kotlin/Boolean" if *nullable => "Ljava/lang/Boolean;".to_owned(),
            "kotlin/Char" if *nullable => "Ljava/lang/Character;".to_owned(),
            "kotlin/Long" if *nullable => "Ljava/lang/Long;".to_owned(),
            "kotlin/Double" if *nullable => "Ljava/lang/Double;".to_owned(),
            "kotlin/Float" if *nullable => "Ljava/lang/Float;".to_owned(),
            "kotlin/Short" if *nullable => "Ljava/lang/Short;".to_owned(),
            "kotlin/Byte" if *nullable => "Ljava/lang/Byte;".to_owned(),
            "kotlin/Short" => "S".to_owned(),
            "kotlin/Byte" => "B".to_owned(),
            // A nullable `Unit` is the `Unit` object, not a `void`.
            "kotlin/Unit" if *nullable => "Lkotlin/Unit;".to_owned(),
            "kotlin/Unit" | "kotlin/Nothing" => "V".to_owned(),
            "kotlin/Int" => "I".to_owned(),
            "kotlin/Boolean" => "Z".to_owned(),
            "kotlin/Char" => "C".to_owned(),
            "kotlin/Long" => "J".to_owned(),
            "kotlin/Double" => "D".to_owned(),
            "kotlin/Float" => "F".to_owned(),
            "kotlin/String" => "Ljava/lang/String;".to_owned(),
            "kotlin/Any" => "Ljava/lang/Object;".to_owned(),
            other => format!("L{};", jvm_name(other)),
        }),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The metadata name of a class type: the JVM internal name of the Kotlin class, such as
/// `kotlin/String`.
pub fn metadata_class(ty: &Type) -> Result<String, String> {
    match ty {
        Type::Flexible(lower, _) => metadata_class(lower),
        Type::Class { id, .. } => Ok(id.internal_name()),
        // An unbounded type parameter has the bound `Any?`.
        Type::Param { .. } => Ok("kotlin/Any".to_owned()),
        other => Err(format!("unsupported type {other:?}")),
    }
}

/// The JVM descriptor of a parameter: a `vararg` is an array of its element type.
pub fn parameter_descriptor(parameter: &ValueParam) -> Result<String, String> {
    match &parameter.vararg_element {
        Some(element) => Ok(format!("[{}", descriptor(element)?)),
        None => descriptor(&parameter.ty),
    }
}

/// The name, the descriptor and whether it is checked for `null` on entry (a non-null reference) of
/// each parameter of a function, in order.
pub fn parameter_list(
    function: &FunctionSymbol<'_>,
) -> Result<Vec<(String, String, bool)>, String> {
    function
        .params
        .iter()
        .map(|parameter| {
            let descriptor = parameter_descriptor(parameter)?;
            let checked = !is_nullable(&parameter.ty)
                && (descriptor.starts_with('L') || descriptor.starts_with('['));
            Ok((parameter.name.clone(), descriptor, checked))
        })
        .collect()
}

/// The descriptor of a function's parameters and return type, from its signature.
pub fn function_descriptor<'a>(function: &FunctionSymbol<'a>) -> Result<String, String> {
    let mut text = String::from("(");
    if let Some(receiver) = &function.receiver {
        text.push_str(&descriptor(receiver)?);
    }
    for parameter in &function.params {
        text.push_str(&parameter_descriptor(parameter)?);
    }
    text.push(')');
    text.push_str(&return_descriptor(&function.return_type)?);
    Ok(text)
}

/// The descriptor of a function's result. A function that returns `Nothing` returns `java.lang.Void`,
/// as kotlinc declares it.
pub(crate) fn return_descriptor(ty: &Type) -> Result<String, String> {
    if is_nothing(ty) {
        return Ok("Ljava/lang/Void;".to_owned());
    }
    // A function whose result is a platform type of a Java wrapper (`fun a() = Integer.valueOf(3)`, `Int!`)
    // returns the wrapper: kotlinc declares `Ljava/lang/Integer;`.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapReturnType
    if let Type::Flexible(lower, _) = ty
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = lower.as_ref()
        && matches!(
            id.internal_name().as_str(),
            "kotlin/Int"
                | "kotlin/Long"
                | "kotlin/Boolean"
                | "kotlin/Double"
                | "kotlin/Float"
                | "kotlin/Char"
                | "kotlin/Short"
                | "kotlin/Byte"
        )
    {
        return descriptor(&lower.as_ref().clone().with_nullable(true));
    }
    descriptor(ty)
}

/// Lowers an expression. Returns the descriptor of the value it leaves on the stack, or `V`.
/// Lowers an expression. A call of a generic function returns the erased type: when the type of
/// the call is a primitive, the result is unboxed from its wrapper, as kotlinc does.
pub fn expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // The array of a `vararg` is a temporary that is dead once the call has it, so kotlinc's next
    // local reuses its slot (`println(f(setOf(1, 2)))` stores the result in the array's slot).
    // A call through its `$default` (an omitted argument, `split("/")`) keeps the array's slot when it is
    // nested in another call's receiver or argument (`split("/").last().let { }`: the `let`'s `it`
    // takes the slot after it, `ServerFilters.ContentDispositionAttachment.filename`); as the value of
    // an inline call's parameter itself (`s.split(",").map { }`) it frees it.
    let direct_inline_value = std::mem::take(&mut code.direct_inline_value);
    if std::mem::take(&mut code.keep_vararg_array) {
        return expression_value(code, facades, expr);
    }
    // A constructor's `vararg` array is a temporary of the call too (`Report(Failure(..))`).
    if let Expr::New { args, .. } = expr
        && args
            .iter()
            .any(|argument| matches!(argument, Argument::Vararg(..)))
        && (direct_inline_value
            || code.call_nesting == 0
            || !args
                .iter()
                .any(|argument| matches!(argument, Argument::Default)))
    {
        let saved = code.save_slots();
        let pushed = expression_value(code, facades, expr)?;
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    // A link of a safe-call chain that keeps its temporaries keeps its receiver's temporary after
    // the call: the next link's temporary takes the next slot (derived from kotlinc output:
    // `getOrNull(1)?.split(",")\n?.filter { }`, `safechain15s4`).
    let kept_link = matches!(expr, Expr::Call { safe: true, .. })
        && code.chain_null.is_some()
        && code.chain_temps;
    if let Expr::Call { function, args, .. } = expr
        && !function.flags.inline
        && !kept_link
        && args
            .iter()
            .any(|argument| matches!(argument, Argument::Vararg(..)))
        && (direct_inline_value
            || code.call_nesting == 0
            || !args
                .iter()
                .any(|argument| matches!(argument, Argument::Default)))
    {
        let saved = code.save_slots();
        let pushed = expression_value(code, facades, expr)?;
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    expression_value(code, facades, expr)
}

/// The atomic shapes that are not lowered yet, with their row: the value of an inline `fetchAndUpdate` or
/// `updateAndFetch` of an `Int` or `Long` atomic is unboxed from an `Object` it never has (VerifyError, a panic in
/// `frame.rs` for `Long`), and the `AtomicArray(size) { .. }` factory is `reified`, so it is not inlined.
fn unsupported_atomic_call(function: &FunctionSymbol<'_>) -> Option<&'static str> {
    let Owner::Package { package, .. } = &function.owner else {
        return None;
    };
    if package != "kotlin.concurrent.atomics" {
        return None;
    }
    match (function.name.as_str(), &function.receiver) {
        (
            "fetchAndUpdate" | "updateAndFetch" | "fetchAndUpdateAt" | "updateAndFetchAt",
            Some(Type::Class { id, .. }),
        ) if matches!(
            id.internal_name().as_str(),
            "kotlin/concurrent/atomics/AtomicInt"
                | "kotlin/concurrent/atomics/AtomicLong"
                | "kotlin/concurrent/atomics/AtomicIntArray"
                | "kotlin/concurrent/atomics/AtomicLongArray"
        ) =>
        {
            Some("15u3c1")
        }
        ("AtomicArray" | "AtomicIntArray" | "AtomicLongArray", None) => Some("15u3c2"),
        _ => None,
    }
}

fn expression_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    // The erased flag of a call's value is taken before its receiver and arguments are lowered, so a call of
    // the receiver does not take it: `println(runCatching { 5 }.getOrNull())` passes `getOrNull`'s erased value
    // (derived from kotlinc output, fixture `printlnwide15u22c`).
    let erased_here =
        std::mem::take(&mut code.erased_argument) && matches!(expr, Expr::Call { .. });
    if let Expr::Call { function, .. } = expr
        && let Some(row) = unsupported_atomic_call(function)
    {
        return Err(format!(
            "`{}` of an atomic is not lowered yet (roadmap row {row})",
            function.name
        ));
    }
    // `toString()` of an unsigned value is `Integer.toUnsignedString` (`Long.toUnsignedString`), an intrinsic
    // of kotlinc, not the class's `toString-impl`. Derived from kotlinc output, fixture uprint15u13f1:
    // `u.toString()` of a `UInt` local is `iload_0; invokestatic Integer.toUnsignedString(I)`.
    // The receiver's type decides: a `toString()` of `UInt` resolves to `Any.toString` in some calls.
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        ..
    } = expr
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = receiver.ty()
        && matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong")
        && function.name == "toString"
        && args.is_empty()
    {
        let class = id.internal_name();
        let (wrapper, primitive) = if class == "kotlin/UInt" {
            ("java/lang/Integer", "I")
        } else {
            ("java/lang/Long", "J")
        };
        let pushed = expression(code, facades, receiver)?;
        if pushed != primitive {
            return Err(format!(
                "toString() of a {class} read as a {pushed} is not lowered yet (row 15u13f1)"
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            wrapper.to_owned(),
            "toUnsignedString".to_owned(),
            format!("({primitive})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    if let Expr::Call {
        dispatch: Some(receiver),
        function,
        args,
        ..
    } = expr
        && is_value_class_type(&receiver.ty())
        && matches!((&function.owner, receiver.ty()), (Owner::Class(class), Type::Class { id, .. }) if class == &id)
    {
        // An inline member of a library value class (`Result.getOrNull()`) is expanded from the
        // class's static `-impl` method, which takes the underlying value as its first parameter.
        if function.flags.inline
            && function.flags.body_class.is_none()
            && let (Owner::Class(class), Expr::Call { line, .. }) = (&function.owner, expr)
            && facades.inline(function).is_none()
        {
            let mut flags = function.flags.clone();
            flags.body_class = Some(class.internal_name());
            let member = FunctionSymbol {
                name: function.name.clone(),
                owner: function.owner.clone(),
                type_params: function.type_params.clone(),
                receiver: Some(receiver.ty()),
                params: function.params.clone(),
                return_type: function.return_type.clone(),
                visibility: function.visibility,
                modality: function.modality,
                flags,
                jvm_name: Some(format!("{}-impl", function.name)),
                jvm_descriptor: None,
                origin: function.origin,
                declaration: function.declaration,
                contract: Rc::clone(&function.contract),
            };
            let receiver_descriptor = descriptor(&receiver.ty())?;
            let mut parameters = String::new();
            for parameter in &function.params {
                parameters.push_str(&parameter_descriptor(parameter)?);
            }
            let returned = return_descriptor(&function.return_type)?;
            let impl_descriptor = format!("({receiver_descriptor}{parameters}){returned}");
            if facades
                .library_method(
                    &class.internal_name(),
                    &format!("{}-impl", function.name),
                    &impl_descriptor,
                )
                .is_ok()
            {
                code.call_result = descriptor(&expr.ty()).ok();
                code.erased_result = erased_here;
                return crate::library::expand(
                    code,
                    facades,
                    &member,
                    &[],
                    Some(receiver),
                    args,
                    *line,
                );
            }
        }
        return call_value_member(code, facades, receiver, function, args);
    }
    // An inline member of a library class (`MatchResult.Destructured.component1()`, `@InlineOnly`) is
    // expanded from the class's own method, whose `this` (slot 0) takes the receiver, as an
    // extension's first parameter does.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InlineCodegen.kt:inlineCall
    if let Expr::Call {
        dispatch: Some(receiver),
        extension: None,
        function,
        type_args,
        args,
        safe: false,
        line,
        ..
    } = expr
        && function.flags.inline
        && function.flags.body_class.is_none()
        && !function.flags.is_static
        && function.receiver.is_none()
        && let Owner::Class(class) = &function.owner
        && facades.inline(function).is_none()
        && !is_value_class_type(&receiver.ty())
        && let Ok(member_descriptor) = function_descriptor(function)
        && facades
            .library_method(&class.internal_name(), &function.name, &member_descriptor)
            .is_ok()
    {
        let mut flags = function.flags.clone();
        flags.body_class = Some(class.internal_name());
        let member = FunctionSymbol {
            name: function.name.clone(),
            owner: function.owner.clone(),
            type_params: function.type_params.clone(),
            receiver: Some(receiver.ty()),
            params: function.params.clone(),
            return_type: function.return_type.clone(),
            visibility: function.visibility,
            modality: function.modality,
            flags,
            jvm_name: function.jvm_name.clone(),
            jvm_descriptor: Some(member_descriptor),
            origin: function.origin,
            declaration: function.declaration,
            contract: Rc::clone(&function.contract),
        };
        code.call_result = descriptor(&expr.ty()).ok();
        code.erased_result = erased_here;
        return crate::library::expand(
            code,
            facades,
            &member,
            type_args,
            Some(receiver),
            args,
            *line,
        );
    }
    if let Expr::Call {
        dispatch,
        extension,
        function,
        ..
    } = expr
        && !function.flags.inline
        && [dispatch, extension]
            .into_iter()
            .flatten()
            .any(|receiver| is_value_class_type(&receiver.ty()))
    {
        return Err(format!(
            "{}: a member call on a value class is not lowered yet",
            function.name
        ));
    }
    let boxed_store = std::mem::take(&mut code.boxed_store);
    code.call_result = match expr {
        Expr::Call { .. } => descriptor(&expr.ty()).ok(),
        _ => None,
    };
    code.erased_result = erased_here;
    code.erased_println_result = code.println_call == std::ptr::from_ref(expr) as usize;
    let erased_result = code.erased_result;
    code.call_discarded =
        std::mem::take(&mut code.statement_call) && matches!(expr, Expr::Call { .. });
    let saved_anchor = code.lambda_anchor;
    // The call's offset is its name's (`.joinToString(` of a chain), not its receiver's.
    if let Expr::Call { line, .. } = expr
        && *line != 0
    {
        code.lambda_anchor = Some(*line);
    }
    let pushed = expression_inner(code, facades, expr);
    code.lambda_anchor = saved_anchor;
    let mut pushed = pushed.map_err(|error| {
        if error.contains("(line ") {
            error
        } else {
            format!("{error} (line {})", expr.line())
        }
    })?;
    // An elvis of a primitive type whose wrapper was pushed (a boxed right side) is unboxed.
    if let Expr::Elvis { ty, .. } = expr
        && let Ok(wanted) = descriptor(ty)
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && crate::lambda::boxed(&wanted) == pushed
    {
        pushed = unbox_wrapper(code, &wanted);
    }
    // A `value!!` of a primitive whose wrapper was pushed (`p?.second!!` of a `Pair<String, Int>`) is
    // unboxed after its `checkNotNull`, with the wrapper's accessor and no cast (derived from kotlinc
    // output, `pairsafe15s1k`: `dup; checkNotNull; intValue`).
    if let Expr::NotNull { .. } = expr
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed == crate::lambda::boxed(&wanted)
        && pushed.starts_with('L')
    {
        let length = code.insns.len();
        unbox_wrapper(code, &wanted);
        code.insns.remove(length);
        pushed = wanted;
    }
    // A Java call whose class file returns the wrapper of a primitive (`Integer.valueOf` is `Int!`) is read as
    // the primitive, with the wrapper's accessor (`intValue`), as kotlinc reads it.
    // `Integer.valueOf` of a primitive is known non-null, so its unboxing is dropped with its boxing (kotlinc
    // writes `iconst_3; ireturn`); any other platform result is checked under the call's text, as `a()` is.
    if let Expr::Call { function, .. } = expr
        && matches!(function.origin, Origin::Java)
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && crate::lambda::boxed(&wanted) == pushed
    {
        if function.name == "valueOf" {
            pushed = unbox_wrapper(code, &wanted);
        } else {
            code.op(op::DUP);
            code.insn(Insn::Ldc(Constant::String(format!(
                "{}(...)",
                function.name
            ))));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullExpressionValue".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
            pushed = crate::lambda::unbox_result(code, &wanted)?;
        }
    }
    // A local of a platform type of a primitive wrapper (`AtomicReference<Boolean>.get()`) is
    // stored as the wrapper, checked to it, and unboxed at each use (`booleanValue`), as kotlinc has it.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    if let Expr::GetLocal { id, .. } = expr
        && !std::mem::take(&mut code.keep_platform_wrapper)
        && matches!(code.types.get(id), Some(Type::Flexible(..)))
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && pushed == crate::lambda::boxed(&wanted)
        && pushed.starts_with('L')
    {
        let length = code.insns.len();
        unbox_wrapper(code, &wanted);
        // The local already holds the wrapper: no cast.
        code.insns.remove(length);
        pushed = wanted;
    }
    if let Expr::Call { function, .. } = expr
        && (matches!(function.return_type, Type::Param { .. })
            || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
        && pushed == OBJECT_DESCRIPTOR
        && boxed_store
        && matches!(function.origin, Origin::Java)
        && let Ok(wanted) = descriptor(&expr.ty())
        && !wanted.starts_with('L')
        && crate::lambda::boxed(&wanted) != wanted
    {
        let boxed = crate::lambda::boxed(&wanted);
        code.insn(Insn::Type(
            op::CHECKCAST,
            boxed[1..boxed.len() - 1].to_owned(),
        ));
        return Ok(boxed);
    }
    // A type parameter's result is read from its erasure: `Object`, or the first bound (`Comparable`
    // of `T : Comparable<T>`). A primitive expected from it is unboxed through `Number` as well.
    if let Expr::Call { function, .. } = expr
        && (matches!(function.return_type, Type::Param { .. })
            || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
        && (pushed == OBJECT_DESCRIPTOR
            || (matches!(function.return_type, Type::Param { .. })
                && pushed.starts_with('L')
                && descriptor(&expr.ty()).is_ok_and(|wanted| {
                    matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "D" | "F")
                })))
    {
        // A value class result of an erased generic call is not a `Number`: `println` takes the `Object` as it
        // is (kotlinc: `first(); getstatic; swap; println(Object)`, derived from kotlinc output, fixture
        // uprint15u13f1 `println(listOf(5u).first())`); any other use reads it as `checkcast UInt; unbox-impl`.
        if is_primitive_value_class(&expr.ty()) && pushed == OBJECT_DESCRIPTOR {
            if code.println_call == std::ptr::from_ref(expr) as usize {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            let ty = expr.ty();
            let Type::Class { id, .. } = &ty else {
                unreachable!("a value class is a class type");
            };
            let underlying = value_class_underlying(id).unwrap_or_default();
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                id.internal_name(),
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            return Ok(underlying);
        }
        let wanted = descriptor(&expr.ty())?;
        if matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "D" | "F") {
            // The result of a Java generic member that is a statement is popped as the `Object` it is: kotlinc
            // neither checks nor unboxes it (`map.put(k, 1)`, `map.merge(..) { }` on `Int` values; derived from
            // kotlinc output, `mapint15s4i9`).
            if code.discarded_java_call == std::ptr::from_ref(expr) as usize
                && let Expr::Call { function, .. } = expr
                && matches!(function.origin, Origin::Java)
            {
                return Ok(OBJECT_DESCRIPTOR.to_owned());
            }
            // The line written after an inline call's expansion stays at the unboxing's cast
            // (derived from kotlinc output: `?.let(check) == true`).
            let inline = function.flags.inline && function.flags.body_class.is_some();
            if inline {
                code.line_after_expansion = false;
            }
            // A platform result of a Java generic member (`Function<String, Int>.apply`) is checked under the
            // call's text before it is unboxed (kotlinc: `dup; checkNotNullExpressionValue("apply(...)")`).
            // A template part is read without the check (kotlinc: `checkcast Number; intValue; String.valueOf(I)`,
            // derived from kotlinc output, probe `platprint15s4i12`).
            if let Expr::Call { function, .. } = expr
                && code.template_part != std::ptr::from_ref(expr) as usize
                && (matches!(function.origin, Origin::Java)
                    || (code.println_call == std::ptr::from_ref(expr) as usize
                        && ((matches!(function.return_type, Type::Param { .. })
                            && matches!(expr.ty(), Type::Flexible(..)))
                            || (function.name == "getOrDefault" && platform_text(expr).is_some()))))
                && matches!(
                    function.return_type,
                    Type::Flexible(..) | Type::Param { .. }
                )
            {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String(format!(
                    "{}(...)",
                    function.name
                ))));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullExpressionValue".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
            let unboxed = crate::lambda::unbox_result(code, &wanted);
            // That line is kotlinc's mark after the expansion: a constant compared next marks
            // nothing new.
            if inline {
                code.line_reset_at = None;
            }
            if let Some(line) = code.unbox_line.take() {
                code.line_again(line);
            }
            return unboxed;
        }
        // An inlined library call with a lambda leaves the value of the lambda, which has the call's
        // type. Otherwise the library's own erased value is cast to the call's type.
        if function.flags.inline
            && function.flags.body_class.is_some()
            && is_reference(&wanted)
            && wanted != OBJECT_DESCRIPTOR
            && !erased_result
        {
            let Expr::Call { args, .. } = expr else {
                unreachable!("matched as a call above");
            };
            let has_lambda = args.iter().any(|argument| {
                matches!(
                    argument,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            });
            let erased_value = std::mem::take(&mut code.expansion_erased_value);
            if has_lambda && !erased_value {
                return Ok(wanted);
            }
            // An array is cast by its descriptor, a class by its name.
            let internal = if wanted.starts_with('[') {
                wanted.clone()
            } else {
                wanted[1..wanted.len() - 1].to_owned()
            };
            code.erased_value_cast = erased_value.then_some(code.insns.len());
            code.insn(Insn::Type(op::CHECKCAST, internal));
            return Ok(wanted);
        }
    }
    Ok(pushed)
}

fn expression_inner<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    match expr {
        // `x in lo..hi` on `Int`s is a value that kotlinc materializes.
        Expr::Call {
            function,
            dispatch: Some(range),
            args,
            ..
        } if int_range_contains(&function.name, range, args).is_some() => {
            condition_value(code, facades, expr)
        }
        Expr::Const { value, line, .. } => {
            // A constant marks its line (`visitConst`): after an inline call, whose expansion resets
            // kotlinc's last line, it writes the line again (`pick(p) { .. } + 1`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
            if *line != 0 && code.source_reset_at == Some(code.line_count()) {
                let mapped = code.map_line(*line);
                code.line_mark(mapped);
            }
            constant(code, value)
        }
        Expr::GetLocal { id, .. }
            if code.backing_field.as_ref().is_some_and(|f| f.local == *id) =>
        {
            let field = code.backing_field.clone().expect("checked by the guard");
            backing_field_load(code, &field)
        }
        Expr::GetLocal { id, .. } => load_local(code, *id),
        Expr::Call {
            function,
            dispatch: None,
            extension: None,
            type_args,
            args,
            ty,
            ..
        } if function.name == "enumValueOf"
            && matches!(&function.owner, Owner::Package { package, facade: None } if package == "kotlin") =>
        {
            enum_value_of(code, facades, type_args, args, ty)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: None,
            type_args,
            args,
            ..
        } if function.name == "enumValues"
            && matches!(&function.owner, Owner::Package { package, facade: None } if package == "kotlin") =>
        {
            enum_values(code, type_args, args)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            type_args,
            args,
            line,
            safe: false,
            ..
        // An extension with a function parameter (a lambda, with its own `return`) is still a call: its
        // expansion does not lower the lambda's locals yet. A safe call (`p?.pick(..)`) tests its
        // receiver first (`safe_call_with`), then comes back here with the receiver on the stack.
        } if function.flags.inline
            && facades.inline(function).is_some() =>
        {
            crate::inline::expand_extension(
                code, facades, function, receiver, type_args, args, *line,
            )
        }
        Expr::Call {
            function,
            dispatch,
            extension: None,
            type_args,
            args,
            safe: false,
            line,
            ..
        } => {
            if dispatch.is_none()
                && function.name == "arrayOfNulls"
                && matches!(function.origin, Origin::Builtin)
                && let [Argument::Value(size)] = args.as_slice()
            {
                code.line(*line);
                return array_of_nulls(code, facades, size, &expr.ty());
            }
            // `print` of a kotlin.io overload is `System.out.print(message)`, the same inline shape as `println`
            // (`libraries/stdlib/jvm/src/kotlin/io/Console.kt:print`, every overload `@InlineOnly`, 9180ce6a), so it is
            // lowered as `println` is, with `print` as the method (derived from kotlinc output: `print("a")` is
            // `ldc; getstatic; swap; print(Object)`, `print(s.uppercase())` keeps its temporary). A value class is
            // boxed in a temporary as `println` does (`print(u)` of a `UInt` local, fixture uprint15u13f1).
            let print_call = dispatch.is_none()
                && function.name == "print"
                && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io")
                && matches!(args.as_slice(), [Argument::Value(_)]);
            if dispatch.is_none() && (is_println(function) || print_call) {
                // `println` is an inline function: kotlinc forgets its last line after it.
                let method = if print_call { "print" } else { "println" };
                let pushed = println(code, facades, args, *line, method);
                code.line_reset_at = Some(code.line_count());
                return pushed;
            }
            if dispatch.is_none() && function.flags.inline && function.flags.body_class.is_some() {
                return crate::library::expand(
                    code, facades, function, type_args, None, args, *line,
                );
            }
            // `array[i]` and `array[i] = v` on an array are its typed load and store.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:arrayMethods
            // (`ArrayGet`, `ArraySet`).
            if let Some(receiver) = dispatch
                && matches!(function.name.as_str(), "get" | "set")
                && let Some(pushed) = array_access(code, facades, receiver, &function.name, args)?
            {
                return Ok(pushed);
            }
            // An arithmetic operator on operands of different numeric kinds (`s + 1L`, `i + d`), see `mixed_arithmetic`.
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)], Expr::Call { extension: None, .. }) =
                (dispatch, &function.owner, args.as_slice(), expr)
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
                )
                && let Some(pushed) = mixed_arithmetic(code, facades, receiver, &function.name, argument)?
            {
                return Ok(pushed);
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Long"
                && let Some(opcode) = long_operator(&function.name)
            {
                return long_operation(code, facades, receiver, args, opcode);
            }
            // A `Double` operator on two primitive doubles is its JVM instruction.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Double"
                && let Some(opcode) = double_operator(&function.name)
                && descriptor(&receiver.ty()).is_ok_and(|d| d == "D")
                && descriptor(&argument.ty()).is_ok_and(|d| d == "D")
            {
                expression(code, facades, receiver)?;
                expression(code, facades, argument)?;
                code.op(opcode);
                return Ok("D".to_owned());
            }
            // A `Float` operator on two primitive floats is its JVM instruction (`fload_0; fconst_2; fmul`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Float"
                && let Some(opcode) = float_operator(&function.name)
                && descriptor(&receiver.ty()).is_ok_and(|d| d == "F")
                && descriptor(&argument.ty()).is_ok_and(|d| d == "F")
            {
                expression(code, facades, receiver)?;
                expression(code, facades, argument)?;
                code.op(opcode);
                return Ok("F".to_owned());
            }
            // A `Short`, `Byte` or `Char` operator with an `Int` operand is its int instruction; the result of
            // `Char.plus(Int)` is narrowed with `i2c` (derived from kotlinc output, fixture println15r44d).
            // Kotlin: libraries/stdlib/src/kotlin/Char.kt:plus (intrinsic, declared at line 24; `i2c` derived from kotlinc output)
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && let Some((opcode, result, narrow)) =
                    small_operator(&class.internal_name(), &function.name, receiver, argument)
            {
                expression(code, facades, receiver)?;
                expression(code, facades, argument)?;
                code.op(opcode);
                if let Some(narrow) = narrow {
                    code.op(narrow);
                }
                return Ok(result.to_owned());
            }
            // `ai(n).toString()` of a platform `Int!` is `String.valueOf(Object)` of its wrapper: kotlinc does not
            // unbox it, so a `null` is `"null"` (derived from kotlinc output, fixture platop15r35aq8).
            if let (Some(receiver), "toString", []) = (dispatch, function.name.as_str(), args.as_slice())
                && platform_wrapper_primitive(receiver).is_some()
            {
                let pushed = expression_keeping_wrapper(code, facades, receiver)?;
                if !pushed.starts_with('L') {
                    box_for(code, &pushed, &receiver.ty());
                }
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    "(Ljava/lang/Object;)Ljava/lang/String;".to_owned(),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `ai(n).hashCode()` of a platform `Int!` is `Object.hashCode` of its wrapper, as kotlinc has it.
            if let (Some(receiver), "hashCode", []) = (dispatch, function.name.as_str(), args.as_slice())
                && platform_wrapper_primitive(receiver).is_some()
            {
                let pushed = expression_keeping_wrapper(code, facades, receiver)?;
                if !pushed.starts_with('L') {
                    box_for(code, &pushed, &receiver.ty());
                }
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    "java/lang/Object".to_owned(),
                    "hashCode".to_owned(),
                    "()I".to_owned(),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // A `toString` of a primitive is `String.valueOf` of it, as kotlinc has it (`n.toString()` of an `Int`).
            if let (Some(receiver), Owner::Class(class), "toString", []) =
                (dispatch, &function.owner, function.name.as_str(), args.as_slice())
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Long" | "kotlin/Double" | "kotlin/Float" | "kotlin/Char" | "kotlin/Boolean" | "kotlin/Short" | "kotlin/Byte"
                )
                // `Short` and `Byte` are `String.valueOf(I)`, as kotlinc has it (derived from kotlinc output, probe rem `r2`).
                && let Ok(primitive) = descriptor(&receiver.ty()).map(|d| match d.as_str() {
                    "S" | "B" => "I".to_owned(),
                    _ => d,
                })
                && matches!(primitive.as_str(), "I" | "J" | "D" | "F" | "C" | "Z")
            {
                expression(code, facades, receiver)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    format!("({primitive})Ljava/lang/String;"),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            // `hashCode()` of a primitive is its wrapper's static `hashCode` (`Long.hashCode(J)`).
            if let (Some(receiver), "hashCode", []) =
                (dispatch, function.name.as_str(), args.as_slice())
                && let Ok(primitive) = descriptor(&receiver.ty())
                && let Some(wrapper) = match primitive.as_str() {
                    "I" => Some("java/lang/Integer"),
                    "J" => Some("java/lang/Long"),
                    "D" => Some("java/lang/Double"),
                    "F" => Some("java/lang/Float"),
                    "C" => Some("java/lang/Character"),
                    "Z" => Some("java/lang/Boolean"),
                    "S" => Some("java/lang/Short"),
                    "B" => Some("java/lang/Byte"),
                    _ => None,
                }
            {
                expression(code, facades, receiver)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    wrapper.to_owned(),
                    "hashCode".to_owned(),
                    format!("({primitive})I"),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // `Int.compareTo(Int)` / `Long.compareTo(Long)` is `Intrinsics.compare`.
            if let (Some(receiver), Owner::Class(class), "compareTo", [Argument::Value(other)]) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(class.internal_name().as_str(), "kotlin/Int" | "kotlin/Long")
                && descriptor(&receiver.ty()).ok() == descriptor(&other.ty()).ok()
                && let Ok(prim) = descriptor(&receiver.ty())
                && matches!(prim.as_str(), "I" | "J")
            {
                let pushed = expression(code, facades, receiver)?;
                unbox_platform_operand(code, pushed, receiver, &prim, false)?;
                let pushed = expression(code, facades, other)?;
                unbox_platform_operand(code, pushed, other, &prim, true)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "compare".to_owned(),
                    format!("({prim}{prim})I"),
                    false,
                ));
                return Ok("I".to_owned());
            }
            // `compareTo` of `Short`, `Byte`, `Char` and `Int` as `int`s, of `Long` with an `Int`, of `Float`s and
            // `Double`s: `Intrinsics.compare`, `Float.compare` or `Double.compare`, each operand converted to the
            // compared kind first (`Double.compareTo(Double)` is `Double.compare(DD)I`, derived from kotlinc output).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/CompareTo.kt (derived
            // from kotlinc output, probes mix2 `a9`, `b8`, `b9`, `c1`, `c2`, `f3`, mix4 `h8`)
            if let (Some(receiver), Owner::Class(class), "compareTo", [Argument::Value(other)], Expr::Call { extension: None, .. }) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
                expr,
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Int" | "kotlin/Long" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Float" | "kotlin/Double"
            ) && let (Ok(left), Ok(right)) = (descriptor(&receiver.ty()), descriptor(&other.ty()))
                && let Some(kind) = compare_kind(&left, &right)
            {
                let pushed = expression(code, facades, receiver)?;
                if !numeric_pushed(&pushed) {
                    return Err("a `compareTo` on a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, kind);
                code.operands.push(kind.to_owned());
                let pushed = expression(code, facades, other);
                code.operands.pop();
                let pushed = pushed?;
                if !numeric_pushed(&pushed) {
                    return Err("a `compareTo` on a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, kind);
                let (owner, desc) = match kind {
                    "I" => ("kotlin/jvm/internal/Intrinsics", "(II)I"),
                    "J" => ("kotlin/jvm/internal/Intrinsics", "(JJ)I"),
                    "F" => ("java/lang/Float", "(FF)I"),
                    _ => ("java/lang/Double", "(DD)I"),
                };
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    owner.to_owned(),
                    "compare".to_owned(),
                    desc.to_owned(),
                    false,
                ));
                return Ok("I".to_owned());
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Int"
                && let Some(opcode) = int_operator(&function.name)
            {
                // An operation on constants, `const val`s among them, is folded (`K + PK`).
                if let Some(value) = constant_int_in(expr, Some(facades)) {
                    code.push_int(value);
                    return Ok("I".to_owned());
                }
                return int_operation(code, facades, receiver, args, opcode, expr.line());
            }
            // `-x` of an `Int` is `ineg`.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:unaryFunForPrimitives
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Int"
            {
                // A platform `Int!` call (`a()` of `fun a() = Integer.valueOf(3)`) is read with its wrapper's
                // accessor, `intValue`, with no null check, as kotlinc has it (derived from kotlinc output,
                // row 15r35aq7: `invokestatic a; intValue; ineg`).
                let mut pushed = expression(code, facades, receiver)?;
                if pushed == crate::lambda::boxed("I") {
                    unbox_wrapper(code, "I");
                    pushed = "I".to_owned();
                }
                if pushed != "I" {
                    return Err("`unaryMinus` of a boxed `Int` is not lowered yet (row 15r35aq7)".to_owned());
                }
                code.op(op::INEG);
                return Ok("I".to_owned());
            }
            // `-x` of a platform `Long!` is its `longValue` then `lneg`, as kotlinc has it (derived from kotlinc
            // output, fixture platop15r35aq8's `-al(..)` probe).
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Long"
                && platform_wrapper_primitive(receiver) == Some("J")
            {
                let pushed = expression(code, facades, receiver)?;
                if unbox_platform_operand(code, pushed, receiver, "J", false)? != "J" {
                    return Err("a `unaryMinus` of a platform `Long!` is not lowered yet".to_owned());
                }
                code.op(op::LNEG);
                return Ok("J".to_owned());
            }
            // `-2.5` is one constant: kotlinc folds a negated `Double` or `Float` literal (`ldc2_w -2.5`), with
            // no `dneg` or `fneg` after the literal (derived from kotlinc output, probe `abs(-2.5)`).
            if let (Some(Expr::Const { value: kt_front::fir::Constant::Double(number), .. }), Owner::Class(class), "unaryMinus", []) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Double"
            {
                push_constant(code, &Constant::Double(-number), "D");
                return Ok("D".to_owned());
            }
            if let (Some(Expr::Const { value: kt_front::fir::Constant::Float(number), .. }), Owner::Class(class), "unaryMinus", []) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/Float"
            {
                push_constant(code, &Constant::Float(-number), "F");
                return Ok("F".to_owned());
            }
            // `-x` of a `Short` or `Byte` is `ineg` (an `Int`), of a `Long`, `Float` or `Double` its `lneg`, `fneg`,
            // `dneg`. Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Not.kt (derived
            // from kotlinc output, probes mix2 `b3`..`b5`, mix3 `e5`, `e6`)
            if let (Some(receiver), Owner::Class(class), "unaryMinus", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Short" | "kotlin/Byte" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
            ) && let Ok(desc) = descriptor(&receiver.ty())
                && let Some((negate, result)) = match desc.as_str() {
                    "S" | "B" => Some((op::INEG, "I")),
                    "J" => Some((op::LNEG, "J")),
                    "F" => Some((op::FNEG, "F")),
                    "D" => Some((op::DNEG, "D")),
                    _ => None,
                }
            {
                let pushed = expression(code, facades, receiver)?;
                if !numeric_pushed(&pushed) {
                    return Err("`unaryMinus` of a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                convert_to_kind(code, &pushed, result);
                code.op(negate);
                return Ok(result.to_owned());
            }
            // `x.inv()` of an `Int` is `iconst_m1; ixor`, of a `Long` is `ldc2_w -1; lxor`
            // (kotlinc output, probe bits: `Int.inv` and `Long.inv`).
            if let (Some(receiver), Owner::Class(class), "inv", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                (class.internal_name().as_str(), descriptor(&receiver.ty()).as_deref()),
                ("kotlin/Int", Ok("I")) | ("kotlin/Long", Ok("J"))
            ) {
                let long = class.internal_name() == "kotlin/Long";
                expression(code, facades, receiver)?;
                if long {
                    push_constant(code, &kt_asm::symbols::Constant::Long(-1), "J");
                    code.op(op::LXOR);
                    return Ok("J".to_owned());
                }
                code.push_int(-1);
                code.op(op::IXOR);
                return Ok("I".to_owned());
            }
            // `x.inc()` and `x.dec()` of a primitive: `+1` or `-1` in its kind, narrowed for `Short`, `Byte` and
            // `Char` (kotlinc output, probes mix3 `e1`..`e4`, `e7`, `e8`, mix4 `h2`..`h5`: `iconst_1; iadd; i2s`,
            // `lconst_1; ladd`, `fconst_1; fadd`, `ldc -1.0f; fadd`, `dconst_1; dadd`, `ldc2_w -1.0; dadd`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:unaryFunForPrimitives
            if let (Some(receiver), Owner::Class(class), "inc" | "dec", []) = (
                dispatch,
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && matches!(
                class.internal_name().as_str(),
                "kotlin/Int" | "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Long" | "kotlin/Float" | "kotlin/Double"
            ) && let Ok(desc) = descriptor(&receiver.ty())
                && numeric_pushed(&desc)
            {
                let delta: i64 = if function.name == "inc" { 1 } else { -1 };
                let pushed = expression(code, facades, receiver)?;
                if !numeric_pushed(&pushed) {
                    return Err("`inc`/`dec` of a boxed operand is not lowered yet (row 15r44f2)".to_owned());
                }
                return Ok(match desc.as_str() {
                    "J" => {
                        push_constant(code, &kt_asm::symbols::Constant::Long(delta), "J");
                        code.op(op::LADD);
                        "J".to_owned()
                    }
                    "F" => {
                        push_constant(code, &kt_asm::symbols::Constant::Float(delta as f32), "F");
                        code.op(op::FADD);
                        "F".to_owned()
                    }
                    "D" => {
                        push_constant(code, &kt_asm::symbols::Constant::Double(delta as f64), "D");
                        code.op(op::DADD);
                        "D".to_owned()
                    }
                    narrow => {
                        code.push_int(delta as i32);
                        code.op(op::IADD);
                        match narrow {
                            "S" => {
                                code.op(op::I2S);
                                "S".to_owned()
                            }
                            "B" => {
                                code.op(op::I2B);
                                "B".to_owned()
                            }
                            "C" => {
                                code.op(op::I2C);
                                "C".to_owned()
                            }
                            _ => "I".to_owned(),
                        }
                    }
                });
            }
            // `a and b`, `a or b`, `a xor b` of `Boolean`s: both values, then the `int` operation.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
            if let (Some(receiver), Owner::Class(class), [Argument::Value(argument)]) =
                (dispatch, &function.owner, args.as_slice())
                && class.internal_name() == "kotlin/Boolean"
                && let Some(opcode) = match function.name.as_str() {
                    "and" => Some(op::IAND),
                    "or" => Some(op::IOR),
                    "xor" => Some(op::IXOR),
                    _ => None,
                }
            {
                if expression(code, facades, receiver)? != "Z"
                    || expression(code, facades, argument)? != "Z"
                {
                    return Err("a Boolean operator on another value is not lowered yet".to_owned());
                }
                code.op(opcode);
                return Ok("Z".to_owned());
            }
            if let (Some(Expr::GetLocal { id, .. }), "invoke") =
                (dispatch.as_deref(), function.name.as_str())
                && let Some((marker, lambda)) = code.params.get(id).cloned()
            {
                return crate::inline::invoke_lambda(code, facades, marker, &lambda, args, *line);
            }
            if let (Some(left), Owner::Class(class), "plus", [Argument::Value(right)]) = (
                dispatch.as_deref(),
                &function.owner,
                function.name.as_str(),
                args.as_slice(),
            ) && class.internal_name() == "kotlin/String"
            {
                let mut parts = Vec::new();
                string_operands(left, &mut parts);
                string_operands(right, &mut parts);
                return template(code, facades, &parts, *line);
            }
            if let (Some(receiver), "invoke") = (dispatch, function.name.as_str())
                && matches!(&function.owner, Owner::Class(class) if class.package == "kotlin"
                    && class.relative.starts_with("Function"))
            {
                return crate::lambda::invoke(
                    code,
                    facades,
                    receiver,
                    function,
                    args,
                    &expr.ty(),
                    *line,
                );
            }
            // A member is expanded on an object (its receiver is stored, as kotlinc does), and a companion's
            // or a class's member is still called; a `noinline` lambda used as a value is not lowered yet.
            let object_receiver = true;
            if object_receiver && function.flags.inline && facades.inline(function).is_some() {
                return crate::inline::expand(
                    code,
                    facades,
                    function,
                    dispatch.as_deref(),
                    type_args,
                    args,
                    *line,
                );
            }
            // A conversion of a primitive (`n.toByte()`) is its conversion instruction, as kotlinc has it.
            if let (Some(receiver), Origin::Builtin | Origin::Kotlin, Owner::Class(_)) =
                (dispatch, &function.origin, &function.owner)
                && args.is_empty()
                && let Some(target) = primitive_conversion_target(&function.name)
                && let Ok(source) = descriptor(&receiver.ty())
                && matches!(source.as_str(), "I" | "J" | "F" | "D" | "B" | "S" | "C")
            {
                // A conversion of a constant `Int` expression (including a `const val`) is folded
                // (`0x8b.toByte()`, `MAX_DECOMPRESSED_SIZE.toLong()`).
                if let Some(number) = constant_int_in(receiver, Some(facades)) {
                    match target {
                        "B" => {
                            code.push_int(i32::from(number as i8));
                            return Ok(target.to_owned());
                        }
                        "S" => {
                            code.push_int(i32::from(number as i16));
                            return Ok(target.to_owned());
                        }
                        "C" => {
                            code.push_int(i32::from(number as u16));
                            return Ok(target.to_owned());
                        }
                        "I" => {
                            code.push_int(number);
                            return Ok(target.to_owned());
                        }
                        "J" => {
                            push_constant(code, &Constant::Long(i64::from(number)), "J");
                            return Ok(target.to_owned());
                        }
                        "F" => {
                            push_constant(code, &Constant::Float(number as f32), "F");
                            return Ok(target.to_owned());
                        }
                        "D" => {
                            push_constant(code, &Constant::Double(f64::from(number)), "D");
                            return Ok(target.to_owned());
                        }
                        _ => {}
                    }
                }
                let pushed = expression(code, facades, receiver)?;
                let pushed = unbox_platform_operand(code, pushed, receiver, &source, false)?;
                convert_primitive(code, &pushed, target);
                return Ok(target.to_owned());
            }
            if let (None, Owner::Local(key)) = (dispatch, &function.owner) {
                return call_local(code, facades, function, *key, None, args);
            }
            if let (None, Origin::Source { file }, Owner::Package { .. }) =
                (dispatch, &function.origin, &function.owner)
            {
                return call_source_function(code, facades, function, *file, args, *line);
            }
            if let (
                None,
                Owner::Package {
                    facade: Some(facade),
                    ..
                },
            ) = (dispatch, &function.owner)
            {
                // A top-level function of a library is a static method of its facade class.
                return call_static(code, facades, function, &facade.clone(), args, *line);
            }
            // `a..b` on primitives (`Int.rangeTo(Int)`, `Long.rangeTo(Long)`, `Char.rangeTo(Char)`):
            // `new kotlin/ranges/{Int,Long,Char}Range(a, b)`.
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && function.name == "rangeTo"
                && let [Argument::Value(end)] = args.as_slice()
                && let Some((range_class, elem_desc)) = match class.internal_name().as_str() {
                    "kotlin/Int" => Some(("kotlin/ranges/IntRange", "I")),
                    "kotlin/Long" => Some(("kotlin/ranges/LongRange", "J")),
                    "kotlin/Char" => Some(("kotlin/ranges/CharRange", "C")),
                    _ => None,
                }
                && descriptor(&end.ty()).as_deref() == Ok(elem_desc)
            {
                code.insn(Insn::Type(op::NEW, range_class.to_owned()));
                code.op(op::DUP);
                expression(code, facades, receiver)?;
                expression(code, facades, end)?;
                code.insn(Insn::Method(
                    op::INVOKESPECIAL,
                    range_class.to_owned(),
                    "<init>".to_owned(),
                    format!("({elem_desc}{elem_desc})V"),
                    false,
                ));
                return Ok(format!("L{range_class};"));
            }
            // `a..<b` on primitives (`Int.rangeUntil(Int)`) is the library's `until` extension
            // (derived from kotlinc output: `RangesKt.until(II)`, `UriKt.normalizePath`).
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && function.name == "rangeUntil"
                && let [Argument::Value(end)] = args.as_slice()
                && let Some((range_class, elem_desc)) = match class.internal_name().as_str() {
                    "kotlin/Int" => Some(("kotlin/ranges/IntRange", "I")),
                    "kotlin/Long" => Some(("kotlin/ranges/LongRange", "J")),
                    "kotlin/Char" => Some(("kotlin/ranges/CharRange", "C")),
                    _ => None,
                }
                && descriptor(&end.ty()).as_deref() == Ok(elem_desc)
            {
                expression(code, facades, receiver)?;
                expression(code, facades, end)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/ranges/RangesKt".to_owned(),
                    "until".to_owned(),
                    format!("({elem_desc}{elem_desc})L{range_class};"),
                    false,
                ));
                return Ok(format!("L{range_class};"));
            }
            // `Boolean.not()` (`!flag`, `predicate(x).not()`): branch to 1 or 0, as kotlinc compiles it.
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Boolean"
                && function.name == "not"
                && args.is_empty()
            {
                expression(code, facades, receiver)?;
                let is_false = code.new_label();
                let end = code.new_label();
                code.insn(Insn::Jump(op::IFNE, is_false));
                code.op(op::ICONST_1);
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(is_false);
                code.op(op::ICONST_0);
                code.mark(end);
                return Ok("Z".to_owned());
            }
            // `Any?.toString()` on a nullable (not platform/flexible) receiver is `String.valueOf(Object)`;
            // a type parameter with a nullable bound (`T`, `T : CharSequence?`) is such a receiver
            // (derived from kotlinc output: `t.toString()` of `T : CharSequence?` is `String.valueOf`).
            if let Some(receiver) = dispatch
                && function.name == "toString"
                && args.is_empty()
                && (receiver.ty().is_marked_nullable()
                    || matches!(receiver.ty(), Type::Param { .. }) && is_nullable(&receiver.ty()))
            {
                expression(code, facades, receiver)?;
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "java/lang/String".to_owned(),
                    "valueOf".to_owned(),
                    "(Ljava/lang/Object;)Ljava/lang/String;".to_owned(),
                    false,
                ));
                return Ok("Ljava/lang/String;".to_owned());
            }
            if let (Some(receiver), Owner::Class(class)) = (dispatch, &function.owner)
                && class.internal_name() == "kotlin/Any"
                && matches!(function.name.as_str(), "toString" | "hashCode" | "equals")
                && descriptor(&receiver.ty())
                    .is_ok_and(|d| d.starts_with('L') && d != "Ljava/lang/Object;")
            {
                // A member of `Any` on a class value is called on the class, as kotlinc names it.
                return call_member(
                    code,
                    facades,
                    receiver,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                );
            }
            // A member of a primitive that no lowering above takes (`Short.shl`, `Char.times`, `Double.compareTo` of
            // a `Float`...) is not a method of its class: kotlinc inlines it, and a call to the class is a
            // `NoSuchMethodError`. It is refused, not emitted (row 15r44f).
            if let (Some(receiver), Origin::Builtin, Owner::Class(class), Expr::Call { extension: None, .. }) =
                (dispatch, &function.origin, &function.owner, expr)
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Short" | "kotlin/Byte" | "kotlin/Char" | "kotlin/Float" | "kotlin/Int" | "kotlin/Long" | "kotlin/Double" | "kotlin/Boolean"
                )
                && descriptor(&receiver.ty()).is_ok_and(|d| matches!(d.as_str(), "S" | "B" | "C" | "F" | "I" | "J" | "D" | "Z"))
            {
                return Err(format!(
                    "`{}.{}` on a primitive is not lowered yet (row 15r44f)",
                    class.internal_name(),
                    function.name
                ));
            }
            if let (
                Some(receiver),
                Origin::Source { .. } | Origin::Java | Origin::Kotlin | Origin::Builtin,
                Owner::Class(class),
            ) = (dispatch, &function.origin, &function.owner)
            {
                // An `Any` member called on an `Any` value is no type operator, so the position of the
                // last one lowered inside the value stays (derived from kotlinc output, `curltemp15g6ec`:
                // `body.toString()` of a `body: Any` argument leaves the line of the chain's `append`).
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
                let any_member_on_any = class.internal_name() == "kotlin/Any"
                    && matches!(function.name.as_str(), "toString" | "hashCode" | "equals")
                    && descriptor(&receiver.ty()).is_ok_and(|d| d == "Ljava/lang/Object;");
                let outer_type_op = code.type_op_line;
                let pushed = call_member(
                    code,
                    facades,
                    receiver,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                )?;
                if any_member_on_any {
                    code.type_op_line = outer_type_op;
                }
                return Ok(pushed);
            }
            if let (None, Origin::Java, Owner::Class(class)) =
                (dispatch, &function.origin, &function.owner)
            {
                return call_static(code, facades, function, &class.internal_name(), args, *line);
            }
            // A `@JvmStatic` member of a companion is called on the companion object, which the outer
            // class holds in its field.
            if let (None, Origin::Source { .. }, Owner::Class(class)) =
                (dispatch, &function.origin, &function.owner)
                && function.flags.jvm_static
                && facades.companion_of(&class.internal_name()).is_some()
            {
                return call_companion_static(
                    code,
                    facades,
                    function,
                    &class.internal_name(),
                    args,
                    *line,
                );
            }
            // A primitive array builtin of the stdlib (`byteArrayOf(...)`) is the array of its
            // elements, made as a `vararg` is.
            if let (
                None,
                Origin::Builtin,
                Owner::Package {
                    package,
                    facade: None,
                },
            ) = (dispatch, &function.origin, &function.owner)
                && package == "kotlin"
                && (function.name.ends_with("ArrayOf") || function.name == "arrayOf")
                && let [Argument::Vararg(elements, element)] = args.as_slice()
            {
                // The element class is the call's type argument, explicit or inferred (`arrayOf<Any>(1)` is
                // `Object[]`, `val a: Array<Any> = arrayOf(1)` too), as `vararg_array` takes it for other
                // calls. Derived from kotlinc output (`anewarray` of the type argument), upstream not fetched.
                vararg_array(code, facades, function, elements, element.as_ref())?;
                return descriptor(&expr.ty());
            }
            // A `@JvmStatic` member, or a static of a source class such as an enum's `valueOf`.
            if let (None, Origin::Source { .. }, Owner::Class(_)) =
                (dispatch, &function.origin, &function.owner)
                && (function.flags.jvm_static || function.flags.is_static)
            {
                return call_static_member(code, facades, function, args, *line);
            }
            Err(format!(
                "unsupported call of `{}` at line {} {:?} {:?} {}",
                function.name,
                expr.line(),
                function.origin,
                function.owner,
                dispatch.is_some()
            ))
        }
        Expr::Template { parts, line } => {
            let mut flat: Vec<&Expr<'a>> = Vec::new();
            for part in parts {
                string_operands(part, &mut flat);
            }
            template(code, facades, &flat, *line)
        }
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        } => load_this(code, class),
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ty,
            ..
        } => load_receiver(code, *key, ty),
        // `Array(n) { init }` and `IntArray(n) { init }`: a loop that stores `init(i)` in each element
        // (`array_constructor`).
        Expr::New {
            constructor,
            args,
            ty,
            line,
            ..
        } if args.len() == 2 && is_array_constructor(constructor) => {
            array_constructor(code, facades, args, ty, *line)
        }
        // A primitive array's constructor makes the array of its size (`ByteArray(3)`: `newarray`).
        Expr::New {
            constructor, args, ..
        } if primitive_array_type(constructor).is_some() => {
            let (element, type_code) =
                primitive_array_type(constructor).expect("the guard matches a primitive array");
            let [Argument::Value(size)] = args.as_slice() else {
                return Err(format!("{element}: an array constructor takes its size"));
            };
            if expression(code, facades, size)? != "I" {
                return Err("an array size that is not an Int is not lowered yet".to_owned());
            }
            code.insn(Insn::IntOp(op::NEWARRAY, type_code));
            Ok(format!("[{element}"))
        }
        Expr::New {
            constructor,
            args,
            ty,
            line,
            outer,
            ..
        } => new_instance(code, facades, constructor, args, ty, *line, outer.as_deref()),
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            target,
            ..
        } => {
            let pushed = expression(code, facades, operand)?;
            let wanted = descriptor(target)?;
            if pushed == wanted {
                return Ok(wanted);
            }
            if !wanted.starts_with('L') {
                // A boxed value class (`Duration?`) smart cast to its non-null type is unboxed with the
                // class's `unbox-impl`, not with its underlying wrapper (derived from kotlinc output:
                // `req.maxAge?.let { age > it }` reads `Duration.unbox-impl()J`).
                if let Type::Class { id, nullable: false, .. } = target
                    && value_class_underlying(id).as_deref() == Some(wanted.as_str())
                    && pushed == format!("L{};", id.internal_name())
                {
                    code.insn(Insn::Method(
                        op::INVOKEVIRTUAL,
                        id.internal_name(),
                        "unbox-impl".to_owned(),
                        format!("(){wanted}"),
                        false,
                    ));
                    return Ok(wanted);
                }
                // A boxed value that is known to be non-null is unboxed to its primitive, by its
                // wrapper's own accessor when it is that wrapper (`Long?` is `Long.longValue`).
                if crate::lambda::boxed(&wanted) == pushed {
                    let length = code.insns.len();
                    unbox_wrapper(code, &wanted);
                    // The value is that wrapper already: no cast.
                    code.insns.remove(length);
                    return Ok(wanted);
                }
                return crate::lambda::unbox_result(code, &wanted);
            }
            code.insn(Insn::Type(op::CHECKCAST, class_internal_name(target)?));
            Ok(wanted)
        }
        // `x as? T` for a type parameter is not checked: the value stays, and `null` stays `null`.
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SafeAs,
            operand,
            target: target @ Type::Param { .. },
            ..
        } => {
            let pushed = expression(code, facades, operand)?;
            if !pushed.starts_with('L') {
                return Err(
                    "a safe cast to a type parameter of a primitive is not lowered yet".to_owned(),
                );
            }
            match reified_operand(code, facades, target) {
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
                // (operation 2 is `SAFE_AS`).
                Some(ReifiedOperand::Marker(name)) => {
                    emit_reified_marker(code, 2, &name);
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Object".to_owned()));
                    return Ok(OBJECT_DESCRIPTOR.to_owned());
                }
                Some(ReifiedOperand::Bound(argument)) => {
                    reified_cast(code, facades, &argument, true)?;
                    // `as?` is nullable: a primitive's wrapper is the value.
                    return Ok(format!("L{};", bound_class(&argument)?));
                }
                None => {}
            }
            let end = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, end));
            code.op(op::POP);
            code.op(op::ACONST_NULL);
            code.mark(end);
            Ok(pushed)
        }
        // `x as? T`: the value when it is a `T`, else `null`, as kotlinc tests it with `instanceof`.
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SafeAs,
            operand,
            target,
            ..
        } => {
            // A safe cast to a primitive type is a cast to its wrapper, which is the result (derived from
            // kotlinc output: `s as? Int` is `instanceof java/lang/Integer`, `checkcast java/lang/Integer`
            // or `aconst_null`, as fixture safecastprim15u18 shows).
            let descriptor = crate::lambda::boxed(&descriptor(target)?);
            // A computed operand is evaluated once, into a temporary that both pushes read.
            let temporary = match operand.as_ref() {
                Expr::GetLocal { .. } => None,
                other => {
                    let pushed = expression(code, facades, other)?;
                    let slot = code.temporary(&pushed);
                    code.store(&pushed, slot);
                    Some((slot, pushed))
                }
            };
            let null = code.new_label();
            let end = code.new_label();
            push_safe_operand(code, facades, operand, &temporary)?;
            code.insn(Insn::Type(op::INSTANCEOF, class_internal_name(target)?));
            code.insn(Insn::Jump(op::IFEQ, null));
            push_safe_operand(code, facades, operand, &temporary)?;
            code.insn(Insn::Type(op::CHECKCAST, class_internal_name(target)?));
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(null);
            code.op(op::ACONST_NULL);
            code.mark(end);
            Ok(descriptor)
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::As,
            operand,
            target,
            ..
        } => {
            // `x as T` checks a non-null `T` with `Intrinsics.checkNotNull`, then casts.
            let pushed = expression(code, facades, operand)?;
            let wanted = descriptor(target)?;
            // A local or parameter of a non-null type is cast without the null check (kotlinc,
            // measured: `(s as Shape.Circle)` on a `Shape` parameter); a call's value keeps it even
            // when its type is not nullable (`thisRef.of(..) as BiDiBox<..>`, fixture `enum15g9b`).
            let operand_nullable = !matches!(operand.as_ref(), Expr::GetLocal { .. } | Expr::This { .. })
                || matches!(operand.ty(), Type::Flexible(..))
                || is_nullable(&operand.ty());
            match reified_operand(code, facades, target) {
                // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
                // (operation 1 is `AS`; the `checkcast Object` stays until inlining).
                Some(ReifiedOperand::Marker(name)) => {
                    emit_reified_marker(code, 1, &name);
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Object".to_owned()));
                    return Ok(OBJECT_DESCRIPTOR.to_owned());
                }
                Some(ReifiedOperand::Bound(argument)) => {
                    reified_cast(code, facades, &argument, false)?;
                    let wanted = descriptor(&argument)?;
                    if wanted.starts_with('L') {
                        return Ok(wanted);
                    }
                    // A primitive `as Int` is the value of the wrapper, unboxed as the call's type.
                    return crate::lambda::unbox_result(code, &wanted);
                }
                None => {}
            }
            // An unchecked cast to a type parameter is only the cast to its erasure, with the null check
            // when the parameter's bound is not nullable (`invoke`'s `lensSet(..) as R` for `R : IN : Any`;
            // derived from kotlinc output: the message names the parameter and the function).
            if let Type::Param { .. } = target {
                // A generic call's value (`setLens(value, target)` of a function type) is cast to the
                // parameter's erasure only, after the null check: its own cast goes (derived from
                // kotlinc output).
                let mut pushed = pushed;
                let length = code.insns.len();
                if length >= 2
                    && matches!(&code.insns[length - 1], Insn::Type(op::CHECKCAST, _))
                    && matches!(&code.insns[length - 2], Insn::Method(_, _, _, called, _)
                        if called.ends_with(")Ljava/lang/Object;"))
                    && matches!(operand.as_ref(), Expr::Call { .. })
                {
                    code.insns.pop();
                    pushed = OBJECT_DESCRIPTOR.to_owned();
                }
                if !is_nullable(target) && operand_nullable {
                    // A local is loaded again after the check, where a call's value is duplicated.
                    let reload = match (operand.as_ref(), code.insns().last()) {
                        (Expr::GetLocal { .. }, Some(Insn::Var(op::ALOAD, slot))) => Some(*slot),
                        _ => None,
                    };
                    if reload.is_none() {
                        code.op(op::DUP);
                    }
                    code.insn(Insn::Ldc(Constant::String(format!(
                        "null cannot be cast to non-null type {}.{}",
                        kotlin_name(target, code, facades)?,
                        code.function_name
                    ))));
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "checkNotNull".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                        false,
                    ));
                    if let Some(slot) = reload {
                        code.insn(Insn::Var(op::ALOAD, slot));
                    }
                }
                if pushed != wanted && wanted.starts_with('L') {
                    code.insn(Insn::Type(
                        op::CHECKCAST,
                        wanted
                            .trim_start_matches('L')
                            .trim_end_matches(';')
                            .to_owned(),
                    ));
                }
                return Ok(wanted);
            }
            if !wanted.starts_with('L') {
                return Err("a cast to a primitive type is not lowered yet".to_owned());
            }
            if !is_nullable(target) && operand_nullable {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String(format!(
                    "null cannot be cast to non-null type {}",
                    kotlin_name(target, code, facades)?
                ))));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
            if pushed != wanted {
                code.insn(Insn::Type(op::CHECKCAST, class_internal_name(target)?));
            }
            Ok(wanted)
        }
        Expr::If {
            condition,
            then,
            otherwise: Some(otherwise),
            ty,
            ..
        } => if_value(code, facades, condition, then, otherwise, &descriptor(ty)?),
        Expr::Lambda(lambda) => crate::lambda::lambda(code, facades, lambda),
        Expr::IsInitialized {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch,
            ..
        } => is_initialized(code, facades, symbol, dispatch.as_deref()),
        // An enum value is compared by reference, as kotlinc compares it (`it.method == this`).
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if !is_null_constant(left)
            && !is_null_constant(right)
            && [left, right].iter().any(|value| {
                matches!(value.ty(), Type::Class { id, .. } if facades.is_enum(&id.internal_name()))
            }) =>
        {
            expression(code, facades, left)?;
            expression(code, facades, right)?;
            let different = code.new_label();
            let end = code.new_label();
            code.insn(Insn::Jump(op::IF_ACMPNE, different));
            code.push_int(1);
            code.insn(Insn::Jump(op::GOTO, end));
            code.mark(different);
            code.push_int(0);
            code.mark(end);
            Ok("Z".to_owned())
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if platform_wrapper_primitive(left).is_some()
            && platform_wrapper_primitive(right).is_some() =>
        {
            platform_object_equality(code, facades, left, right)?;
            Ok("Z".to_owned())
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if is_reference_operand(left)
            && is_reference_operand(right)
            && !is_null_constant(left)
            && !is_null_constant(right) =>
        {
            // `==` of references is the value of `Intrinsics.areEqual`, as kotlinc has it. A right
            // operand on a later line (`name == other\n.trim()`) moves the line back to the start
            // of the equality before `areEqual` (derived from kotlinc output: `p5` in
            // `allnop15s8a`, `line 2: 23` after the `trim` expansion's `line 3: 13`).
            let start = expr_start_line(left);
            expression(code, facades, left)?;
            code.inline_right_after_inline = matches!(&**left, Expr::Call { function, .. } if function.flags.inline);
            let right_value = expression(code, facades, right);
            code.inline_right_after_inline = false;
            right_value?;
            if start != 0 && code.last_line() != Some(code.map_line(start)) && right.line() > start
            {
                let mapped = code.map_line(start);
                code.line_replace_here(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        // A reference to a top-level function (`String::toInt`), an extension, or a static member
        // (`Period::parse`) is the lambda that calls it.
        // A reference to a Kotlin function given to a Java functional interface is an indy of a bridge method
        // (`Thread(::run2)`).
        // A reference that is a function value for a wrapper (a mapped JDK member's `Map.merge(k, v, ::add)`, or an
        // `in` projection whose parameters are not all `Any?`) is the `FunctionN` it is, adapted by a wrapper.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            line,
            sam: Some((interface, method, projected)),
            via_function,
            ..
        } if *via_function
            || (*projected
                && !function
                    .params
                    .iter()
                    .all(|value| descriptor(&value.ty).is_ok_and(|d| d == OBJECT_DESCRIPTOR))) =>
        {
            crate::lambda::reference_via_function(code, facades, expr, interface, method, *line)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound,
            line,
            sam: Some((interface, method, projected)),
            ..
        } => crate::lambda::java_sam_reference(
            code,
            facades,
            function,
            bound.as_deref(),
            interface,
            method,
            *projected,
            *line,
        ),
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } if crate::reference::needs_lambda(function) => {
            let mut lambda = crate::library::reference_lambda(function, false, None, ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        // A member of a companion or an `object` (`Duration.Companion::parseIsoString`) is called on
        // the singleton, which the lambda reads where it is. An implicit object receiver (`::parse`
        // inside the object) is a bound reference instead: kotlinc passes `H.INSTANCE` to its class
        // (derived from kotlinc output, `H$ACCEPT$1` of `ordlambda15s5i`).
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            ty,
            line,
            local_number,
            local_path,
                ..
        } if matches!(receiver.as_ref(), Expr::Object { implicit: false, .. })
            && crate::reference::needs_lambda(function)
            && !is_value_class_type(&function.return_type) =>
        {
            let mut lambda =
                crate::library::reference_lambda(function, false, Some(receiver), ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::reference_instance(code, facades, function, ty, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Constructor(constructor),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::constructor_reference_instance(
                code,
                facades,
                constructor,
                ty,
                *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A property reference given to a Java functional interface (`Optional.map(String::length)`) is a class
        // of its own that kotlinc wraps (`PropertyReference1Impl`); not lowered, and not a function value.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(_),
            sam: Some(_),
            ..
        } => Err(
            "a property reference given to a Java functional interface is not lowered yet (row 15s4i16g1)"
                .to_owned(),
        ),
        // A reference to a member property, as a function value, is the lambda that reads it.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_member_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::property_instance(code, facades, property, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A top-level property (`::greeting`) or an extension property (`User::upper`) is a class of its
        // own, which reads its getter in the file's facade.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_plain_file_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::property_instance(code, facades, property, *line);
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A member property bound to a receiver (`user::name`) is a class that takes the receiver.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: Some(receiver),
            line,
            local_number,
            local_path,
            ..
        } if crate::reference::is_bound_member_property(property) => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::bound_property_instance(
                code, facades, property, receiver, *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        // A reference to a member property, as a function value, is the lambda that reads it.
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Property(property),
            bound: None,
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            let mut lambda = crate::library::property_lambda(property, ty, *line)?;
            lambda.local_number = *local_number;
            lambda.local_path = local_path.clone();
            crate::lambda::lambda(code, facades, &lambda)
        }
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            ty,
            line,
            local_number,
            local_path,
                ..
        } => {
            code.reference_number = (*local_number != 0).then_some(*local_number);
            code.reference_path = local_path.clone();
            let res = crate::reference::bound_reference_instance(
                code, facades, function, ty, receiver, *line,
            );
            code.reference_number = None;
            code.reference_path.clear();
            res
        }
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            line,
        } if is_safe_primitive_equality(left, right) => {
            safe_primitive_equality(code, facades, left, right, *line)
        }
        // `b == true` of a `Boolean?` is the value of `Intrinsics.areEqual` with the boxed
        // primitive, as kotlinc has it.
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } if is_mixed_equality(left, right)
            && !is_null_constant(left)
            && !is_null_constant(right)
            && [left, right]
                .iter()
                .any(|side| descriptor(&side.ty()).is_ok_and(|d| d == "Z")) =>
        {
            // The equality is a call: a constant or local operand marks its own line, and the call
            // marks its start line again before `areEqual` (derived from kotlinc output: `(a ?: b)
            // == true` over lines, `letelvis15s4`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
            let start = expr_start_line(left);
            reference_operand(code, facades, left)?;
            if let Expr::Const { line, .. } | Expr::GetLocal { line, .. } = right.as_ref()
                && *line > start
                && start != 0
            {
                let mapped = code.map_line(*line);
                code.line_mark(mapped);
            }
            reference_operand(code, facades, right)?;
            if start != 0 && code.last_line() != Some(code.map_line(start)) && right.line() > start
            {
                let mapped = code.map_line(start);
                code.line_mark(mapped);
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "areEqual".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            Ok("Z".to_owned())
        }
        Expr::Comparison { .. } | Expr::Equality { .. } | Expr::And { .. } | Expr::Or { .. } => {
            condition_value(code, facades, expr)
        }
        // `x is T` as a value is the `instanceof` result itself, as kotlinc pushes it.
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::Is,
            operand,
            target,
            ..
        } => {
            instance_test(code, facades, operand, target)?;
            Ok("Z".to_owned())
        }
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::NotIs,
            ..
        } => condition_value(code, facades, expr),
        // An extension function value (`"a".f(1)`) takes its receiver as its first argument.
        Expr::Call {
            function,
            dispatch: Some(value),
            extension: Some(extension),
            args,
            safe: false,
            ty,
            line,
            ..
        } if function.name == "invoke"
            && matches!(&function.owner, Owner::Class(class) if class.package == "kotlin"
                && class.relative.starts_with("Function")) =>
        {
            let mut with_receiver = vec![Argument::Value((**extension).clone())];
            with_receiver.extend(args.iter().cloned());
            crate::lambda::invoke(code, facades, value, function, &with_receiver, ty, *line)
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            type_args,
            args,
            safe: false,
            line,
            ..
        } if function.flags.inline && function.flags.body_class.is_some() => {
            crate::library::expand(
                code,
                facades,
                function,
                type_args,
                Some(receiver),
                args,
                *line,
            )
        }
        Expr::Call {
            function,
            dispatch: None,
            extension: Some(receiver),
            args,
            safe: false,
            line,
            ..
        } => match &function.owner {
            Owner::Local(key) => call_local(code, facades, function, *key, Some(receiver), args),
            Owner::Package {
                facade: Some(facade),
                ..
            } => {
                // Compile-time constant folding of `String.trimMargin` and `String.trimIndent`
                // on constant string literals (`ConstEvaluationLowering` in kotlinc).
                if facade == "kotlin/text/StringsKt"
                    && let Expr::Const {
                        value: kt_front::fir::Constant::String(text),
                        ..
                    } = receiver.as_ref()
                    && let Some(folded) = fold_string_trim(&function.name, text, args)
                {
                    code.line(*line);
                    code.insn(Insn::Ldc(Constant::String(folded)));
                    return Ok("Ljava/lang/String;".to_owned());
                }
                call_static_extension(
                    code,
                    facades,
                    function,
                    &facade.clone(),
                    receiver,
                    args,
                    *line,
                )
            }
            Owner::Package { facade: None, .. } => match &function.origin {
                Origin::Source { file } => {
                    let facade = facades[*file].clone();
                    call_static_extension(code, facades, function, &facade, receiver, args, *line)
                }
                _ => Err(format!(
                    "an extension call of `{}` is not lowered yet",
                    function.name
                )),
            },
            _ => Err(format!(
                "an extension call of `{}` is not lowered yet",
                function.name
            )),
        },
        Expr::Call {
            function,
            dispatch: Some(dispatch),
            extension: Some(extension),
            args,
            safe: false,
            ..
        } if matches!(function.owner, Owner::Class(_)) => {
            // kotlinc marks a call's start line before its receivers.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
            let start = expr_start_line(expr);
            if start != 0 {
                code.line(start);
            }
            call_member_extension(code, facades, dispatch, extension, function, args, expr.line())
        }
        Expr::Call { safe: true, .. } => safe_call_with(code, facades, expr, None),
        Expr::Block { statements, .. } => {
            // A block's value is its last statement, which is an expression.
            let Some((Statement::Expr(value), rest)) = statements.split_last() else {
                return Err("a block without a value is not lowered yet".to_owned());
            };
            // The locals of an `if` branch's block end where its value is computed, before the branch's end
            // (kotlinc's scope of a `val` in an `if` branch: the instruction before the merge's return).
            let scoped = std::mem::take(&mut code.branch_block);
            let scope = code.open_scope();
            block_statements(code, facades, rest)?;
            code.line(value.line());
            let pushed = expression(code, facades, value)?;
            if scoped {
                let end = code.here();
                code.close_scope(scope, end);
            }
            Ok(pushed)
        }
        Expr::Try {
            body,
            catches,
            finally,
            ty,
            line,
            ..
        } => try_expression(
            code,
            facades,
            TryParts {
                body,
                catches,
                finally: finally.as_deref(),
                result: &descriptor(ty)?,
                line: *line,
                copy_line: false,
            },
        ),
        Expr::GetProperty {
            property,
            dispatch: Some(receiver),
            safe: true,
            ty,
            line,
            ..
        } => safe_property_with(code, facades, property, receiver, ty, *line, None),
        Expr::Elvis { left, right, .. } => {
            // `left ?: right`: the left value stays when it is not null, else it is popped and the
            // right value is computed. A safe call on the left is the same test on its receiver, and
            // its result stays unboxed when it is primitive, as kotlinc has it.
            let discarding = std::mem::take(&mut code.elvis_statement);
            if let Expr::Call { safe: true, .. } = left.as_ref() {
                code.safe_discard = discarding;
                // A safe call of an inline function with a function value (`x?.let(handler) ?: y`,
                // not a lambda literal) is the left side of the elvis, a condition: its line is
                // written at once after the expansion, before the cast (derived from kotlinc output,
                // `handlelines15s7h`).
                let value_argument = matches!(left.as_ref(), Expr::Call { function, args, .. }
                    if function.flags.inline
                        && function.name == "let"
                        && args.first().is_some_and(|a| {
                            matches!(a, Argument::Value(value) if !matches!(value, Expr::Lambda(_)))
                        }));
                let was_condition = code.inside_condition;
                let inside_condition =
                    std::mem::replace(&mut code.inside_condition, value_argument || was_condition);
                let result = safe_call_with(code, facades, left, Some(right));
                code.inside_condition = inside_condition;
                return result;
            }
            if let Expr::GetProperty {
                property,
                dispatch: Some(receiver),
                safe: true,
                ty,
                line,
                ..
            } = left.as_ref()
            {
                return safe_property_with(
                    code,
                    facades,
                    property,
                    receiver,
                    ty,
                    *line,
                    Some(right),
                );
            }
            // The elvis is a block whose temporary holds the left value: its declaration marks the
            // line where the left value starts, before the value is computed.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            let left_start = expr_start_line(left);
            if left_start != 0 {
                code.line(left_start);
            }
            // The end of an enclosing elvis whose left value this one is: a value found not null
            // here goes there at once (`a ?: b ?: c` jumps from `a`'s test to the end, derived
            // from kotlinc output).
            let outer_end = code.elvis_end.take();
            let end = code.new_label();
            let nested = matches!(left.as_ref(), Expr::Elvis { left: inner, .. }
                if !matches!(inner.as_ref(), Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }));
            if nested {
                code.elvis_end = Some(end);
            }
            let inside_condition = std::mem::replace(&mut code.inside_condition, true);
            let descriptor = expression(code, facades, left);
            code.inside_condition = inside_condition;
            code.elvis_end = None;
            let mut descriptor = descriptor?;
            if !descriptor.starts_with('L') {
                return Err("an elvis of a primitive value is not lowered yet".to_owned());
            }
            // A generic call on the LHS (`labels[key] ?: "UNMAPPED"`) erased to `Object` is cast
            // to its class before `dup; ifnonnull`, so the merge stack frame carries that class.
            // A generic property on the LHS (`p.second ?: ""` on `Pair<String, String?>`, `getSecond` erased
            // to `Object`) is cast the same way (derived from kotlinc output, `forelvis15s7k`).
            if matches!(left.as_ref(), Expr::Call { .. } | Expr::GetProperty { safe: false, .. })
                && descriptor == OBJECT_DESCRIPTOR
                && let Some(id) = erased_class(&left.ty())
            {
                // A nullable primitive of a generic result is cast to its wrapper (`Map<String, Int>.get` is
                // `Integer`, not `kotlin/Int`).
                let target = match id.internal_name().as_str() {
                    "kotlin/Int" => "java/lang/Integer".to_owned(),
                    "kotlin/Long" => "java/lang/Long".to_owned(),
                    "kotlin/Double" => "java/lang/Double".to_owned(),
                    "kotlin/Float" => "java/lang/Float".to_owned(),
                    "kotlin/Short" => "java/lang/Short".to_owned(),
                    "kotlin/Byte" => "java/lang/Byte".to_owned(),
                    "kotlin/Char" => "java/lang/Character".to_owned(),
                    "kotlin/Boolean" => "java/lang/Boolean".to_owned(),
                    other => jvm_name(other),
                };
                if target != "java/lang/Object" {
                    code.insn(Insn::Type(op::CHECKCAST, target.clone()));
                    descriptor = format!("L{target};");
                }
            }
            // A primitive elvis over an erased `Object` (`m[k] ?: 0` on a `Map<String, Int>`): the left value
            // is cast to the wrapper of the elvis's primitive type, as its type is (derived from kotlinc output).
            // The nullable `Int?` of a generic result is `kotlin/Int` in the descriptor of the call.
            let kotlin_class = |wanted: &str| {
                let name = match wanted {
                    "I" => "Int",
                    "J" => "Long",
                    "D" => "Double",
                    "F" => "Float",
                    "B" => "Byte",
                    "S" => "Short",
                    "Z" => "Boolean",
                    "C" => "Char",
                    _ => "",
                };
                format!("Lkotlin/{name};")
            };
            if let Ok(wanted) = self::descriptor(&expr.ty())
                && (descriptor == OBJECT_DESCRIPTOR || descriptor == kotlin_class(&wanted))
                && !wanted.starts_with('L')
                && wanted != "V"
                && self::descriptor(&right.ty()).is_ok_and(|right| right == wanted)
            {
                let wrapper = crate::lambda::boxed(&wanted);
                code.insn(Insn::Type(op::CHECKCAST, wrapper[1..wrapper.len() - 1].to_owned()));
                descriptor = wrapper;
            }
            // A primitive elvis over a wrapper (`(length ?: 0L).toInt()` with `length: Long?`): the
            // left value is unboxed where it is not null, and the right primitive is computed where it
            // is (kotlinc 2.4.21, measured on `jvm15g9f`). A right value that throws (`toIntOrNull() ?:
            // throw ..`) takes the same shape (derived from kotlinc output, `ParserKt.parseStatus`).
            if let Ok(wanted) = self::descriptor(&expr.ty())
                && !wanted.starts_with('L')
                && wanted != "V"
                && crate::lambda::boxed(&wanted) == descriptor
                && (is_nothing(&right.ty())
                    || self::descriptor(&right.ty()).is_ok_and(|right| right == wanted))
            {
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                let method = match wanted.as_str() {
                    "I" => "intValue",
                    "B" => "byteValue",
                    "S" => "shortValue",
                    "Z" => "booleanValue",
                    "C" => "charValue",
                    "J" => "longValue",
                    "D" => "doubleValue",
                    _ => "floatValue",
                };
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    descriptor[1..descriptor.len() - 1].to_owned(),
                    method.to_owned(),
                    format!("(){wanted}"),
                    false,
                ));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                expression(code, facades, right)?;
                code.mark(end);
                return Ok(wanted);
            }
            // The test is on the line where the elvis starts, and the right value on its own line
            // (`when { ... } ?: EMPTY_STREAM` over several lines).
            let start = expr_start_line(left);
            if start != 0 {
                code.line(start);
            }
            // A left value known not to be null (`(x as String?)` of a non-null parameter `x`) always
            // jumps: kotlinc's `RedundantNullCheckMethodTransformer` turns its `dup; ifnonnull` into a
            // `goto`, and the `pop` and the right side are dead (derived from kotlinc output, the
            // `tri15g6go` fixture: `aload_0; checkcast String; goto end`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt:transformTrivialNullJump
            if code.top_is_non_null_local() {
                code.insn(Insn::Jump(op::GOTO, outer_end.unwrap_or(end)));
            } else {
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNONNULL, outer_end.unwrap_or(end)));
            }
            // In the left value of another elvis, the right value's line is on the `pop` (derived
            // from kotlinc output: `loadPath(path) ?: loadPath(index) ?: NOT_FOUND`).
            if outer_end.is_some() && right.line() != 0 {
                code.line(right.line());
            }
            code.op(op::POP);
            if outer_end.is_none() && right.line() != 0 {
                code.line(right.line());
            }
            let mut right_descriptor = expression(code, facades, right)?;
            // A primitive that is the wrapper of the left side's type is boxed to it.
            if !right_descriptor.starts_with('L')
                && crate::lambda::boxed(&right_descriptor) == descriptor
            {
                right_descriptor = crate::lambda::box_value(code, &right_descriptor);
            }
            if right_descriptor != descriptor
                && !right_descriptor.starts_with('L')
                && !is_nothing(&right.ty())
            {
                return Err("the sides of an elvis have different types".to_owned());
            }
            // A right value of a subclass (`?: EMPTY_STREAM`, a `ByteArrayInputStream` for an
            // `InputStream`) is cast to the elvis's class, as kotlinc casts a `when` branch.
            if right_descriptor.starts_with('L')
                && right_descriptor != descriptor
                && descriptor != OBJECT_DESCRIPTOR
                && !is_nothing(&right.ty())
                && !matches!(
                    right.as_ref(),
                    Expr::Const {
                        value: kt_front::fir::Constant::Null,
                        ..
                    }
                )
                && self::descriptor(&expr.ty()).is_ok_and(|elvis| elvis == descriptor)
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    descriptor[1..descriptor.len() - 1].to_owned(),
                ));
            }
            code.mark(end);
            Ok(descriptor)
        }
        Expr::NotNull { operand, .. } => {
            // `value!!`: the value is checked with `Intrinsics.checkNotNull`, which keeps it on the
            // stack.
            let pushed = expression(code, facades, operand)?;
            // An operand already read as a primitive (an `Int?` local smart cast to `Int` after
            // `y = 4`) is not null: kotlinc writes no check there (derived from kotlinc output of
            // `var y: Int? = null; y = 4; run { println(y!! + 1) }`, sweep `s15u12c`; kotlinc reads it
            // with `checkcast Number; intValue`, row 15u12c).
            if !pushed.starts_with('L') && !pushed.starts_with('[') {
                return Ok(pushed);
            }
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNull".to_owned(),
                "(Ljava/lang/Object;)V".to_owned(),
                false,
            ));
            // A wrapper or erased `Object` result of a primitive type (`m.get(k)!!` of `Int`) is read as the
            // primitive, as kotlinc does: `dup; checkNotNull; checkcast Number; intValue` (derived from kotlinc
            // output, fixture `platprint15s4i12`).
            if let Ok(wanted) = descriptor(&expr.ty())
                && !wanted.starts_with('L')
            {
                if pushed == crate::lambda::boxed(&wanted) {
                    return Ok(unbox_wrapper(code, &wanted));
                }
                if pushed == OBJECT_DESCRIPTOR {
                    return crate::lambda::unbox_result(code, &wanted);
                }
            }
            Ok(pushed)
        }
        Expr::EnumEntry { class, name, .. } => {
            let owner = class.internal_name();
            let descriptor = format!("L{owner};");
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner,
                name.clone(),
                descriptor.clone(),
            ));
            Ok(descriptor)
        }
        Expr::AnonymousObject {
            class,
            captures,
            super_params,
            ..
        } => {
            let name = class.internal_name();
            code.insn(Insn::Type(op::NEW, name.clone()));
            code.op(op::DUP);
            let mut descriptors = String::new();
            for capture in captures {
                descriptors.push_str(&match capture {
                    Capture::Local { id, .. } => load_capture(code, *id)?,
                    Capture::This => load_current_this(code)?,
                    Capture::Receiver { key, ty } => load_receiver(code, *key, ty)?,
                });
            }
            // The lifted superclass arguments were evaluated into their temporaries before `new`.
            for (id, _) in super_params {
                descriptors.push_str(&load_local(code, *id)?);
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                name.clone(),
                "<init>".to_owned(),
                format!("({descriptors})V"),
                false,
            ));
            Ok(format!("L{name};"))
        }
        // A companion used implicitly inside its own class is `this`, as kotlinc loads it; one named
        // explicitly (`Companion.a(3)`, `C(5)` for the companion's `invoke`) is read from its field
        // (measured with kotlinc 2.4.21, probe `jvm15g9f`).
        Expr::Object {
            class,
            companion_of: Some(_),
            implicit: true,
            ..
        } if code.this_class.as_deref() == Some(class.internal_name().as_str()) => {
            load_this(code, class)
        }
        Expr::Object {
            class,
            companion_of,
            implicit,
            ..
        } => {
            // An implicit call on the enclosing object (`square(n)` inside `object Shapes`) uses `this`;
            // an explicit object reference (`BasicAuth(...)`) loads `INSTANCE`.
            if *implicit
                && companion_of.is_none()
                && code.this_class.as_deref() == Some(class.internal_name().as_str())
            {
                return load_this(code, class);
            }
            let descriptor = if class.internal_name() == "kotlin/String$Companion" {
                "Lkotlin/jvm/internal/StringCompanionObject;".to_owned()
            } else {
                format!("L{};", class.internal_name())
            };
            let class_internal = class.internal_name();
            let (owner, field) = match companion_of {
                _ if class_internal == "kotlin/String$Companion" => (
                    "kotlin/jvm/internal/StringCompanionObject".to_owned(),
                    "INSTANCE".to_owned(),
                ),
                Some(outer)
                    if facades.is_interface(&outer.internal_name())
                        && (code.owner == class_internal
                            || code.owner.starts_with(&format!("{class_internal}$"))) =>
                {
                    (class_internal.clone(), "$$INSTANCE".to_owned())
                }
                Some(outer) => (
                    outer.internal_name(),
                    class
                        .relative
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                ),
                None => (class_internal, "INSTANCE".to_owned()),
            };
            code.insn(Insn::Field(op::GETSTATIC, owner, field, descriptor.clone()));
            Ok(descriptor)
        }
        Expr::Super { class, .. } => load_this(code, class),
        // `Int.MAX_VALUE` and the other primitive companion constants are inlined as their values.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => {
            let Some(constant) = primitive_companion_constant(symbol) else {
                return Err(format!("{}: no primitive companion constant", symbol.name));
            };
            let desc = descriptor(&symbol.ty)?;
            push_constant(code, &constant, &desc);
            Ok(desc)
        }
        // A library's top-level `const val` (`kotlin.math.PI`) is inlined as the `ConstantValue` of its field in the
        // facade class, as kotlinc does (derived from kotlinc output: `println(PI)` is `ldc2_w 3.141592653589793`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch: None,
            ..
        } if symbol.is_const
            && matches!(symbol.origin, Origin::Kotlin)
            && let Owner::Package {
                facade: Some(facade),
                ..
            } = &symbol.owner
            && let Some(constant) = facades.java_const_value(facade, &symbol.name) =>
        {
            let desc = descriptor(&symbol.ty)?;
            push_constant(code, &constant, &desc);
            Ok(desc)
        }
        // A `const val` property read is inlined as its compile-time constant value.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => {
            let owner_key = match (&symbol.owner, &symbol.origin) {
                (Owner::Class(class), _) => Some(class.internal_name()),
                (Owner::Package { .. }, Origin::Source { file }) => Some(facades[*file].clone()),
                _ => None,
            };
            if let Some(owner_key) = owner_key
                && let Some(constant) = facades.const_value(&owner_key, &symbol.name)
            {
                let desc = descriptor(&symbol.ty)?;
                push_constant(code, &constant, &desc);
                return Ok(desc);
            }
            Err(format!(
                "{}: const val has no compile-time constant value",
                symbol.name
            ))
        }
        // `Char.code` is an extension property: a `Char` is an `int` on the stack, so it is the value.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "code"
            && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char") =>
        {
            expression(code, facades, receiver)?;
            // kotlinc expands the `@InlineOnly` getter, and the expansion resets its last line, so the
            // next line mark of the same line is written again (`LineNumberMapper`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
            code.line_reset_at = Some(code.line_count());
            code.char_code_reset_at = Some(code.line_count());
            Ok("I".to_owned())
        }
        // `value.javaClass` is the `getClass()` of the value, as kotlinc calls it on `Object`; a safe
        // read of a null value is null.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            safe,
            ..
        } if symbol.name == "javaClass" => {
            expression(code, facades, receiver)?;
            if *safe {
                let null = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, null));
                code.get_class();
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(null);
                code.op(op::POP);
                code.op(op::ACONST_NULL);
                code.mark(end);
            } else {
                code.get_class();
            }
            Ok("Ljava/lang/Class;".to_owned())
        }
        // `T::class` as a value is a `KClass`.
        Expr::ClassLiteral {
            class,
            bound: None,
            reified,
            ..
        } => kclass_value(code, class, reified.as_deref()),
        // `x::class` of a bound value: the value's runtime class (`Object.getClass`), then its `KClass`.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitClassReference
        Expr::ClassLiteral {
            bound: Some(bound),
            ..
        } => {
            expression(code, facades, bound)?;
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Object".to_owned(),
                "getClass".to_owned(),
                "()Ljava/lang/Class;".to_owned(),
                false,
            ));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Reflection".to_owned(),
                "getOrCreateKotlinClass".to_owned(),
                "(Ljava/lang/Class;)Lkotlin/reflect/KClass;".to_owned(),
                false,
            ));
            Ok("Lkotlin/reflect/KClass;".to_owned())
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "java"
            && matches!(receiver.as_ref(), Expr::ClassLiteral { bound: None, .. }) =>
        {
            let Expr::ClassLiteral { class, reified, .. } = receiver.as_ref() else {
                unreachable!("the guard matches a class literal")
            };
            class_java(code, class, reified.as_deref())
        }
        // A library's top-level extension property (`KClass.java`) is read through its static getter.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            line,
            ..
        } if matches!(symbol.origin, Origin::Kotlin)
            && matches!(
                &symbol.owner,
                Owner::Package {
                    facade: Some(_),
                    ..
                }
            ) =>
        {
            let Owner::Package {
                facade: Some(facade),
                ..
            } = &symbol.owner
            else {
                unreachable!("the guard matches a facade")
            };
            let receiver_descriptor = match &symbol.receiver {
                Some(ty) => descriptor(ty)?,
                None => return Err(format!("{}: a property without a receiver", symbol.name)),
            };
            let descriptor = descriptor(&symbol.ty)?;
            let getter = symbol
                .getter_jvm
                .as_ref()
                .and_then(|(name, _)| name.clone())
                .unwrap_or_else(|| getter_name(&symbol.name));
            let method_descriptor = format!("({receiver_descriptor}){descriptor}");
            // An `@InlineOnly` getter is private in its class file, so kotlinc expands its body in place, as for a
            // call (`(-2.5).absoluteValue` is `ldc2_w; invokestatic Math.abs`).
            // Kotlin: libraries/stdlib/jvm/src/kotlin/util/MathJVM.kt:absoluteValue
            // The `@InlineOnly` of a property is on its synthetic `getX$annotations` method, not on the getter.
            if let Some(part) = &symbol.part
                && facades
                    .library_method(
                        part,
                        &format!("{getter}$annotations"),
                        &format!("({receiver_descriptor})V"),
                    )
                    .is_ok_and(|method| method.inline_only)
            {
                let flags = kt_front::symbols::FunctionFlags {
                    inline: true,
                    body_class: Some(part.clone()),
                    ..Default::default()
                };
                let member = FunctionSymbol {
                    name: symbol.name.clone(),
                    owner: symbol.owner.clone(),
                    type_params: symbol.type_params.clone(),
                    receiver: symbol.receiver.clone(),
                    params: Vec::new(),
                    return_type: symbol.ty.clone(),
                    visibility: symbol.visibility,
                    modality: symbol.modality,
                    flags,
                    jvm_name: Some(getter),
                    jvm_descriptor: Some(method_descriptor),
                    origin: symbol.origin,
                    declaration: None,
                    contract: Rc::new(Vec::new()),
                };
                code.call_result = Some(descriptor.clone());
                return crate::library::expand(code, facades, &member, &[], Some(receiver), &[], *line);
            }
            expression(code, facades, receiver)?;
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                getter,
                method_descriptor,
                false,
            ));
            Ok(descriptor)
        }
        // A top-level extension property is read through its static getter, which takes the receiver.
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if matches!(symbol.owner, Owner::Package { .. })
            && matches!(symbol.origin, Origin::Source { .. }) =>
        {
            let Origin::Source { file } = symbol.origin else {
                unreachable!("the guard matches a source property")
            };
            let facade = facades
                .get(file)
                .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
                .clone();
            let receiver_descriptor = match &symbol.receiver {
                Some(ty) => descriptor(ty)?,
                None => return Err(format!("{}: a property without a receiver", symbol.name)),
            };
            expression(code, facades, receiver)?;
            let descriptor = descriptor(&symbol.ty)?;
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                getter_name(&symbol.name),
                format!("({receiver_descriptor}){descriptor}"),
                false,
            ));
            Ok(descriptor)
        }
        // A property of a value class with no field of its own (`Result.isFailure`) is read with
        // the class's static getter, which takes the underlying value, as kotlinc calls it
        // (`Result.isFailure-impl(Ljava/lang/Object;)Z`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(property),
            dispatch: Some(receiver),
            line,
            ..
        } if is_value_class_type(&receiver.ty())
            && property.constructor_parameter.is_none()
            && property.field_jvm.is_none()
            && matches!(property.origin, Origin::Kotlin)
            && let Owner::Class(class) = &property.owner =>
        {
            let underlying = value_class_underlying(class)
                .ok_or_else(|| format!("{}: the underlying type is unknown", property.name))?;
            expression(code, facades, receiver)?;
            let name = property
                .getter_jvm
                .as_ref()
                .and_then(|(name, _)| name.clone())
                .unwrap_or_else(|| getter_name(&property.name));
            let name = if name.ends_with("-impl") { name } else { format!("{name}-impl") };
            let returned = descriptor(&property.ty)?;
            // The getter is a call, marked on its line (again after an inline expansion).
            let mapped = code.map_line(*line);
            code.line_mark(mapped);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                class.internal_name(),
                name,
                format!("({underlying}){returned}"),
                false,
            ));
            Ok(returned)
        }
        Expr::GetProperty {
            dispatch: Some(receiver),
            ..
        } if is_value_class_type(&receiver.ty()) => expression(code, facades, receiver),
        // `Colour.Red.name` of an enum entry is the entry's name as a constant (kotlinc, measured on `enumpub15r10a`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch: Some(receiver),
            ..
        } if symbol.name == "name"
            && matches!(symbol.origin, Origin::Builtin)
            && matches!(&**receiver, Expr::EnumEntry { .. }) =>
        {
            let Expr::EnumEntry { name, .. } = &**receiver else {
                unreachable!("the guard checked the receiver")
            };
            code.insn(Insn::Ldc(Constant::String(name.clone())));
            Ok("Ljava/lang/String;".to_owned())
        }
        Expr::GetProperty {
            property,
            dispatch,
            line,
            ..
        } => get_property(code, facades, property, dispatch.as_deref(), *line),
        Expr::SetProperty {
            property,
            dispatch,
            value,
            ..
        } => {
            set_property(code, facades, property, dispatch.as_deref(), value)?;
            Ok("V".to_owned())
        }
        Expr::When {
            subject,
            branches,
            ty,
            exhaustive,
            line,
            ..
        } => {
            let result = if is_unit(ty) || is_nothing(ty) {
                None
            } else {
                Some(descriptor(ty)?)
            };
            when_expression(
                code,
                facades,
                subject.as_ref(),
                branches,
                result.as_deref(),
                *exhaustive,
                *line,
            )
        }
        Expr::SetLocal { id, value, .. } => {
            set_local(code, facades, *id, value)?;
            Ok("V".to_owned())
        }
        Expr::Break { loop_key, .. } => {
            let (_, end) = code.loop_labels(*loop_key)?;
            code.insn(Insn::Jump(op::GOTO, end));
            Ok("V".to_owned())
        }
        Expr::Continue { loop_key, .. } => {
            let (next, _) = code.loop_labels(*loop_key)?;
            code.insn(Insn::Jump(op::GOTO, next));
            Ok("V".to_owned())
        }
        Expr::If {
            condition,
            then,
            otherwise,
            ty,
            ..
        } if is_unit(ty) => {
            if_statement(code, facades, condition, then, otherwise.as_deref())?;
            Ok("V".to_owned())
        }
        Expr::Throw { value, line } => {
            // An `if` thrown is a value of the expected `Throwable`: each branch is cast to it
            // (derived from kotlinc output: `throw if (e is F) e else F(..)` has `checkcast
            // Throwable` in both branches, `BiDiBodyLensSpec.toLens$lambda$0`).
            // A branch smart-cast from a value that is a `Throwable` already is not cast to its
            // smart type: fir2ir casts it only where the expected type needs it.
            let stripped;
            let value: &Expr<'a> = match value.as_ref() {
                Expr::If {
                    condition,
                    then,
                    otherwise: Some(otherwise),
                    ty,
                    line,
                } if throwable_smart_cast(facades, then).is_some()
                    || throwable_smart_cast(facades, otherwise).is_some() =>
                {
                    let strip = |branch: &Expr<'a>| {
                        throwable_smart_cast(facades, branch)
                            .cloned()
                            .unwrap_or_else(|| branch.clone())
                    };
                    stripped = Expr::If {
                        condition: condition.clone(),
                        then: Box::new(strip(then)),
                        otherwise: Some(Box::new(strip(otherwise))),
                        ty: ty.clone(),
                        line: *line,
                    };
                    &stripped
                }
                other => other,
            };
            expression_returning(code, facades, value, "Ljava/lang/Throwable;")?;
            if is_control_flow(value) {
                code.line(*line);
            }
            code.op(op::ATHROW);
            Ok("V".to_owned())
        }
        // A `return@label` of an inlined lambda leaves the lambda's body with its value, which goes to
        // the end of the body, where the lambda's value is (kotlinc's `iconst_0; goto` to the test
        // of `filter`'s predicate; derived from kotlinc output, `DefaultCookieStorage.retrieve`).
        Expr::Return { target, value, line }
            if code
                .lambda_returns
                .iter()
                .any(|(key, ..)| key == target) =>
        {
            let index = code
                .lambda_returns
                .iter()
                .rposition(|(key, ..)| key == target)
                .expect("a lambda with the target is found");
            let (label, wanted) = (
                code.lambda_returns[index].1,
                code.lambda_returns[index].2.clone(),
            );
            code.lambda_returns[index].3 = true;
            if let Some(value) = value {
                let descriptor = expression(code, facades, value)?;
                if wanted == "V" {
                    discard(code, &descriptor);
                } else if descriptor != wanted
                    && !(descriptor.starts_with(['L', '[']) && wanted.starts_with(['L', '[']))
                {
                    if !descriptor.starts_with(['L', '['])
                        && crate::lambda::boxed(&descriptor) == wanted
                    {
                        crate::lambda::box_value(code, &descriptor);
                    } else {
                        return Err(format!(
                            "a return of {descriptor} from an inlined lambda of {wanted} is not lowered yet (line {line})"
                        ));
                    }
                }
            } else if wanted != "V" {
                return Err(format!(
                    "a return without a value from an inlined lambda of {wanted} is not lowered yet (line {line})"
                ));
            }
            code.insn(Insn::Jump(op::GOTO, label));
            Ok("V".to_owned())
        }
        // A `return` of an inline function being expanded (or of a lambda inside it) leaves the expansion with
        // its value, which goes to the expansion's end, as kotlinc has it.
        Expr::Return { target, value, line }
            if code
                .frames
                .iter()
                .any(|frame| frame.return_key == Some(*target)) =>
        {
            code.returns += 1;
            let frame = code
                .frames
                .iter()
                .rev()
                .find(|frame| frame.return_key == Some(*target))
                .expect("a frame with the target is found");
            let (label, wanted) = (frame.return_label, frame.return_descriptor.clone());
            if let Some(value) = value {
                let descriptor = expression(code, facades, value)?;
                if descriptor != wanted {
                    if !descriptor.starts_with('L')
                        && wanted.starts_with('L')
                        && crate::lambda::boxed(&descriptor) == wanted
                    {
                        crate::lambda::box_value(code, &descriptor);
                    } else {
                        return Err(format!(
                            "a return of {descriptor} from an inline function of {wanted} is not lowered yet (line {line})"
                        ));
                    }
                }
            }
            code.insn(Insn::Jump(op::GOTO, label));
            Ok("V".to_owned())
        }
        Expr::Return { value, line, .. } => {
            code.returns += 1;
            // A `return Unit` of a function that returns `void` is a plain `return`: the `Unit` object is
            // not loaded (derived from kotlinc output, row 15r19q5).
            let void_result = code.function_descriptor.ends_with(")V");
            let value = match value.as_deref() {
                Some(unit) if is_unit_object(unit) && void_result && !code.is_lambda && code.frames.is_empty() => None,
                _ => value.as_ref(),
            };
            match value {
                Some(value) => {
                    // A platform value's not-null check holds the value in a temporary taken before the
                    // value is computed (`irLetS`); the temporary is left out (`dup`) unless the check
                    // has the line of a type operator inside the value, which marks it between the
                    // store and the load.
                    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
                    let platform_check = code.returns_non_null
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && platform_text(value).is_some();
                    let check = platform_check.then(|| PlatformCheck::begin(code));
                    // A library expansion's generic value is checked before its cast
                    // (`library::expand`).
                    code.checked_before_cast = false;
                    if platform_check
                        && matches!(value.as_ref(), Expr::Call { function, .. } if function.flags.inline)
                    {
                        code.check_before_cast = platform_text(value).map(|text| (code.library_depth + 1, text));
                    }
                    // A value returned from a `try` body is held in a temporary taken before it is
                    // computed, which kotlinc's optimizations remove: its slot stays taken (the
                    // `catch` takes it again), and the `nop` that ends an expansion stays before the
                    // return, which marks its line again (derived from kotlinc output, `compslot15s4`).
                    let try_return = code.try_bodies > 0 && code.frames.is_empty() && !code.is_lambda;
                    let saved = code.save_slots();
                    if try_return {
                        let returned = code
                            .function_descriptor
                            .rfind(')')
                            .map(|close| code.function_descriptor[close + 1..].to_owned())
                            .unwrap_or_default();
                        code.temporary(&returned);
                    }
                    // An `if` returned for a supertype of its own class casts each branch, as an
                    // expression body's does (`return if (c) { .. } else ".."` as `CharSequence`).
                    let wanted_return = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned())
                        .filter(|_| !code.is_lambda && code.frames.is_empty());
                    let mut descriptor = match &wanted_return {
                        Some(wanted) if matches!(value.as_ref(), Expr::If { .. }) => {
                            expression_returning(code, facades, value, wanted)?
                        }
                        _ => expression(code, facades, value)?,
                    };
                    // A platform `Int!` value returned for a primitive result is checked and unboxed, as kotlinc
                    // does (`dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast Number; intValue; ireturn`;
                    // derived from kotlinc output, row 15r35aq9).
                    if let Some(wanted) = &wanted_return
                        && !wanted.starts_with('L')
                        && descriptor == crate::lambda::boxed(wanted)
                        && matches!(value.ty(), Type::Flexible(..))
                    {
                        descriptor = unbox_platform_operand(code, descriptor, value, wanted, true)?;
                    }
                    if try_return {
                        code.free_temporaries(saved);
                    }
                    code.check_before_cast = None;
                    let checked_before_cast = std::mem::take(&mut code.checked_before_cast);
                    let check = check.map(|check| check.end(code));
                    // The value of an `@InlineOnly` call is returned without the `nop` that ends its expansion.
                    if code.expansion_inline_only
                        && matches!(value.as_ref(), Expr::Call { .. })
                        && !try_return
                    {
                        code.drop_last_nop();
                    }
                    if try_return && *line != 0 && code.ends_with_nop() {
                        code.line_again(*line);
                    }
                    // A platform value returned for a non-null type is checked, as an expression
                    // body's is.
                    if code.returns_non_null
                        && !checked_before_cast
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && (descriptor.starts_with('L') || descriptor.starts_with('['))
                        && let Some(text) = platform_text(value)
                    {
                        let return_line = code.last_line();
                        let kept = check.is_some_and(|check| check.emit(code, text));
                        if kept && let Some(line) = return_line {
                            code.raw_line(line);
                        }
                    }
                    // A platform local returned for a non-null type is checked with `checkNotNull`
                    // before its load, as a platform local given to a non-null parameter is
                    // (`val base = if (..) Duration.ZERO else ..; return base`, derived from kotlinc output).
                    if code.returns_non_null
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && matches!(value.as_ref(), Expr::GetLocal { .. })
                        && matches!(value.ty(), Type::Flexible(..))
                        && descriptor.starts_with('L')
                    {
                        check_platform_slot(code);
                    }
                    // An erased generic call's value (`lens(v, t)` of `<R : OUT>`) is cast to the
                    // function's result, as the call's value is coerced (derived from kotlinc output).
                    let wanted_result = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned());
                    if descriptor == OBJECT_DESCRIPTOR
                        && !code.is_lambda
                        && code.frames.is_empty()
                        && matches!(value.as_ref(), Expr::Call { function, .. }
                            if matches!(function.return_type, Type::Param { .. }))
                        && let Some(wanted) = wanted_result
                        && wanted.starts_with('L')
                        && wanted != descriptor
                    {
                        code.insn(Insn::Type(op::CHECKCAST, wanted[1..wanted.len() - 1].to_owned()));
                        descriptor = wanted;
                    }
                    // The `return` marks its line at the return instruction, which a value on
                    // other lines (`a\n.b()`) has left.
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
                    if *line != 0 && matches!(value.as_ref(), Expr::GetProperty { .. }) {
                        code.line_return(*line);
                    } else if *line != 0
                        && code.line_reset_at == Some(code.line_count())
                        && matches!(value.as_ref(), Expr::Call { function, args, .. }
                            if function.flags.inline
                                && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))))
                    {
                        // After an inline call with a lambda, kotlinc has forgotten its last line, so
                        // the `return` writes its line again even when it is the same (`return
                        // b.use { it.available() }`; an `@InlineOnly` call without a lambda, `return
                        // s.isEmpty()`, leaves none; derived from kotlinc output, `useintret15s7`).
                        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
                        let mapped = code.map_line(*line);
                        code.line_mark(mapped);
                    } else if *line != 0 {
                        code.line(*line);
                    }
                    // A value of a subclass or an implementation is cast to the declared result, as an
                    // expression body's is (`return object : Base(..) {}`, `return sub` for `Base`);
                    // a `null` is not (derived from kotlinc output).
                    let declared = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned());
                    if let Some(wanted) = &declared
                        && descriptor.starts_with('L')
                        && wanted.starts_with('L')
                        && descriptor != *wanted
                        && wanted != OBJECT_DESCRIPTOR
                        && !matches!(value.as_ref(), Expr::Const { value: kt_front::fir::Constant::Null, .. })
                    {
                        code.insn(Insn::Type(op::CHECKCAST, wanted[1..wanted.len() - 1].to_owned()));
                        descriptor = wanted.clone();
                    }
                    // A primitive returned from a function whose result is boxed (`Int?`) is boxed.
                    let wanted = code
                        .function_descriptor
                        .rfind(')')
                        .map(|close| code.function_descriptor[close + 1..].to_owned());
                    if let Some(wanted) = wanted
                        && !descriptor.starts_with('L')
                        && wanted.starts_with('L')
                        && crate::lambda::boxed(&descriptor) == wanted
                    {
                        crate::lambda::box_value(code, &descriptor);
                        descriptor = wanted;
                    }
                    code.return_value(&descriptor);
                }
                None => code.op(op::RETURN),
            }
            Ok("V".to_owned())
        }
        Expr::IncDec {
            target,
            function,
            prefix,
            line,
            ..
        } => {
            let discarded = std::mem::take(&mut code.statement_increment);
            if let Expr::GetLocal { id, .. } = &**target {
                return increment_local(code, *id, &function.name, *prefix, discarded, *line);
            }
            // `x++` on an `Int?` local smart cast to `Int`, as a statement: read with `intValue`, the old value
            // in a temporary, then the sum boxed back into the local (derived from kotlinc output, row 15u12a:
            // `aload; intValue; istore_1; iload_1; iconst_1; iadd; Integer.valueOf; astore_0`).
            if let Expr::TypeOp { operand, .. } = &**target
                && let Expr::GetLocal { id, .. } = &**operand
                && let Some(result) = increment_boxed_int_local(code, *id, &function.name, *prefix, discarded)
            {
                return result;
            }
            // Other smart-cast targets are not lowered yet (row 15u12a).
            if let Expr::TypeOp { .. } = &**target {
                return Err(format!(
                    "line {line}: increment of a smart-cast value in this form is not lowered yet (row 15u12a)"
                ));
            }
            increment_property(code, facades, target, &function.name, *prefix, discarded, *line)
        }
        other => Err(format!("unsupported expression at line {}", other.line())),
    }
}

/// A constant `String` part of a template (a literal text).
fn is_literal_part(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::String(_),
            ..
        }
    )
}

/// The element descriptor of an array of a value class: the class itself (`UInt[]`, `[Lkotlin/UInt;`), not
/// its underlying `int`, so its elements are boxed by `box-impl` (derived from kotlinc output, fixture
/// uprint15u13f1 and sweep s15u13f1a: `listOf(u, 5u)`).
fn value_class_element(ty: &Type) -> Option<String> {
    match ty {
        Type::Class { id, .. } if is_primitive_value_class(ty) => {
            Some(format!("L{};", id.internal_name()))
        }
        _ => None,
    }
}

/// A library value class part (`UInt`, `ULong`) of a string template, read as its underlying value, is
/// its `toString-impl(underlying)` (`"$u"` is `UInt.toString-impl(I)`). Returns whether it was written.
// Derived from kotlinc output, fixture uprint15u13f1: `iload_0; invokestatic UInt.toString-impl(I)`
// alone, and `append(Object)` of the result inside a `StringBuilder`.
fn value_class_part_to_string(code: &mut Code<'_>, part: &Expr<'_>, descriptor: &str) -> bool {
    let Type::Class {
        id,
        nullable: false,
        ..
    } = part.ty()
    else {
        return false;
    };
    match value_class_underlying(&id) {
        Some(underlying) if underlying == descriptor && is_primitive_value_class(&part.ty()) => {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                id.internal_name(),
                "toString-impl".to_owned(),
                format!("({underlying})Ljava/lang/String;"),
                false,
            ));
            true
        }
        _ => false,
    }
}

/// A string template. A single value is `String.valueOf`; otherwise a `StringBuilder` gets each
/// part: a one-character text as a `char`, other text as a `String`, and values by their type.
fn template<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    parts: &[&Expr<'a>],
    template_line: u32,
) -> Result<String, String> {
    // A template whose parts are all compile-time constants is one `ldc`, also a single part.
    if let Some(text) = constant_text(facades, parts) {
        code.insn(Insn::Ldc(Constant::String(text)));
        return Ok("Ljava/lang/String;".to_owned());
    }
    // A value class part is appended as its `toString()` (`W(x=ab)`), which is not lowered yet: refused
    // rather than appended as its underlying value, which prints other bytes at run time.
    if let Some(part) = parts.iter().find(|part| {
        !is_literal_part(part)
            && matches!(part.ty(), Type::Class { id, .. } if VALUE_CLASSES.with(|table| table.borrow().contains_key(&id.internal_name())))
    }) {
        return Err(format!(
            "line {}: a value class in a string template: its toString() is not lowered yet (row 15u5c2)",
            part.line()
        ));
    }
    if let [single] = parts {
        code.template_part = std::ptr::from_ref(*single) as usize;
        let descriptor = expression_keeping_wrapper(code, facades, single);
        code.template_part = 0;
        let descriptor = descriptor?;
        // A library value class (`UInt`, `ULong`) alone is its `toString-impl`, with no `valueOf`.
        if value_class_part_to_string(code, single, &descriptor) {
            return Ok("Ljava/lang/String;".to_owned());
        }
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:normalizeArgument
        // and callToString: a Byte or Short is widened to Int (`valueOf(I)`); a primitive is its own `valueOf`.
        let parameter = match descriptor.as_str() {
            "B" | "S" | "I" => "I".to_owned(),
            "C" | "J" | "F" | "D" | "Z" => descriptor,
            _ => "Ljava/lang/Object;".to_owned(),
        };
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/String".to_owned(),
            "valueOf".to_owned(),
            format!("({parameter})Ljava/lang/String;"),
            false,
        ));
        return Ok("Ljava/lang/String;".to_owned());
    }
    let builder = "java/lang/StringBuilder";
    code.insn(Insn::Type(op::NEW, builder.to_owned()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        builder.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    // 23 values or more (consecutive literals counting once) are appended to a temporary builder, 23
    // at a time, each chain's result dropped.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:lowerConcatenationPlain
    const MAX_STRING_CONCAT_DEPTH: usize = 23;
    let is_literal = is_literal_part;
    let units = parts
        .iter()
        .enumerate()
        .filter(|(index, part)| !(is_literal(part) && *index > 0 && is_literal(parts[index - 1])))
        .count();
    let temporary = (units >= MAX_STRING_CONCAT_DEPTH).then(|| {
        let slot = code.temporary("Ljava/lang/StringBuilder;");
        code.store("Ljava/lang/StringBuilder;", slot);
        slot
    });
    let mut unit = 0usize;
    let mut index = 0;
    while index < parts.len() {
        if let Some(slot) = temporary
            && unit.is_multiple_of(MAX_STRING_CONCAT_DEPTH)
        {
            code.load("Ljava/lang/StringBuilder;", slot);
        }
        let part_line = parts[index].line();
        let mut changed_line = false;
        let parameter = match parts[index] {
            Expr::Const {
                value: kt_front::fir::Constant::String(first),
                ..
            } => {
                // Consecutive string literals from flattened templates (`"...xx" + ".${code}"`)
                // fold into one `append`, as kotlinc's `StringConcatenationLowering` folds them.
                let mut merged = first.clone();
                while let Some(Expr::Const {
                    value: kt_front::fir::Constant::String(next),
                    ..
                }) = parts.get(index + 1)
                {
                    merged.push_str(next);
                    index += 1;
                }
                let mut chars = merged.encode_utf16();
                match (chars.next(), chars.next()) {
                    (Some(unit), None) => {
                        code.push_int(i32::from(unit));
                        "C".to_owned()
                    }
                    _ => {
                        if part_line != 0 && part_line != template_line {
                            code.line(part_line);
                            changed_line = true;
                        }
                        code.insn(Insn::Ldc(Constant::String(merged)));
                        "Ljava/lang/String;".to_owned()
                    }
                }
            }
            other => {
                if part_line != 0 && part_line != template_line {
                    code.line(part_line);
                    changed_line = true;
                }
                let mut descriptor = expression_keeping_wrapper(code, facades, other)?;
                // A library value class part is appended as its `toString-impl` result, as an `Object`.
                if value_class_part_to_string(code, other, &descriptor) {
                    descriptor = OBJECT_DESCRIPTOR.to_owned();
                }
                // A part on another line than the template's: an `@InlineOnly` expansion on its own
                // line ends with a `nop` on that line, which kotlinc does not write before the
                // template's line (its `markLineNumberAfterInlineIfNeeded` only resets the last line).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
                // Derived from kotlinc output: `it.s + it.str\n.orEmpty()` (`takelet15s5d`).
                if changed_line {
                    code.drop_line_start_nop();
                }
                // A generic call's erased `Object` whose type is `String` is cast and appended as
                // a `String` (kotlinc materializes the call at its type).
                // So is a generic property's (`pair.first`).
                if descriptor == OBJECT_DESCRIPTOR
                    && matches!(other, Expr::Call { .. } | Expr::GetProperty { .. })
                    && self::descriptor(&other.ty()).as_deref() == Ok("Ljava/lang/String;")
                {
                    code.insn(Insn::Type(op::CHECKCAST, "java/lang/String".to_owned()));
                    descriptor = "Ljava/lang/String;".to_owned();
                }
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmStringConcatenationLowering.kt:normalizeArgument
                // A Byte or Short is widened to Int and appended as `append(I)`.
                match descriptor.as_str() {
                    "B" | "S" => "I".to_owned(),
                    "I" | "Z" | "C" | "J" | "D" | "F" | "Ljava/lang/String;" => descriptor,
                    _ => "Ljava/lang/Object;".to_owned(),
                }
            }
        };
        index += 1;
        if changed_line && template_line != 0 {
            code.line(template_line);
        }
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            builder.to_owned(),
            "append".to_owned(),
            format!("({parameter})Ljava/lang/StringBuilder;"),
            false,
        ));
        unit += 1;
        if temporary.is_some()
            && (unit.is_multiple_of(MAX_STRING_CONCAT_DEPTH) || index >= parts.len())
        {
            code.op(op::POP);
        }
    }
    if let Some(slot) = temporary {
        code.load("Ljava/lang/StringBuilder;", slot);
    }
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        builder.to_owned(),
        "toString".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        false,
    ));
    Ok("Ljava/lang/String;".to_owned())
}

fn constant<'a>(code: &mut Code<'a>, value: &kt_front::fir::Constant) -> Result<String, String> {
    use kt_front::fir::Constant as C;
    match value {
        C::String(text) => {
            code.insn(Insn::Ldc(Constant::String(text.clone())));
            Ok("Ljava/lang/String;".to_owned())
        }
        C::Int(number) => {
            code.push_int(*number);
            Ok("I".to_owned())
        }
        C::Boolean(flag) => {
            code.push_int(i32::from(*flag));
            Ok("Z".to_owned())
        }
        C::Char(unit) => {
            code.push_int(i32::from(*unit));
            Ok("C".to_owned())
        }
        C::Null => {
            code.op(op::ACONST_NULL);
            Ok("Ljava/lang/Object;".to_owned())
        }
        C::Long(number) => {
            match number {
                0 => code.op(op::LCONST_0),
                1 => code.op(op::LCONST_1),
                _ => code.insn(Insn::Ldc(Constant::Long(*number))),
            }
            Ok("J".to_owned())
        }
        C::Double(number) => {
            if *number == 0.0 && number.is_sign_positive() {
                code.op(op::DCONST_0);
            } else if *number == 1.0 {
                code.op(op::DCONST_1);
            } else {
                code.insn(Insn::Ldc(Constant::Double(*number)));
            }
            Ok("D".to_owned())
        }
        C::Float(number) => {
            if *number == 0.0 && number.is_sign_positive() {
                code.op(op::FCONST_0);
            } else if *number == 1.0 {
                code.op(op::FCONST_1);
            } else if *number == 2.0 {
                code.op(op::FCONST_2);
            } else {
                code.insn(Insn::Ldc(Constant::Float(*number)));
            }
            Ok("F".to_owned())
        }
        // A `Byte` or `Short` constant is an `int` on the stack, as kotlinc pushes it.
        C::Byte(number) => {
            code.push_int(i32::from(*number));
            Ok("B".to_owned())
        }
        C::Short(number) => {
            code.push_int(i32::from(*number));
            Ok("S".to_owned())
        }
    }
}

fn is_println<'a>(function: &FunctionSymbol<'a>) -> bool {
    function.name == "println"
        && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io")
}

/// The value of an `Int` expression made of literals, which kotlinc folds at compile time. The
/// arithmetic wraps as the JVM's does, and a division by zero is left to run.
/// Whether a property declaration has the `const` modifier.
pub fn is_const_property(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .is_some_and(|declaration| declaration.modifiers.has("const"))
}

/// The value of a `const val` of a primitive companion (`Int.MAX_VALUE`, `Double.NaN`, `Char.SIZE_BITS`),
/// or `None` for any other property. The companion's class file has only the getters, and `kotlin/Int`
/// has no class file at all, so the frontend reads the constant from the builtins: kotlinc folds every
/// read to its value (`ldc`, `iconst`, `ldc2_w`). The values are the `const val` initializers.
// Kotlin: libraries/stdlib/src/kotlin/Primitives.kt:Byte.Companion, Short.Companion, Int.Companion,
// Long.Companion, Float.Companion, Double.Companion (the `const val` initializers, at 9180ce6a)
// Kotlin: libraries/stdlib/src/kotlin/Char.kt:Char.Companion (MIN_VALUE, MAX_VALUE, SIZE_BYTES, SIZE_BITS)
pub fn primitive_companion_constant(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<Constant> {
    let Owner::Class(class) = &property.owner else {
        return None;
    };
    let owner = class.internal_name();
    let primitive = owner.strip_prefix("kotlin/")?.strip_suffix("$Companion")?;
    Some(match (primitive, property.name.as_str()) {
        ("Byte", "MIN_VALUE") => Constant::Int(-128),
        ("Byte", "MAX_VALUE") => Constant::Int(127),
        ("Short", "MIN_VALUE") => Constant::Int(-32768),
        ("Short", "MAX_VALUE") => Constant::Int(32767),
        ("Char", "MIN_VALUE") => Constant::Int(0),
        ("Char", "MAX_VALUE") => Constant::Int(0xFFFF),
        ("Int", "MIN_VALUE") => Constant::Int(i32::MIN),
        ("Int", "MAX_VALUE") => Constant::Int(i32::MAX),
        ("Long", "MIN_VALUE") => Constant::Long(i64::MIN),
        ("Long", "MAX_VALUE") => Constant::Long(i64::MAX),
        ("Float", "MIN_VALUE") => Constant::Float(f32::from_bits(1)),
        ("Float", "MAX_VALUE") => Constant::Float(f32::MAX),
        ("Float", "POSITIVE_INFINITY") => Constant::Float(f32::INFINITY),
        ("Float", "NEGATIVE_INFINITY") => Constant::Float(f32::NEG_INFINITY),
        // `-(0.0F/0.0F)` is written as the canonical NaN, 0x7fc00000 (derived from kotlinc 2.4.21 output).
        ("Float", "NaN") => Constant::Float(f32::from_bits(0x7FC0_0000)),
        ("Double", "MIN_VALUE") => Constant::Double(f64::from_bits(1)),
        ("Double", "MAX_VALUE") => Constant::Double(f64::MAX),
        ("Double", "POSITIVE_INFINITY") => Constant::Double(f64::INFINITY),
        ("Double", "NEGATIVE_INFINITY") => Constant::Double(f64::NEG_INFINITY),
        // `-(0.0/0.0)` is written as the canonical NaN, 0x7ff8000000000000 (derived from kotlinc 2.4.21 output).
        ("Double", "NaN") => Constant::Double(f64::from_bits(0x7FF8_0000_0000_0000)),
        (_, "SIZE_BYTES") => Constant::Int(match primitive {
            "Byte" => 1,
            "Short" | "Char" => 2,
            "Int" | "Float" => 4,
            "Long" | "Double" => 8,
            _ => return None,
        }),
        (_, "SIZE_BITS") => Constant::Int(match primitive {
            "Byte" => 8,
            "Short" | "Char" => 16,
            "Int" | "Float" => 32,
            "Long" | "Double" => 64,
            _ => return None,
        }),
        _ => return None,
    })
}

/// The text of a string template whose parts are all compile-time constants (literals, `const val`
/// references, constant `Int` expressions), which kotlinc folds into one `ldc`.
/// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
/// (the pass; the string conversion of each constant type is derived from kotlinc 2.4.21 output).
fn constant_text(facades: &Module<'_>, parts: &[&Expr<'_>]) -> Option<String> {
    let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
        const_key(symbol, &|file| facades[file].clone())
            .and_then(|(owner, name)| facades.const_value(&owner, &name))
    };
    parts
        .iter()
        .map(|part| constant_part_in(part, &lookup))
        .collect()
}

/// The text of one constant part, as kotlinc's string conversion writes it.
fn constant_part_in(part: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<String> {
    match part {
        Expr::Const { value, .. } => literal_text(value),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => {
            constant_value_text(&lookup(symbol)?, &descriptor(&symbol.ty).ok()?)
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => constant_value_text(
            &primitive_companion_constant(symbol)?,
            &descriptor(&symbol.ty).ok()?,
        ),
        // An `Int` expression of constants (`B + 1`), folded like `Int` literals.
        Expr::Call { .. } => constant_int_with(part, lookup).map(|n| n.to_string()),
        _ => None,
    }
}

/// The string conversion of a literal; `None` for a null or a non-finite floating point value.
fn literal_text(value: &kt_front::fir::Constant) -> Option<String> {
    use kt_front::fir::Constant as Literal;
    Some(match value {
        Literal::String(s) => s.clone(),
        Literal::Int(n) => n.to_string(),
        Literal::Short(n) => n.to_string(),
        Literal::Byte(n) => n.to_string(),
        Literal::Long(n) => n.to_string(),
        Literal::Char(c) => char::from_u32(u32::from(*c))?.to_string(),
        Literal::Boolean(b) => b.to_string(),
        Literal::Double(d) => java_double_text(*d)?,
        Literal::Float(f) => java_float_text(*f)?,
        Literal::Null => return None,
    })
}

/// The string conversion of a `const val` by its `ConstantValue` and its descriptor (`ty`), since
/// `Char`, `Short`, `Byte` and `Boolean` are stored as `Int`.
fn constant_value_text(value: &Constant, ty: &str) -> Option<String> {
    Some(match (value, ty) {
        (Constant::String(s), _) => s.clone(),
        (Constant::Int(n), "C") => char::from_u32(u32::try_from(*n).ok()?)?.to_string(),
        (Constant::Int(n), "Z") => (*n != 0).to_string(),
        (Constant::Int(n), "I" | "S" | "B") => n.to_string(),
        (Constant::Long(n), "J") => n.to_string(),
        (Constant::Float(f), "F") => java_float_text(*f)?,
        (Constant::Double(d), "D") => java_double_text(*d)?,
        _ => return None,
    })
}

/// `Double.toString`: the shortest digits that read back, plain for `1e-3 <= |v| < 1e7`, else
/// `d.dddE<exp>`. Kotlin: derived from kotlinc output (`"d=" + 1.5` is `ldc "d=1.5"`).
fn java_double_text(value: f64) -> Option<String> {
    value
        .is_finite()
        .then(|| java_fp_text(&format!("{:e}", value.abs()), value.is_sign_negative()))
}

/// `Float.toString`, the same rule as `java_double_text` on the `f32` digits.
fn java_float_text(value: f32) -> Option<String> {
    value
        .is_finite()
        .then(|| java_fp_text(&format!("{:e}", value.abs()), value.is_sign_negative()))
}

fn java_fp_text(scientific: &str, negative: bool) -> String {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let sign = if negative { "-" } else { "" };
    if (-3..7).contains(&exponent) {
        if exponent >= 0 {
            let int_len = exponent as usize + 1;
            let mut padded = digits;
            while padded.len() < int_len + 1 {
                padded.push('0');
            }
            format!("{sign}{}.{}", &padded[..int_len], &padded[int_len..])
        } else {
            format!("{sign}0.{}{}", "0".repeat((-exponent - 1) as usize), digits)
        }
    } else {
        let rest = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{rest}E{exponent}", &digits[..1])
    }
}

/// Whether a property declaration or constructor parameter has the `@JvmField` annotation.
pub fn is_jvm_field(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property.is_jvm_field
}

/// Compile-time folding of `String.trimMargin(prefix)` and `String.trimIndent()` on constant strings.
/// Kotlin: libraries/stdlib/src/kotlin/text/Indent.kt
fn fold_string_trim(name: &str, text: &str, args: &[Argument<'_>]) -> Option<String> {
    fn split_lines(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut start = 0;
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\r' {
                out.push(&s[start..i]);
                i += if bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            } else if bytes[i] == b'\n' {
                out.push(&s[start..i]);
                i += 1;
                start = i;
            } else {
                i += 1;
            }
        }
        out.push(&s[start..]);
        out
    }
    let is_blank = |line: &str| line.chars().all(char::is_whitespace);
    match name {
        "trimMargin" => {
            let prefix = match args {
                [] | [Argument::Default] => "|",
                [
                    Argument::Value(Expr::Const {
                        value: kt_front::fir::Constant::String(p),
                        ..
                    }),
                ] if !p.chars().all(char::is_whitespace) => p.as_str(),
                _ => return None,
            };
            let lines = split_lines(text);
            let last_index = lines.len().saturating_sub(1);
            let mut result = Vec::new();
            for (index, line) in lines.iter().enumerate() {
                if (index == 0 || index == last_index) && is_blank(line) {
                    continue;
                }
                if let Some((first_non_ws, _)) =
                    line.char_indices().find(|(_, ch)| !ch.is_whitespace())
                    && line[first_non_ws..].starts_with(prefix)
                {
                    result.push(&line[first_non_ws + prefix.len()..]);
                } else {
                    result.push(*line);
                }
            }
            Some(result.join("\n"))
        }
        "trimIndent" if args.is_empty() => {
            let lines = split_lines(text);
            let min_indent = lines
                .iter()
                .filter(|line| !is_blank(line))
                .map(|line| line.chars().take_while(|ch| ch.is_whitespace()).count())
                .min()
                .unwrap_or(0);
            let last_index = lines.len().saturating_sub(1);
            let mut result = Vec::new();
            for (index, line) in lines.iter().enumerate() {
                if (index == 0 || index == last_index) && is_blank(line) {
                    continue;
                }
                if is_blank(line) {
                    result.push("");
                } else {
                    let byte_offset = line
                        .char_indices()
                        .nth(min_indent)
                        .map_or(line.len(), |(idx, _)| idx);
                    result.push(&line[byte_offset..]);
                }
            }
            Some(result.join("\n"))
        }
        _ => None,
    }
}

/// Resolves the value of a `const val` that an initializer reads, if it is already known.
pub type ConstLookup<'l> = &'l dyn Fn(&kt_front::symbols::PropertySymbol<'_>) -> Option<Constant>;

/// The key of a property's value in the module's constant table: its owner and name. A top-level
/// property is owned by its file facade (`file_facade` gives it by file index).
pub fn const_key(
    symbol: &kt_front::symbols::PropertySymbol<'_>,
    file_facade: &dyn Fn(usize) -> String,
) -> Option<(String, String)> {
    let owner = match (&symbol.owner, &symbol.origin) {
        (Owner::Class(class), _) => class.internal_name(),
        (Owner::Package { .. }, Origin::Source { file }) => file_facade(*file),
        _ => return None,
    };
    Some((owner, symbol.name.clone()))
}

/// The JVM `ConstantValue` of a `const val`'s initializer, if it can be folded at compile time.
/// The `const val`s it reads are resolved by `lookup`, so `const val B = A + 1` needs `A`.
pub fn const_property_value_in(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<Constant> {
    match expr {
        Expr::Const { value, .. } => match value {
            kt_front::fir::Constant::Int(n) => Some(Constant::Int(*n)),
            kt_front::fir::Constant::Long(n) => Some(Constant::Long(*n)),
            kt_front::fir::Constant::Short(n) => Some(Constant::Int(i32::from(*n))),
            kt_front::fir::Constant::Byte(n) => Some(Constant::Int(i32::from(*n))),
            kt_front::fir::Constant::Float(f) => Some(Constant::Float(*f)),
            kt_front::fir::Constant::Double(d) => Some(Constant::Double(*d)),
            kt_front::fir::Constant::Char(c) => Some(Constant::Int(i32::from(*c))),
            kt_front::fir::Constant::Boolean(b) => Some(Constant::Int(i32::from(*b))),
            kt_front::fir::Constant::String(s) => Some(Constant::String(s.clone())),
            kt_front::fir::Constant::Null => None,
        },
        Expr::Template { parts, .. } => {
            let mut text = String::new();
            for part in parts {
                text.push_str(&constant_part_in(part, lookup)?);
            }
            Some(Constant::String(text))
        }
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => lookup(symbol),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => primitive_companion_constant(symbol),
        _ => constant_int_with(expr, lookup).map(Constant::Int),
    }
}

/// The `Int` value of a constant expression whose `const val`s are resolved by `lookup`.
fn constant_int_with(expr: &Expr<'_>, lookup: ConstLookup<'_>) -> Option<i32> {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } => Some(*number),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if is_const_property(symbol) => match lookup(symbol)? {
            Constant::Int(n) => Some(n),
            _ => None,
        },
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } if primitive_companion_constant(symbol).is_some() => {
            match primitive_companion_constant(symbol)? {
                Constant::Int(n) => Some(n),
                _ => None,
            }
        }
        Expr::Call {
            function,
            dispatch: Some(left),
            extension: None,
            args,
            safe: false,
            ..
        } if matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Int") =>
        {
            let [Argument::Value(right)] = args.as_slice() else {
                return None;
            };
            int_binary(
                &function.name,
                constant_int_with(left, lookup)?,
                constant_int_with(right, lookup)?,
            )
        }
        _ => None,
    }
}

/// Emits the bytecode instruction that pushes a compile-time `Constant` onto the stack.
pub fn push_constant(code: &mut Code<'_>, constant: &Constant, descriptor: &str) {
    match constant {
        Constant::Int(n) => code.push_int(*n),
        Constant::Long(0) => code.op(op::LCONST_0),
        Constant::Long(1) => code.op(op::LCONST_1),
        Constant::Long(n) => code.insn(Insn::Ldc(Constant::Long(*n))),
        Constant::Float(f) if *f == 0.0 && f.is_sign_positive() => code.op(op::FCONST_0),
        Constant::Float(f) if *f == 1.0 => code.op(op::FCONST_1),
        Constant::Float(f) if *f == 2.0 => code.op(op::FCONST_2),
        Constant::Float(f) => code.insn(Insn::Ldc(Constant::Float(*f))),
        Constant::Double(d) if *d == 0.0 && d.is_sign_positive() => code.op(op::DCONST_0),
        Constant::Double(d) if *d == 1.0 => code.op(op::DCONST_1),
        Constant::Double(d) => code.insn(Insn::Ldc(Constant::Double(*d))),
        Constant::String(s) => {
            let _ = descriptor;
            code.insn(Insn::Ldc(Constant::String(s.clone())));
        }
        other => code.insn(Insn::Ldc(other.clone())),
    }
}

/// The `Int` operator `name` on two constants, as the JVM computes it (wrapping, shift distance masked).
/// Kotlin: compiler/frontend.common/src/org/jetbrains/kotlin/resolve/constants/evaluate/OperationsMapGenerated.kt:evalBinaryOp
fn int_binary(name: &str, left: i32, right: i32) -> Option<i32> {
    match name {
        "plus" => Some(left.wrapping_add(right)),
        "minus" => Some(left.wrapping_sub(right)),
        "times" => Some(left.wrapping_mul(right)),
        "div" if right != 0 => Some(left.wrapping_div(right)),
        "rem" if right != 0 => Some(left.wrapping_rem(right)),
        "shl" => Some(left.wrapping_shl(right as u32)),
        "shr" => Some(left.wrapping_shr(right as u32)),
        "ushr" => Some((left as u32).wrapping_shr(right as u32) as i32),
        "and" => Some(left & right),
        "or" => Some(left | right),
        "xor" => Some(left ^ right),
        _ => None,
    }
}

pub(crate) fn constant_int(expr: &Expr<'_>) -> Option<i32> {
    constant_int_in(expr, None)
}

fn constant_int_in(expr: &Expr<'_>, facades: Option<&Module<'_>>) -> Option<i32> {
    if let Some(facades) = facades
        && let Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } = expr
        && is_const_property(symbol)
    {
        let owner_key = match (&symbol.owner, &symbol.origin) {
            (Owner::Class(class), _) => Some(class.internal_name()),
            (Owner::Package { .. }, Origin::Source { file }) => Some(facades[*file].clone()),
            _ => None,
        };
        if let Some(owner_key) = owner_key
            && let Some(Constant::Int(n)) = facades.const_value(&owner_key, &symbol.name)
        {
            return Some(n);
        }
    }
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        extension: None,
        ..
    } = expr
        && let Some(Constant::Int(n)) = primitive_companion_constant(symbol)
    {
        return Some(n);
    }
    // A Java `static final int` field with a `ConstantValue` (`Deflater.DEFLATED`) is a compile-time
    // constant too: `Deflater.DEFLATED.toByte()` is `bipush 8` in kotlinc 2.4.21 output (derived).
    if let Some(facades) = facades
        && let Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            dispatch,
            ..
        } = expr
        && symbol.java_field
        && symbol.is_static
        && (dispatch.is_none() || matches!(dispatch.as_deref(), Some(Expr::Object { .. })))
        && let Owner::Class(class) = &symbol.owner
        && descriptor(&symbol.ty).ok().as_deref() == Some("I")
        && let Some(Constant::Int(n)) =
            facades.java_const_value(&jvm_name(&class.internal_name()), &symbol.name)
    {
        return Some(n);
    }
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } => Some(*number),
        Expr::Call {
            function,
            dispatch: Some(left),
            extension: None,
            args,
            safe: false,
            ..
        } if matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Int") =>
        {
            let [Argument::Value(right)] = args.as_slice() else {
                return None;
            };
            let (left, right) = (
                constant_int_in(left, facades)?,
                constant_int_in(right, facades)?,
            );
            int_binary(&function.name, left, right)
        }
        _ => None,
    }
}

fn double_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::DADD,
        "minus" => op::DSUB,
        "times" => op::DMUL,
        "div" => op::DDIV,
        "rem" => op::DREM,
        _ => return None,
    })
}

fn float_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::FADD,
        "minus" => op::FSUB,
        "times" => op::FMUL,
        "div" => op::FDIV,
        "rem" => op::FREM,
        _ => return None,
    })
}

/// A `Short`, `Byte` or `Char` operator on an `Int` operand (`Char` also takes a `Char` for `minus`):
/// the instruction, the result's descriptor and the narrowing of the result. `Short` and `Byte` give an
/// `Int`; `Char.plus(Int)` and `Char.minus(Int)` give a `Char` narrowed with `i2c`.
fn small_operator(
    class: &str,
    name: &str,
    receiver: &Expr<'_>,
    argument: &Expr<'_>,
) -> Option<(i32, &'static str, Option<i32>)> {
    let receiver = descriptor(&receiver.ty()).ok()?;
    let argument = descriptor(&argument.ty()).ok()?;
    let opcode = int_operator(name)?;
    match (class, receiver.as_str(), argument.as_str()) {
        ("kotlin/Short" | "kotlin/Byte", "S" | "B", "I")
            if matches!(name, "plus" | "minus" | "times" | "div" | "rem") =>
        {
            Some((opcode, "I", None))
        }
        ("kotlin/Char", "C", "I") if matches!(name, "plus" | "minus") => {
            Some((opcode, "C", Some(op::I2C)))
        }
        ("kotlin/Char", "C", "C") if name == "minus" => Some((opcode, "I", None)),
        _ => None,
    }
}

/// The kind that two numeric operands of an operator or a comparison are converted to: `S`, `B` and `I`
/// are `int`s (`I`), then `J`, `F` and `D`, each wider than the one before. `None` when a side is not
/// numeric (`Char`, `Boolean`, a reference).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt (derived from kotlinc
// output, probes mix2, mix3: `i + l` is `iload; i2l; lload; ladd`, `d - f` is `dload; fload; f2d; dsub`)
fn promoted_kind(left: &str, right: &str) -> Option<&'static str> {
    fn rank(desc: &str) -> Option<usize> {
        match desc {
            "I" | "S" | "B" => Some(0),
            "J" => Some(1),
            "F" => Some(2),
            "D" => Some(3),
            _ => None,
        }
    }
    Some(["I", "J", "F", "D"][rank(left)?.max(rank(right)?)])
}

/// Whether a pushed value is a numeric primitive (`S`, `B` and `C` are `int`s on the stack).
fn numeric_pushed(pushed: &str) -> bool {
    matches!(pushed, "I" | "S" | "B" | "C" | "J" | "F" | "D")
}

/// Converts the primitive on the stack to the kind `to` and returns `to` (`promoted_kind`).
fn convert_to_kind(code: &mut Code<'_>, pushed: &str, to: &'static str) -> String {
    convert_primitive(code, pushed, to);
    to.to_owned()
}

/// An arithmetic operator (`plus`, `minus`, `times`, `div`, `rem`) whose operands are of different numeric
/// kinds (`s + 1L`, `b * 2.0`, `i + s`, `i + d`, `d - f`): both operands are converted to the wider kind, the
/// receiver first, and the operator of that kind is applied. The same-kind operators and `Long` with an `Int`
/// have their own lowering, so they return `None` before anything is emitted.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt (derived from kotlinc
// output, probes mix2 `a1`..`a8`, `f4`..`f6`, mix4 `h1`, `h6`: `2` as a `Double` is `iconst_2; i2d`)
fn mixed_arithmetic<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    name: &str,
    argument: &Expr<'a>,
) -> Result<Option<String>, String> {
    if !matches!(name, "plus" | "minus" | "times" | "div" | "rem") {
        return Ok(None);
    }
    let (Ok(left), Ok(right)) = (descriptor(&receiver.ty()), descriptor(&argument.ty())) else {
        return Ok(None);
    };
    let Some(kind) = promoted_kind(&left, &right) else {
        return Ok(None);
    };
    let same_kind = left == right && !matches!(left.as_str(), "S" | "B");
    let int_argument = matches!(
        (left.as_str(), right.as_str()),
        ("I", "I") | ("J", "I") | ("S" | "B", "I")
    );
    if same_kind || int_argument {
        return Ok(None);
    }
    let opcode = match kind {
        "I" => int_operator(name),
        "J" => long_operator(name),
        "F" => float_operator(name),
        _ => double_operator(name),
    }
    .ok_or_else(|| format!("`{name}` of these operands is not lowered yet (row 15r44f)"))?;
    let pushed = expression(code, facades, receiver)?;
    if !numeric_pushed(&pushed) {
        return Err(format!(
            "`{name}` on a boxed operand is not lowered yet (row 15r44f2)"
        ));
    }
    convert_to_kind(code, &pushed, kind);
    code.operands.push(kind.to_owned());
    let pushed = expression(code, facades, argument);
    code.operands.pop();
    let pushed = pushed?;
    if !numeric_pushed(&pushed) {
        return Err(format!(
            "`{name}` on a boxed operand is not lowered yet (row 15r44f2)"
        ));
    }
    convert_to_kind(code, &pushed, kind);
    code.op(opcode);
    Ok(Some(kind.to_owned()))
}

/// The kind a `compareTo` of two primitives compares as: `I` (`Intrinsics.compare(II)I`), `J`
/// (`Intrinsics.compare(JJ)I`), `F` (`Float.compare(FF)I`) or `D` (`Double.compare(DD)I`). `Short`, `Byte` and
/// `Char` are `int`s; a `Char` is compared with a `Char` only.
/// A numeric constant of a comparison: an `Int` or `Long` by its value, or a `Float` or `Double`.
#[derive(Clone, Copy)]
enum ConstantNumber {
    Integral(i64),
    Floating(f64),
}

/// The numeric value of a constant operand of type `Int`, `Long`, `Float` or `Double`: a literal, a
/// primitive companion constant (`Double.NaN`) or a `const val`.
fn constant_number(expr: &Expr<'_>, facades: &Module<'_>) -> Option<ConstantNumber> {
    let value = match expr {
        Expr::Const { value, .. } => match value {
            kt_front::fir::Constant::Int(n) => Constant::Int(*n),
            kt_front::fir::Constant::Long(n) => Constant::Long(*n),
            kt_front::fir::Constant::Float(f) => Constant::Float(*f),
            kt_front::fir::Constant::Double(d) => Constant::Double(*d),
            _ => return None,
        },
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: None,
            ..
        } => match primitive_companion_constant(symbol) {
            Some(value) => value,
            None if is_const_property(symbol) => {
                let owner = match (&symbol.owner, &symbol.origin) {
                    (Owner::Class(class), _) => class.internal_name(),
                    (Owner::Package { .. }, Origin::Source { file }) => facades[*file].clone(),
                    _ => return None,
                };
                facades.const_value(&owner, &symbol.name)?
            }
            None => return None,
        },
        _ => return None,
    };
    if !matches!(descriptor(&expr.ty()).as_deref(), Ok("I" | "J" | "F" | "D")) {
        return None;
    }
    match value {
        Constant::Int(n) => Some(ConstantNumber::Integral(i64::from(n))),
        Constant::Long(n) => Some(ConstantNumber::Integral(n)),
        Constant::Float(f) => Some(ConstantNumber::Floating(f64::from(f))),
        Constant::Double(d) => Some(ConstantNumber::Floating(d)),
        _ => None,
    }
}

/// The value of a comparison (`==`, `!=`, `<`, ...) of two numeric constants, which kotlinc folds to a
/// `Boolean`. A `NaN` operand is unordered: every comparison of it is false, but `!=`.
// Kotlin: compiler/ir/ir.interpreter/src/org/jetbrains/kotlin/ir/interpreter/transformer/IrConstTransformer.kt:runConstOptimizations
// (derived from kotlinc 2.4.21 output: `Double.NaN == Double.NaN` is `iconst_0`, `1.5 < 2.0` is `iconst_1`).
/// The value of `x != null` or `x == null` on a local of a non-null primitive type (`x` smart cast from
/// `Int?` after `x!!`): the local holds a value, so the test is a constant (`true` for `!=`). Only a local
/// read is folded, as it has no side effect. Derived from kotlinc output (`if (n != null)` on a smart-cast
/// `Int?` local has no test).
fn primitive_null_test(expr: &Expr<'_>) -> Option<bool> {
    use kt_front::fir::EqualityOperator as Eq;
    let Expr::Equality {
        operator: operator @ (Eq::Equals | Eq::NotEquals),
        left,
        right,
        ..
    } = expr
    else {
        return None;
    };
    let operand = match (is_null_constant(left), is_null_constant(right)) {
        (false, true) => left,
        (true, false) => right,
        _ => return None,
    };
    let Expr::GetLocal { .. } = unwrap_smart_cast(operand) else {
        return None;
    };
    let primitive = matches!(
        descriptor(&operand.ty()).ok()?.as_str(),
        "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"
    ) && !matches!(operand.ty(), Type::Flexible(..));
    primitive.then_some(matches!(operator, Eq::NotEquals))
}

fn constant_comparison(expr: &Expr<'_>, facades: &Module<'_>) -> Option<bool> {
    use kt_front::fir::{ComparisonOperator as Cmp, EqualityOperator as Eq};
    use std::cmp::Ordering;
    let (left, right) = match expr {
        Expr::Equality {
            operator: Eq::Equals | Eq::NotEquals,
            left,
            right,
            ..
        }
        | Expr::Comparison { left, right, .. } => (left, right),
        _ => return None,
    };
    let ordering = match (
        constant_number(left, facades)?,
        constant_number(right, facades)?,
    ) {
        (ConstantNumber::Integral(a), ConstantNumber::Integral(b)) => Some(a.cmp(&b)),
        (ConstantNumber::Floating(a), ConstantNumber::Floating(b)) => a.partial_cmp(&b),
        (ConstantNumber::Integral(a), ConstantNumber::Floating(b)) => (a as f64).partial_cmp(&b),
        (ConstantNumber::Floating(a), ConstantNumber::Integral(b)) => a.partial_cmp(&(b as f64)),
    };
    Some(match expr {
        Expr::Equality {
            operator: Eq::Equals,
            ..
        } => ordering == Some(Ordering::Equal),
        Expr::Equality { .. } => ordering != Some(Ordering::Equal),
        Expr::Comparison { operator, .. } => match operator {
            Cmp::Less => ordering == Some(Ordering::Less),
            Cmp::Greater => ordering == Some(Ordering::Greater),
            Cmp::LessOrEqual => matches!(ordering, Some(Ordering::Less | Ordering::Equal)),
            Cmp::GreaterOrEqual => matches!(ordering, Some(Ordering::Greater | Ordering::Equal)),
        },
        _ => return None,
    })
}

fn compare_kind(left: &str, right: &str) -> Option<&'static str> {
    match (left, right) {
        ("C", "C") => Some("I"),
        _ => promoted_kind(left, right),
    }
}

fn long_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::LADD,
        "minus" => op::LSUB,
        "times" => op::LMUL,
        "div" => op::LDIV,
        "rem" => op::LREM,
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
        "shl" => op::LSHL,
        "shr" => op::LSHR,
        "ushr" => op::LUSHR,
        "and" => op::LAND,
        "or" => op::LOR,
        "xor" => op::LXOR,
        _ => return None,
    })
}

/// A `Long` operator on primitive longs: the right side is a `Long`, or an `Int` that is widened.
fn long_operation<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    opcode: i32,
) -> Result<String, String> {
    let [Argument::Value(argument)] = args else {
        return Err("a Long operator takes one argument".to_owned());
    };
    // A platform `Long!` receiver is read with `longValue`, with no check (kotlinc: `invokestatic; longValue`).
    let pushed = expression(code, facades, receiver)?;
    if unbox_platform_operand(code, pushed, receiver, "J", false)? != "J" {
        return Err("a Long operator over a boxed Long is not lowered yet".to_owned());
    }
    // A shift distance stays an `int`.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/BinaryOp.kt:toCallable
    let shift = matches!(opcode, op::LSHL | op::LSHR | op::LUSHR);
    // An integer literal argument of `Long.plus`, `minus`, `times`, `div` and `rem` is an `Int` (the
    // overload `plus(Int)`), pushed as an int and widened: `iconst_5; i2l; ladd`, `bipush 6; i2l`, `ldc 40000;
    // i2l`. Only 0 and 1 are long constants (`lconst_0`, `lconst_1`). `and`, `or` and `xor` take a `Long`, so
    // their literal is a long constant (`ldc2_w 3l`). Derived from kotlinc output (probes grid15r44a1c: `x + 2`,
    // `x - -2`, `x * 100000`, `x / 2`, `x % 2`; literals 0, 1, -1, 5, 6, 127, 128, 40000; no upstream rule read).
    // A shift distance literal stays an `int` (below).
    let widened_int = matches!(opcode, op::LADD | op::LSUB | op::LMUL | op::LDIV | op::LREM);
    if !shift
        && let Expr::Const {
            value: kt_front::fir::Constant::Int(number),
            ..
        } = argument
    {
        if widened_int && !matches!(number, 0 | 1) {
            constant(code, &kt_front::fir::Constant::Int(*number))?;
            code.op(op::I2L);
        } else {
            constant(code, &kt_front::fir::Constant::Long(i64::from(*number)))?;
        }
        code.op(opcode);
        return Ok("J".to_owned());
    }
    match expression(code, facades, argument)?.as_str() {
        "J" => {}
        "I" if shift => {}
        "I" => code.op(op::I2L),
        _ => {
            return Err(
                "a Long operator with a argument of another type is not lowered yet".to_owned(),
            );
        }
    }
    code.op(opcode);
    Ok("J".to_owned())
}

/// `array.get(i)` / `array.set(i, v)` on a JVM array: the array, the index (and the value), then the
/// typed `xaload` / `xastore`. `None` when the receiver is not an array, or when the element is a
/// type parameter (its erased load would need a cast, not lowered yet).
fn array_access<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    name: &str,
    args: &[Argument<'a>],
) -> Result<Option<String>, String> {
    let Type::Class {
        id,
        args: type_args,
        ..
    } = receiver.ty()
    else {
        return Ok(None);
    };
    let primitive = matches!(
        id.internal_name().as_str(),
        "kotlin/ByteArray"
            | "kotlin/ShortArray"
            | "kotlin/IntArray"
            | "kotlin/LongArray"
            | "kotlin/FloatArray"
            | "kotlin/DoubleArray"
            | "kotlin/CharArray"
            | "kotlin/BooleanArray"
    );
    if !primitive && id.internal_name() != "kotlin/Array" {
        return Ok(None);
    }
    let Ok(array) = descriptor(&receiver.ty()) else {
        return Ok(None);
    };
    let Some(element) = array.strip_prefix('[').map(str::to_owned) else {
        return Ok(None);
    };
    if !primitive
        && type_args
            .iter()
            .any(|argument| !matches!(argument, TypeArg::Type(_, Type::Class { .. })))
    {
        return Ok(None);
    }
    let (load, store) = match element.as_str() {
        "B" | "Z" => (op::BALOAD, op::BASTORE),
        "S" => (op::SALOAD, op::SASTORE),
        "C" => (op::CALOAD, op::CASTORE),
        "I" => (op::IALOAD, op::IASTORE),
        "J" => (op::LALOAD, op::LASTORE),
        "F" => (op::FALOAD, op::FASTORE),
        "D" => (op::DALOAD, op::DASTORE),
        _ => (op::AALOAD, op::AASTORE),
    };
    match (name, args) {
        ("get", [Argument::Value(index)]) => {
            if expression(code, facades, receiver)? != array {
                return Err(
                    "an array read on a value of another type is not lowered yet".to_owned(),
                );
            }
            let pushed = expression(code, facades, index)?;
            if unbox_platform_operand(code, pushed, index, "I", true)? != "I" {
                return Err("an array index of another type is not lowered yet".to_owned());
            }
            code.op(load);
            // An element of a wrapper type read as its primitive (`Array<Int>`'s `a[i]` is an `Integer`) is
            // unboxed with the wrapper's accessor, with no cast: the `aaload` already has that type (derived
            // from kotlinc output, `arrayOf(1, 2)[1]` is `aaload; Integer.intValue`).
            if !primitive
                && let Some(TypeArg::Type(_, wanted_type)) = type_args.first()
                && let Ok(wanted) = descriptor(wanted_type)
                && matches!(
                    wanted.as_str(),
                    "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"
                )
                && element == crate::lambda::boxed(&wanted)
            {
                let (wrapper, method) = match wanted.as_str() {
                    "I" => ("java/lang/Integer", "intValue"),
                    "J" => ("java/lang/Long", "longValue"),
                    "D" => ("java/lang/Double", "doubleValue"),
                    "F" => ("java/lang/Float", "floatValue"),
                    "Z" => ("java/lang/Boolean", "booleanValue"),
                    "C" => ("java/lang/Character", "charValue"),
                    "B" => ("java/lang/Byte", "byteValue"),
                    _ => ("java/lang/Short", "shortValue"),
                };
                code.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    wrapper.to_owned(),
                    method.to_owned(),
                    format!("(){wanted}"),
                    false,
                ));
                return Ok(Some(wanted));
            }
            Ok(Some(element))
        }
        ("set", [Argument::Value(index), Argument::Value(value)]) => {
            if expression(code, facades, receiver)? != array {
                return Err(
                    "an array write on a value of another type is not lowered yet".to_owned(),
                );
            }
            let pushed = expression(code, facades, index)?;
            if unbox_platform_operand(code, pushed, index, "I", true)? != "I" {
                return Err("an array index of another type is not lowered yet".to_owned());
            }
            let pushed = expression(code, facades, value)?;
            if primitive && pushed != element {
                return Err("an array element of another type is not lowered yet".to_owned());
            }
            // A primitive value stored in a reference element is boxed (`Integer.valueOf` for `Array<Int>`).
            if !primitive && !is_reference(&pushed) && pushed != "V" {
                crate::lambda::box_value(code, &pushed);
            }
            code.op(store);
            Ok(Some("V".to_owned()))
        }
        _ => Ok(None),
    }
}

fn int_operator(name: &str) -> Option<i32> {
    Some(match name {
        "plus" => op::IADD,
        "minus" => op::ISUB,
        "times" => op::IMUL,
        "div" => op::IDIV,
        "rem" => op::IREM,
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
        "shl" => op::ISHL,
        "shr" => op::ISHR,
        "ushr" => op::IUSHR,
        "and" => op::IAND,
        "or" => op::IOR,
        "xor" => op::IXOR,
        _ => return None,
    })
}

/// An operand whose expansion resets kotlinc's last line: a `Char.code` read (`@InlineOnly`) or an
/// inline call.
fn expands_inline(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if function.flags.inline)
        || matches!(expr, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), dispatch, extension, .. }
            if symbol.name == "code" && [dispatch, extension].into_iter().flatten().any(|receiver|
                // `'a'.code` is a constant that kotlinc folds, so it does not expand (derived from kotlinc output, probe mix2 `c5`).
                !matches!(&**receiver, Expr::Const { .. })
                    && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char")))
}

// The operator's line is written again after an operand that expanded inline, as kotlinc's
// `markLineNumber` does once the expansion reset its last line (derived from kotlinc output:
// `c.code - d.code` has `line 1: 0, 1: 1, 1: 2`: the `1` after the left `c.code`, the `2` after the
// right `d.code`). Only an inline operand arms it: after a plain call the reset is spent (`aliasvis15m`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumber
fn int_operation<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    opcode: i32,
    line: u32,
) -> Result<String, String> {
    let [Argument::Value(argument)] = args else {
        return Err("an Int operator takes one argument".to_owned());
    };
    let mut left = expression(code, facades, receiver)?;
    // An `Int` read from an erased generic (`it.second` of a `Pair<String, Int>`) is unboxed before the
    // operator: through `Number` from an `Object`, as kotlinc has it (derived from kotlinc output,
    // `pairsafe15s1k`: `getSecond; checkcast Number; intValue; iconst_1; iadd`).
    if left != "I" && descriptor(&receiver.ty()).is_ok_and(|d| d == "I") {
        left = if left == OBJECT_DESCRIPTOR {
            crate::lambda::unbox_result(code, "I")?
        } else if left == crate::lambda::boxed("I") {
            unbox_wrapper(code, "I")
        } else {
            left
        };
    }
    if left != "I" {
        return Err("an Int operator over other types is not lowered yet".to_owned());
    }
    if line != 0 && expands_inline(receiver) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    code.operands.push("I".to_owned());
    let right = expression(code, facades, argument);
    code.operands.pop();
    let mut right = right?;
    // A platform `Int!` call as the right operand (`a() + a()`) is checked under the call's text, then read
    // with `Number.intValue`, as kotlinc has it (derived from kotlinc output, row 15r35aq7:
    // `dup; ldc "a(...)"; checkNotNullExpressionValue; checkcast Number; intValue; iadd`).
    if right == crate::lambda::boxed("I")
        && let Expr::Call { function, .. } = argument
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(format!(
            "{}(...)",
            function.name
        ))));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        right = crate::lambda::unbox_result(code, "I")?;
    }
    if right != "I" {
        return Err(
            "an Int operator over other types is not lowered yet (row 15r35aq7)".to_owned(),
        );
    }
    if line != 0 && expands_inline(argument) {
        let mapped = code.map_line(line);
        code.line_mark(mapped);
    }
    code.op(opcode);
    Ok("I".to_owned())
}

/// `enumValueOf<T>(name)`: `Enum.valueOf` of the class of `T`. In a method, the class is kotlinc's
/// `reifiedOperationMarker` (operation 5) and a `null` that the inlined call replaces with the class.
fn enum_value_of<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
    ty: &Type,
) -> Result<String, String> {
    let ([argument], [Argument::Value(name)]) = (type_args, args) else {
        return Err("enumValueOf takes one type argument and a name".to_owned());
    };
    let class = match argument {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone()),
        other => Some(other.clone()),
    };
    if let Some(class) = &class {
        // A known enum class is read with its own `valueOf`, as kotlinc does for a reified `T` too.
        let owner = class_constant_name(&descriptor(class)?);
        expression(code, facades, name)?;
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            "valueOf".to_owned(),
            format!("(Ljava/lang/String;)L{owner};"),
            false,
        ));
        return if matches!(ty, Type::Param { .. }) {
            descriptor(class)
        } else {
            descriptor(ty)
        };
    }
    if class.is_none() {
        // A local name is copied to a temporary first, as kotlinc's inlined call stores its arguments.
        let copied = if let Expr::GetLocal { .. } = name {
            expression(code, facades, name)?;
            let slot = code.temporary("Ljava/lang/String;");
            code.store("Ljava/lang/String;", slot);
            Some(slot)
        } else {
            None
        };
        // The marker is named after the type parameter (`E` for `enumValueOf<E>`), as kotlinc writes it
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
        // (the marker's string names the parameter; fixture `reifiedname15r35aq`).
        let marker_name = match argument {
            Type::Param { id, .. } => code
                .type_names
                .iter()
                .find(|(param, _)| param == id)
                .map(|(_, name)| name.clone()),
            _ => None,
        };
        code.push_int(5);
        code.reified_marker = true;
        code.reified_enum = true;
        code.insn(Insn::Ldc(Constant::String(
            marker_name.unwrap_or_else(|| "T".to_owned()),
        )));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "reifiedOperationMarker".to_owned(),
            "(ILjava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ACONST_NULL);
        match copied {
            Some(slot) => code.load("Ljava/lang/String;", slot),
            None => {
                expression(code, facades, name)?;
            }
        }
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "java/lang/Enum".to_owned(),
        "valueOf".to_owned(),
        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;".to_owned(),
        false,
    ));
    Ok(if matches!(ty, Type::Param { .. }) {
        "Ljava/lang/Enum;".to_owned()
    } else {
        descriptor(ty)?
    })
}

/// `enumValues<T>()`: the `values()` of the enum class of `T`. In a method, the class is kotlinc's
/// `reifiedOperationMarker` (operation 5) and an empty `Enum[]` that the inlined call replaces.
fn enum_values<'a>(
    code: &mut Code<'a>,
    type_args: &[Type],
    args: &[Argument<'a>],
) -> Result<String, String> {
    let ([argument], []) = (type_args, args) else {
        return Err("enumValues takes one type argument and no value".to_owned());
    };
    let class = match argument {
        Type::Param { id, .. } => code
            .reified
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, argument)| argument.clone()),
        other => Some(other.clone()),
    };
    // A type argument that is itself a type parameter of the function being compiled (a copy made in
    // another reified inline function, `Header.enum<T>()`) stays reified, under its own name.
    // A type parameter that is not bound here is named by the marker's own parameter (`E` for
    // `enumValues<E>()`), as kotlinc writes it. Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
    // (fixture `reifiedname15r35aq2`).
    let (class, marker_name) = match class {
        Some(Type::Param { id, .. }) => (
            None,
            code.type_names
                .iter()
                .find(|(param, _)| *param == id)
                .map(|(_, name)| name.clone()),
        ),
        Some(other) => (Some(other), None),
        None => (
            None,
            match argument {
                Type::Param { id, .. } => code
                    .type_names
                    .iter()
                    .find(|(param, _)| param == id)
                    .map(|(_, name)| name.clone()),
                _ => None,
            },
        ),
    };
    match class {
        Some(class) => {
            let name = class_constant_name(&descriptor(&class)?);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                name.clone(),
                "values".to_owned(),
                format!("()[L{name};"),
                false,
            ));
            Ok(format!("[L{name};"))
        }
        None => {
            code.push_int(5);
            code.reified_marker = true;
            code.reified_enum = true;
            code.insn(Insn::Ldc(Constant::String(
                marker_name.unwrap_or_else(|| "T".to_owned()),
            )));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "reifiedOperationMarker".to_owned(),
                "(ILjava/lang/String;)V".to_owned(),
                false,
            ));
            code.push_int(0);
            code.insn(Insn::Type(op::ANEWARRAY, "java/lang/Enum".to_owned()));
            Ok("[Ljava/lang/Enum;".to_owned())
        }
    }
}

/// `T::class.java`: the class constant of the class, the wrapper for a primitive. A reified `T` takes
/// the class of the call's type argument, and outside an expansion it is kotlinc's
/// `reifiedOperationMarker` (operation 4, the class of `T`) followed by an `Object` constant cast to
/// `Class`.
fn class_java<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
) -> Result<String, String> {
    class_literal(code, class, reified, true)?;
    Ok("Ljava/lang/Class;".to_owned())
}

/// `T::class` as a `KClass`: the `Class` of the type, through `Reflection.getOrCreateKotlinClass`.
fn kclass_value<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
) -> Result<String, String> {
    class_literal(code, class, reified, false)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Reflection".to_owned(),
        "getOrCreateKotlinClass".to_owned(),
        "(Ljava/lang/Class;)Lkotlin/reflect/KClass;".to_owned(),
        false,
    ));
    Ok("Lkotlin/reflect/KClass;".to_owned())
}

/// The `Class` of a class literal. A reified `T` is the class of its call's type argument when the
/// function is inlined, else kotlinc's `reifiedOperationMarker` (operation 4) and an `Object` constant,
/// which `cast` casts to `Class` for `.java`.
fn class_literal<'a>(
    code: &mut Code<'a>,
    class: &Type,
    reified: Option<&str>,
    cast: bool,
) -> Result<(), String> {
    if let Type::Param { id, .. } = class {
        let found = code.reified.iter().find(|(param, _)| param == id).cloned();
        // The argument is a reified type parameter of the function being compiled (`enum<T>()` calls
        // `BiDiMapping<String, T>(..)`): the class stays its marker, named after that parameter.
        let forwarded = match &found {
            Some((_, Type::Param { id: outer, .. })) => code
                .type_names
                .iter()
                .find(|(param, _)| param == outer)
                .map(|(_, name)| name.clone()),
            _ => None,
        };
        if let Some(argument) = found
            .map(|(_, argument)| argument)
            .filter(|_| forwarded.is_none())
        {
            // A value class is its own class, not its underlying value's (`kotlin/time/Duration`).
            let name = match &argument {
                Type::Class { id, .. } if value_class_underlying(id).is_some() => {
                    id.internal_name()
                }
                _ => class_constant_name(&descriptor(&argument)?),
            };
            code.insn(Insn::Ldc(Constant::Class(name)));
            return Ok(());
        }
        let name = forwarded.as_deref().or(reified).unwrap_or("T");
        code.push_int(4);
        code.reified_marker = true;
        code.insn(Insn::Ldc(Constant::String(name.to_owned())));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "reifiedOperationMarker".to_owned(),
            "(ILjava/lang/String;)V".to_owned(),
            false,
        ));
        // A `KClass` (`T::class`) is the class of `T`'s erasure (`Enum` for `T : Enum<T>`), a `Class`
        // (`T::class.java`) is `Object` cast to `Class` (derived from kotlinc output).
        let placeholder = if cast {
            "java/lang/Object".to_owned()
        } else {
            descriptor(class)
                .ok()
                .filter(|d| d.starts_with('L'))
                .map_or_else(
                    || "java/lang/Object".to_owned(),
                    |d| class_constant_name(&d),
                )
        };
        code.insn(Insn::Ldc(Constant::Class(placeholder)));
        if cast {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Class".to_owned()));
        }
        return Ok(());
    }
    let descriptor = descriptor(class)?;
    if descriptor.len() == 1 && descriptor != "V" {
        // A primitive class literal is the primitive's `TYPE` field, as kotlinc reads it.
        code.insn(Insn::Field(
            op::GETSTATIC,
            class_constant_name(&descriptor),
            "TYPE".to_owned(),
            "Ljava/lang/Class;".to_owned(),
        ));
        return Ok(());
    }
    code.insn(Insn::Ldc(Constant::Class(class_constant_name(&descriptor))));
    Ok(())
}

/// The name of a class constant for a type's descriptor: the internal name of a class, the
/// descriptor of an array, and the wrapper of a primitive (`Int` is `java/lang/Integer`).
fn class_constant_name(descriptor: &str) -> String {
    match descriptor {
        "I" => "java/lang/Integer",
        "Z" => "java/lang/Boolean",
        "C" => "java/lang/Character",
        "J" => "java/lang/Long",
        "B" => "java/lang/Byte",
        "S" => "java/lang/Short",
        "F" => "java/lang/Float",
        "D" => "java/lang/Double",
        other if other.starts_with('[') => return other.to_owned(),
        other => {
            return other
                .trim_start_matches('L')
                .trim_end_matches(';')
                .to_owned();
        }
    }
    .to_owned()
}

/// The `lateinit` check of a value on the stack: `Intrinsics.throwUninitializedPropertyAccessException(name)`
/// with `aconst_null` in its place, after the value is popped (derived from kotlinc output, fixture
/// `lateinit15r19m`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
fn lateinit_throw<'a>(code: &mut Code<'a>, name: &str) {
    code.op(op::POP);
    code.insn(Insn::Ldc(Constant::String(name.to_owned())));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "throwUninitializedPropertyAccessException".to_owned(),
        "(Ljava/lang/String;)V".to_owned(),
        false,
    ));
    code.op(op::ACONST_NULL);
}

/// A read of a `lateinit` property's field outside its getter (a private top-level property, fixture
/// `lateinit15r19m`): `dup; ifnonnull end; pop; ldc name; throw...; aconst_null; end:`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub fn lateinit_read_check<'a>(code: &mut Code<'a>, name: &str) {
    let end = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNONNULL, end));
    lateinit_throw(code, name);
    code.mark(end);
}

/// The getter of a `lateinit` property with its field on the stack: the value is returned when it is
/// not null, else the `lateinit` exception is thrown (`dup; ifnull L; areturn; L: pop; ldc; throw;
/// aconst_null; areturn`, fixture `lateinit15r19m`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
pub fn lateinit_getter_return<'a>(code: &mut Code<'a>, name: &str, descriptor: &str) {
    let null = code.new_label();
    code.op(op::DUP);
    code.insn(Insn::Jump(op::IFNULL, null));
    code.return_value(descriptor);
    code.mark(null);
    lateinit_throw(code, name);
    code.return_value(descriptor);
}

/// `::name.isInitialized` of a `lateinit` property (row 15r19p): the backing field is read, not the
/// getter, and tested with `ifnull`; the value is `Boolean` (`iconst_1` or `iconst_0`, the branches
/// meet with an `int` on the stack). Only the field of the class being written (`this`) and of the
/// file's facade are read; other shapes are refused (row 15r19p).
/// Derived from kotlinc output (fixtures `lateinit15r19p`, `lateinit15r19p_this`, `lateinit15r19p_top`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
fn is_initialized<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
) -> Result<String, String> {
    let descriptor = descriptor(&symbol.ty)?;
    match &symbol.owner {
        Owner::Class(class) => {
            let owner = class.internal_name();
            let Some(
                receiver @ Expr::This {
                    target: kt_front::fir::ThisTarget::Class(_),
                    ..
                },
            ) = dispatch
            else {
                return Err(format!(
                    "isInitialized of {} needs `this` (row 15r19p)",
                    symbol.name
                ));
            };
            if code.this_class.as_deref() != Some(owner.as_str()) || code.foreign_this {
                return Err(format!(
                    "isInitialized of {} outside its class is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            }
            expression(code, facades, receiver)?;
            code.insn(Insn::Field(
                op::GETFIELD,
                owner,
                symbol.name.clone(),
                descriptor,
            ));
        }
        Owner::Package { .. } => {
            let Origin::Source { file } = symbol.origin else {
                return Err(format!(
                    "isInitialized of {} of a library is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            };
            let facade = facades
                .get(file)
                .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
                .clone();
            if dispatch.is_some()
                || file != code.file
                || (symbol.visibility == kt_front::symbols::Visibility::Private
                    && code.owner != facade)
            {
                return Err(format!(
                    "isInitialized of {} from another file or class is not lowered yet (row 15r19p)",
                    symbol.name
                ));
            }
            code.insn(Insn::Field(
                op::GETSTATIC,
                facade,
                symbol.name.clone(),
                descriptor,
            ));
        }
        Owner::Local(_) => {
            return Err(format!(
                "isInitialized of local {} is not lowered yet (row 15r19p)",
                symbol.name
            ));
        }
    }
    let null = code.new_label();
    let end = code.new_label();
    code.insn(Insn::Jump(op::IFNULL, null));
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(null);
    code.push_int(0);
    code.mark(end);
    Ok("Z".to_owned())
}

/// A read of a `val` of a source class. Inside the class it is the field (`getfield`); elsewhere the
/// getter (`invokevirtual`).
/// A top-level property: read from its field in the file that declares it, and through its getter
/// from any other file.
fn package_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
) -> Result<String, String> {
    if dispatch.is_some() {
        return Err(format!(
            "property {} with a receiver is not lowered yet",
            symbol.name
        ));
    }
    let Origin::Source { file } = symbol.origin else {
        return Err(format!(
            "property {} of a library is not lowered yet",
            symbol.name
        ));
    };
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    let descriptor = descriptor(&symbol.ty)?;
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    // A property written with `get() = expr` and no initializer has no field: it is read through its getter.
    // A getter written with a body is called too, with or without an initializer (kotlinc, fixture `topget15r19k`).
    let computed = symbol.declaration.is_some_and(|declaration| {
        has_custom_getter(symbol)
            || (declaration.getter.is_some() && declaration.initializer.is_none())
    });
    // A public `lateinit` property is read through its getter, which checks it (fixture `lateinit15r19m`).
    let lateinit_getter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    let computed = computed || lateinit_getter;
    if delegated && symbol.visibility == kt_front::symbols::Visibility::Private {
        // A private delegated property has no getter: its `Lazy` field is read, and its value unwrapped.
        code.insn(Insn::Field(
            op::GETSTATIC,
            facade,
            format!("{}$delegate", symbol.name),
            "Lkotlin/Lazy;".to_owned(),
        ));
        let line = symbol.declaration.map_or(0, |declaration| declaration.line);
        crate::class::delegate_value(code, line, &descriptor, None);
    } else if file == code.file
        && !delegated
        && !computed
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && code.owner != facade
    {
        // A private top-level property read from another class of its file goes through the
        // facade's static accessor (`CookieKt.access$getRFC822$p()`).
        facades.request_member_at(
            &facade,
            crate::access::Synthetic::StaticField {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            crate::access::field_accessor(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
        // The accessor returns the field unchecked: the `lateinit` check is at the read (fixture `lateinit15r19q_d`).
        if symbol.is_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if file == code.file && !delegated && !computed {
        code.insn(Insn::Field(
            op::GETSTATIC,
            facade,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        // A private `lateinit` field is checked where it is read (fixture `lateinit15r19m`).
        if symbol.is_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            getter_name(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
    }
    Ok(descriptor)
}

/// An assignment to a Java property: the receiver, then the value, and the setter is called. A
/// Kotlin property is not assigned yet.
fn set_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
) -> Result<(), String> {
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.origin != Origin::Java
        && let Owner::Class(owner) = &symbol.owner
    {
        return set_source_property(code, facades, symbol, owner, dispatch, value);
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && matches!(symbol.origin, Origin::Source { .. })
        && let Owner::Package { .. } = &symbol.owner
    {
        return set_package_property(code, facades, symbol, dispatch, value);
    }
    let kt_front::fir::PropertyTarget::JavaAccessor {
        setter: Some(setter),
        ..
    } = property
    else {
        return set_java_property(code, facades, property, dispatch, value);
    };
    let Owner::Class(class) = &setter.owner else {
        return Err(format!(
            "the setter {} of a package is not lowered yet",
            setter.name
        ));
    };
    let receiver =
        dispatch.ok_or_else(|| format!("the setter {} needs a receiver", setter.name))?;
    expression(code, facades, receiver)?;
    let parameter = setter
        .params
        .first()
        .ok_or_else(|| format!("the setter {} has no parameter", setter.name))?;
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &parameter.ty)?;
    let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
    let interface = owner_is_interface(facades, &owner);
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        jvm_name(&owner.internal_name()),
        setter.name.clone(),
        function_descriptor(setter)?,
        interface,
    ));
    Ok(())
}

/// The receiver of an access to an object's static backing field, from the object's own code. The
/// default accessor of a property is replaced by the field with the receiver coerced to `Unit`
/// (`patchReceiver`): a method's own `this` is discarded with no code, and any other receiver (the
/// object named as `S.a`, or `this` in a lambda, the singleton) is computed and popped
/// (`getstatic INSTANCE; pop`). A private property is a field access from the start, whose receiver
/// is dropped (`RemapObjectFieldAccesses`), so it has no code (derived from kotlinc output, measured
/// on `objprop15r35d`: `S.b` and `b` in a lambda are a bare `getstatic`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:patchReceiver
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/MoveCompanionObjectFieldsLowering.kt:RemapObjectFieldAccesses
fn object_field_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
) -> Result<(), String> {
    if symbol.visibility == kt_front::symbols::Visibility::Private {
        return Ok(());
    }
    let own_this = match receiver {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        }
        | Expr::Object {
            class,
            implicit: true,
            companion_of: None,
            ..
        } => code.this_class.as_deref() == Some(class.internal_name().as_str()),
        _ => false,
    };
    if own_this && code.this_slot.is_some() && !code.foreign_this {
        return Ok(());
    }
    let pushed = expression(code, facades, receiver)?;
    discard(code, &pushed);
    Ok(())
}

/// An assignment to a `var` of a source class: inside the class (on its `this`) the field is stored
/// directly; any other value of the class goes through its setter, as kotlinc does.
/// The receiver of an assignment to a member of its own class: an implicit `this` inside a lambda
/// with a receiver (`apply { f = 2 }`) is the lambda's receiver, which is loaded from its own slot;
/// any other `this` is the method's (derived from kotlinc output: `aload_2; iconst_2; putfield`).
fn load_setter_receiver<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    owner: &ClassId,
) -> Result<(), String> {
    if let Expr::This {
        target: kt_front::fir::ThisTarget::Receiver(_),
        ..
    } = receiver
    {
        expression(code, facades, receiver)?;
        return Ok(());
    }
    load_this(code, owner)?;
    Ok(())
}

fn set_source_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    owner: &ClassId,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
) -> Result<(), String> {
    let receiver =
        dispatch.ok_or_else(|| format!("the property {} needs a receiver", symbol.name))?;
    let descriptor = descriptor(&symbol.ty)?;
    let owner_name = owner.internal_name();
    let inside = matches!(receiver, Expr::This { .. })
        && code.this_class.as_deref() == Some(owner_name.as_str());
    // An object's own code with no receiver written (`n = 3`) is inside it too (fixture `objset15r19k`).
    let in_object =
        is_object_class(&owner_name) && code.this_class.as_deref() == Some(owner_name.as_str());
    // A property with a custom setter is assigned through the setter, from inside its class too; a
    // private one is called without virtual dispatch (`invokespecial`, fixture `setbody15r19j`).
    // A `lateinit` property is assigned through its setter from inside its class too (fixture `lateinit15r19m`).
    // A private `lateinit` property has no setter: its field is assigned directly (fixture `lateinit15r19q_a`).
    let lateinit_setter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    if (has_custom_setter(symbol) || lateinit_setter) && (inside || in_object) {
        load_setter_receiver(code, facades, receiver, owner)?;
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        let private =
            symbol.visibility == kt_front::symbols::Visibility::Private || private_setter(symbol);
        code.insn(Insn::Method(
            if private {
                op::INVOKESPECIAL
            } else {
                op::INVOKEVIRTUAL
            },
            owner_name,
            setter_name(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
        return Ok(());
    }
    // The backing field of an object's property is static: code of the object (its methods and the
    // lambdas they hold) stores it with `putstatic`, after the receiver's discarded value. An inline
    // function keeps the setter.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:isDefaultAccessorForCompanionPropertyBackingFieldOnCurrentClass, substituteSetter
    if is_object_class(&owner_name)
        && !code.public_inline
        && !code.foreign_this
        && (inside
            || code.this_class.as_deref() == Some(owner_name.as_str())
            || code.this_class.is_none() && code.owner == owner_name)
    {
        object_field_receiver(code, facades, symbol, receiver)?;
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner_name,
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    if inside {
        load_setter_receiver(code, facades, receiver, owner)?;
        let pushed = expression(code, facades, value)?;
        checkcast_parameter(code, value, &pushed, &symbol.ty)?;
        code.insn(Insn::Field(
            op::PUTFIELD,
            owner_name,
            symbol.name.clone(),
            descriptor,
        ));
        return Ok(());
    }
    if symbol.visibility == kt_front::symbols::Visibility::Private {
        return Err(format!(
            "assigning the private property {} of another class is not lowered yet",
            symbol.name
        ));
    }
    expression(code, facades, receiver)?;
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &symbol.ty)?;
    // The setter of an interface's `var` is called through the interface.
    let interface = owner_is_interface(facades, owner);
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        owner_name,
        setter_name(&symbol.name),
        format!("({descriptor})V"),
        interface,
    ));
    Ok(())
}

/// An assignment to a `var` of a source file: the field is stored in the file that declares it, and
/// the setter is called from any other file.
fn set_package_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
) -> Result<(), String> {
    if dispatch.is_some() {
        return Err(format!(
            "property {} with a receiver is not lowered yet",
            symbol.name
        ));
    }
    let Origin::Source { file } = symbol.origin else {
        return Err(format!(
            "assigning property {} of a library is not lowered yet",
            symbol.name
        ));
    };
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    let descriptor = descriptor(&symbol.ty)?;
    // A private top-level property assigned from another class of its file goes through the facade's
    // static setter (`access$setHidden$p`, fixture `lateinit15r19q_d`). kotlinc requests that setter
    // before the accessors of the assigned value: it visits the assignment before its children, so
    // `count = count + 5` asks for `access$setCount$p` before `access$getCount$p` (fixture `accorder15r19q2`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
    let through_setter = file == code.file
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && code.owner != facade;
    if through_setter {
        facades.request_member_at(
            &facade,
            crate::access::Synthetic::StaticFieldSet {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
    }
    let pushed = expression(code, facades, value)?;
    checkcast_parameter(code, value, &pushed, &symbol.ty)?;
    // A private `lateinit` property is assigned in its own class only (fixture `lateinit15r19m`).
    // A top-level property with a custom setter is assigned through the setter, in its file too. A public
    // `lateinit` property is assigned through its setter, which kotlinc calls (fixture `lateinit15r19m`).
    let lateinit_setter =
        symbol.is_lateinit && symbol.visibility != kt_front::symbols::Visibility::Private;
    if through_setter {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            crate::access::field_setter_accessor(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
    } else if file == code.file && !has_custom_setter(symbol) && !lateinit_setter {
        code.insn(Insn::Field(
            op::PUTSTATIC,
            facade,
            symbol.name.clone(),
            descriptor,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade,
            setter_name(&symbol.name),
            format!("({descriptor})V"),
            false,
        ));
    }
    Ok(())
}

/// `x++`, `++x`, `x--`, `--x` on a property (rows 15r19q3, 15r44a). Derived from kotlinc output (fixtures
/// `accorder15r19q3`, `propinc15r44a`; scratch probes `mem`, `inst`, `objc`, `pubtop`, `cself`, `open`).
/// A member is read and written through its field inside its own class (`getfield`, `putfield`) and
/// through its accessors elsewhere (`invokevirtual getN`, `setN`); a top-level `var` is a static field in
/// its own facade and goes through the facade's accessors from another class of its file.
fn increment_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    target: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
    line: u32,
) -> Result<String, String> {
    let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch,
        extension: None,
        safe: false,
        ..
    } = target
    else {
        return Err(format!(
            "line {line}: increment of a Java or library property is not lowered yet (row 15r44a1b)"
        ));
    };
    match dispatch {
        Some(receiver) => {
            increment_member(code, facades, symbol, receiver, function, prefix, discarded)
        }
        None => increment_package(code, facades, symbol, function, prefix, discarded),
    }
}

/// Whether a descriptor is a primitive numeric type, which `inc` and `dec` change in place.
fn is_numeric_primitive(descriptor: &str) -> bool {
    matches!(descriptor, "I" | "J" | "S" | "B" | "C" | "D" | "F")
}

/// Adds the increment `delta` to the value on the stack, as kotlinc's `inc`/`dec` of the type: `Short`,
/// `Byte` and `Char` narrow the sum (`i2s`, `i2b`, `i2c`), `Long`, `Double` and `Float` add their own
/// constant (`lconst_1`, `dconst_1`, `fconst_1`, or `ldc2_w -1`, `ldc -1.0`).
fn add_increment<'a>(code: &mut Code<'a>, descriptor: &str, delta: i32) {
    match descriptor {
        "J" => {
            push_constant(code, &Constant::Long(i64::from(delta)), "J");
            code.op(op::LADD);
        }
        "D" => {
            push_constant(code, &Constant::Double(f64::from(delta)), "D");
            code.op(op::DADD);
        }
        "F" => {
            push_constant(code, &Constant::Float(delta as f32), "F");
            code.op(op::FADD);
        }
        _ => {
            code.push_int(delta);
            code.op(op::IADD);
            match descriptor {
                "S" => code.op(op::I2S),
                "B" => code.op(op::I2B),
                "C" => code.op(op::I2C),
                _ => {}
            }
        }
    }
}

/// `o.n++`, `this.n++`, `n++` in a member of its class, on a property of a class (row 15r44a). Inside
/// the class, a final property with a default getter is read from its field, and one with a default
/// setter is written to it. Otherwise the getter and setter are called on the receiver (`invokevirtual`),
/// as kotlinc does from other classes and for an open property. The postfix form keeps the old value in a
/// temporary (`R; getfield; istore tmp; R; iload tmp; +d; putfield`); the prefix form writes first and
/// reads again (`R; R; getfield; +d; putfield; R; getfield`), a statement pops that final read. Derived from
/// kotlinc output (probes `mem`, `inst`, `objc`, `cself`, `open`, `longp`, `setter`).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
fn increment_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Owner::Class(owner) = &symbol.owner else {
        return Err(refused("15r44a1b"));
    };
    let Origin::Source { .. } = symbol.origin else {
        return Err(refused("15r44a1b"));
    };
    let owner_name = owner.internal_name();
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(refused("15r44e"));
    }
    if facades.companion_of(&owner_name).is_some() {
        return Err(refused("15r44a5"));
    }
    // The own code of an object reads and writes its static field (`increment_object`).
    if is_object_class(&owner_name)
        && code.this_class.as_deref() == Some(owner_name.as_str())
        && !code.public_inline
        && !code.foreign_this
    {
        return increment_object(
            code,
            symbol,
            receiver,
            &owner_name,
            &descriptor,
            function,
            prefix,
            discarded,
        );
    }
    // A delegated property has no field: its getter and setter (the delegate calls) are called.
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    let has_field = !owner_is_interface(facades, owner)
        && !delegated
        && (symbol.constructor_parameter.is_some()
            || !symbol.declaration.is_some_and(|declaration| {
                declaration.getter.is_some() && declaration.initializer.is_none()
            }));
    if symbol.is_lateinit || (!has_field && !delegated) {
        return Err(refused("15r44a1"));
    }
    // The receiver is a `this` of the current class, a local, or an object; any other receiver needs a
    // temporary, as kotlinc makes one (row 15r44a2).
    let own_this = matches!(
        receiver,
        Expr::This { target: kt_front::fir::ThisTarget::Class(class), .. }
            if code.this_class.as_deref() == Some(class.internal_name().as_str())
    ) && !code.foreign_this;
    match receiver {
        Expr::This { .. } if !own_this => return Err(refused("15r44a2")),
        Expr::This { .. } | Expr::GetLocal { .. } => {}
        Expr::Object {
            companion_of: None, ..
        } => {}
        _ => return Err(refused("15r44a2")),
    }
    // Inside the class, only a final property is read and written through its field; a custom getter
    // is called (`getN`) and a custom setter is called (`setN`), as kotlinc does.
    let final_here = own_this
        && owner_name.as_str() == code.this_class.as_deref().unwrap_or_default()
        && symbol.modality == kt_front::symbols::Modality::Final;
    // A private property has no accessor to call from another value, so it is only reached in its class.
    // A private one with a custom getter is not lowered yet (row 15r44a1).
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    if private && (!final_here || has_custom_getter(symbol)) {
        return Err(refused("15r44a1"));
    }
    // A value of the class read through another variable of it is a field read too (not lowered yet).
    if let Expr::GetLocal { .. } = receiver
        && matches!(receiver.ty(), Type::Class { id, .. } if id.internal_name() == owner_name)
        && code.this_class.as_deref() == Some(owner_name.as_str())
    {
        return Err(refused("15r44a1"));
    }
    let read_field = final_here && has_field && !has_custom_getter(symbol);
    let write_field = final_here && has_field && !has_custom_setter(symbol);
    // A private setter is called without virtual dispatch (`invokespecial`), as the assignment path does.
    let private_call = private || private_setter(symbol);
    // The accessors are called on the receiver's class, which may be a subclass of the declaring class.
    let accessor_owner =
        receiver_class(receiver).map_or_else(|| owner_name.clone(), |class| class.internal_name());
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let name = symbol.name.clone();
    let load_receiver = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        expression(code, facades, receiver)?;
        Ok(())
    };
    let read = |code: &mut Code<'a>, facades: &Module<'a>| -> Result<(), String> {
        load_receiver(code, facades)?;
        if read_field {
            code.insn(Insn::Field(
                op::GETFIELD,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                accessor_owner.clone(),
                getter_name(&name),
                format!("(){descriptor}"),
                false,
            ));
        }
        Ok(())
    };
    let write = |code: &mut Code<'a>| {
        if write_field {
            code.insn(Insn::Field(
                op::PUTFIELD,
                owner_name.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else if private_call {
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                owner_name.clone(),
                setter_name(&name),
                format!("({descriptor})V"),
                false,
            ));
        } else {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                accessor_owner.clone(),
                setter_name(&name),
                format!("({descriptor})V"),
                false,
            ));
        }
    };
    if prefix {
        load_receiver(code, facades)?;
        read(code, facades)?;
        add_increment(code, &descriptor, delta);
        write(code);
        read(code, facades)?;
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the increment reads back. The temporary's slot is free
    // after its last load, as in `increment_local`.
    let saved = code.save_slots();
    read(code, facades)?;
    let temporary = code.temporary(&descriptor);
    code.store(&descriptor, temporary);
    load_receiver(code, facades)?;
    code.load(&descriptor, temporary);
    add_increment(code, &descriptor, delta);
    write(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `n++`, `++n`, `n += 1` in an object's own code on its property (row 15r44a1, sweep `s23`). The backing
/// field of an object's property is static, so the object's own code reads and writes it with `getstatic`
/// and `putstatic`, and loads no receiver: the object's own `this` is discarded with no code
/// (`object_field_receiver`). The postfix form keeps the old value in a temporary; a statement ends at
/// the `putstatic`. Derived from kotlinc output (probe `objinc`: `fun next() = ++n` is `getstatic; iconst_1;
/// iadd; putstatic; getstatic`; `n++` as a statement is `getstatic; istore tmp; iload tmp; iconst_1; iadd;
/// putstatic`). Custom accessors and delegates of an object's property are not lowered yet (row 15r44a1a).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmPropertiesLowering.kt:patchReceiver
#[allow(clippy::too_many_arguments)]
fn increment_object<'a>(
    code: &mut Code<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    receiver: &Expr<'a>,
    owner_name: &str,
    descriptor: &str,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    if delegated || has_custom_getter(symbol) || has_custom_setter(symbol) {
        return Err(refused("15r44a1a"));
    }
    // Only the object's own `this` (or its implicit receiver) has no code, as `object_field_receiver` needs.
    let own = match receiver {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        }
        | Expr::Object {
            class,
            implicit: true,
            companion_of: None,
            ..
        } => class.internal_name() == owner_name,
        _ => false,
    };
    if !own || code.this_slot.is_none() || code.foreign_this {
        return Err(refused("15r44a2"));
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let name = symbol.name.clone();
    let owner = owner_name.to_owned();
    let get = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner.clone(),
            name.clone(),
            descriptor.to_owned(),
        ));
    };
    let put = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::PUTSTATIC,
            owner.clone(),
            name.clone(),
            descriptor.to_owned(),
        ));
    };
    if prefix {
        get(code);
        add_increment(code, descriptor, delta);
        put(code);
        get(code);
        return Ok(descriptor.to_owned());
    }
    // The old value is kept in a temporary, which the increment reads back (as `increment_member`).
    let saved = code.save_slots();
    get(code);
    let temporary = code.temporary(descriptor);
    code.store(descriptor, temporary);
    code.load(descriptor, temporary);
    add_increment(code, descriptor, delta);
    put(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(descriptor, temporary);
    code.free_temporaries(saved);
    Ok(descriptor.to_owned())
}

/// `count++` and the like on a top-level `var` of a file (rows 15r19q3, 15r44a). In its own facade the
/// field is accessed directly (`getstatic`, `putstatic`). From another class of the file, a private one
/// goes through the facade's synthetic accessors (`access$getCount$p`), and a public one through its
/// getter and setter (`getTotal`, `setTotal`). The postfix form stores the old value in a temporary
/// (`tmp = count; count = tmp + 1; tmp`), and a statement loads nothing after the store. The prefix form is
/// `count = count + 1; count`, and a statement pops the final read. The setter is requested before the
/// getter for the prefix form, the getter before the setter for the postfix form, as the visits of
/// `SyntheticAccessorLowering.kt` request them (`SyntheticAccessorTransformer.visitSetField` before its
/// children, `visitGetField` on the read).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitSetField
fn increment_package<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    symbol: &kt_front::symbols::PropertySymbol<'a>,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Result<String, String> {
    let refused = |row: &str| {
        format!(
            "{}: increment of this property is not lowered yet (row {row})",
            symbol.name
        )
    };
    let Owner::Package { .. } = &symbol.owner else {
        return Err(refused("15r44a1"));
    };
    let Origin::Source { file } = symbol.origin else {
        return Err(refused("15r44a1"));
    };
    let descriptor = descriptor(&symbol.ty)?;
    if !is_numeric_primitive(&descriptor) {
        return Err(refused("15r44e"));
    }
    let delegated = symbol
        .declaration
        .is_some_and(|declaration| declaration.delegate.is_some());
    if file != code.file {
        return Err(refused("15r44a3"));
    }
    if delegated
        || symbol.is_lateinit
        || has_custom_getter(symbol)
        || has_custom_setter(symbol)
        || !matches!(
            symbol.visibility,
            kt_front::symbols::Visibility::Public | kt_front::symbols::Visibility::Private
        )
    {
        return Err(refused("15r44a1"));
    }
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the property is unknown", symbol.name))?
        .clone();
    let private = symbol.visibility == kt_front::symbols::Visibility::Private;
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let direct = code.owner == facade;
    let name = symbol.name.clone();
    let request_getter = |code: &Code<'a>, facades: &Module<'a>| {
        if !direct && private {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticField {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    let request_setter = |code: &Code<'a>, facades: &Module<'a>| {
        if !direct && private {
            facades.request_member_at(
                &facade,
                crate::access::Synthetic::StaticFieldSet {
                    field: name.clone(),
                    descriptor: descriptor.clone(),
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
        }
    };
    if prefix {
        request_setter(code, facades);
    }
    let read = |code: &mut Code<'a>, facades: &Module<'a>| {
        request_getter(code, facades);
        if direct {
            code.insn(Insn::Field(
                op::GETSTATIC,
                facade.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            let accessor = if private {
                crate::access::field_accessor(&name)
            } else {
                getter_name(&name)
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                accessor,
                format!("(){descriptor}"),
                false,
            ));
        }
    };
    let write = |code: &mut Code<'a>| {
        if direct {
            code.insn(Insn::Field(
                op::PUTSTATIC,
                facade.clone(),
                name.clone(),
                descriptor.clone(),
            ));
        } else {
            let accessor = if private {
                crate::access::field_setter_accessor(&name)
            } else {
                setter_name(&name)
            };
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade.clone(),
                accessor,
                format!("({descriptor})V"),
                false,
            ));
        }
    };
    if prefix {
        read(code, facades);
        add_increment(code, &descriptor, delta);
        write(code);
        read(code, facades);
        return Ok(descriptor);
    }
    // The old value is kept in a temporary, which the increment reads back. The temporary's slot is free
    // after the value is loaded, so a `println(count++)` argument takes the same slot (kotlinc's block scope).
    let saved = code.save_slots();
    read(code, facades);
    let slot = code.temporary(&descriptor);
    code.store(&descriptor, slot);
    code.load(&descriptor, slot);
    add_increment(code, &descriptor, delta);
    request_setter(code, facades);
    write(code);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, slot);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `x++`, `++x`, `x--`, `--x` on a local of a primitive type (row 15r44). Derived from kotlinc output
/// (fixtures `incdec15r44`, scratch probes `int`, `prim`):
/// - `Int`: `iinc` for a statement (postfix or prefix), `iinc; iload` for a prefix value, `iload; iinc`
///   for a postfix value. No temporary.
/// - `Long`, `Double`, `Float`, `Short`, `Byte`, `Char`: a postfix keeps the old value in a temporary,
///   `tmp = x; x = tmp + d; tmp` (a statement loads nothing after the store, a value loads `tmp`); a prefix
///   is `x = x + d; x` (a statement loads nothing). The constant is `lconst_1` or `ldc2_w -1` for `Long`,
///   `dconst_1` or `ldc -1.0` for `Double`, `fconst_1` or `ldc -1.0` for `Float`, and `iconst_1` or `iconst_m1`
///   for the int stack; `Short`, `Byte`, `Char` narrow with `i2s`, `i2b`, `i2c`.
///
/// A temporary's slot is free after its last load (`free_temporaries`), as in `increment_property`.
/// Captured locals stay refused (row 15r44b), other types (user `inc`) stay refused (row 15r44e).
fn increment_local<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    function: &str,
    prefix: bool,
    discarded: bool,
    line: u32,
) -> Result<String, String> {
    let refused =
        || format!("line {line}: increment of this local is not lowered yet (row 15r44e)");
    let Some((slot, descriptor)) = code.slots.get(&id).cloned() else {
        return Err(format!(
            "line {line}: increment of a captured local is not lowered yet (row 15r44b)"
        ));
    };
    if code.shared_locals.contains(&id) {
        // A shared `Int` (`IntRef`) incremented as a statement: `tmp = cell.element; cell.element = tmp + d`,
        // the postfix's old value in a temporary (derived from kotlinc output, `capvar15r44bc`). Other
        // forms of a shared local are not lowered yet (row 15r44g2).
        if descriptor != "Lkotlin/jvm/internal/Ref$IntRef;" || !discarded || prefix {
            return Err(format!(
                "line {line}: increment of a shared local in this form is not lowered yet (row 15r44g2)"
            ));
        }
        let (class, element) = cell_element(&descriptor);
        let saved = code.save_slots();
        code.load(&descriptor, slot);
        code.insn(Insn::Field(
            op::GETFIELD,
            class.clone(),
            "element".to_owned(),
            element.clone(),
        ));
        let temporary = code.temporary("I");
        code.store("I", temporary);
        code.load(&descriptor, slot);
        code.load("I", temporary);
        code.push_int(if function == "inc" { 1 } else { -1 });
        code.op(op::IADD);
        code.insn(Insn::Field(
            op::PUTFIELD,
            class,
            "element".to_owned(),
            element,
        ));
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    if code.captured_parameters.contains(&id) {
        return Err(format!(
            "line {line}: increment of a captured local is not lowered yet (row 15r44b)"
        ));
    }
    if !matches!(
        code.types.get(&id),
        Some(Type::Class {
            nullable: false,
            ..
        })
    ) {
        return Err(refused());
    }
    if code
        .backing_field
        .as_ref()
        .is_some_and(|field| field.local == id)
    {
        return Err(refused());
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    if !matches!(descriptor.as_str(), "I" | "J" | "D" | "F" | "S" | "B" | "C") {
        return Err(refused());
    }
    if descriptor == "I" {
        if discarded {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            return Ok("V".to_owned());
        }
        if prefix {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            code.load("I", slot);
        } else {
            // The postfix value is the old value, loaded before the `iinc`.
            code.load("I", slot);
            code.insn(Insn::Iinc(i32::from(slot), delta));
        }
        return Ok("I".to_owned());
    }
    let saved = code.save_slots();
    if prefix {
        code.load(&descriptor, slot);
        add_increment(code, &descriptor, delta);
        code.store(&descriptor, slot);
        if discarded {
            code.free_temporaries(saved);
            return Ok("V".to_owned());
        }
        code.load(&descriptor, slot);
        code.free_temporaries(saved);
        return Ok(descriptor);
    }
    code.load(&descriptor, slot);
    let temp = code.temporary(&descriptor);
    code.store(&descriptor, temp);
    code.load(&descriptor, temp);
    add_increment(code, &descriptor, delta);
    code.store(&descriptor, slot);
    if discarded {
        code.free_temporaries(saved);
        return Ok("V".to_owned());
    }
    code.load(&descriptor, temp);
    code.free_temporaries(saved);
    Ok(descriptor)
}

/// `x++` or `x--` as a statement on a local of type `Int?` that is smart cast to `Int` (its slot holds an
/// `Integer`): `aload; intValue; istore tmp; iload tmp; iconst_1; iadd; Integer.valueOf; astore` (derived
/// from kotlinc output, row 15u12a). `None` for any other form, which the caller refuses.
fn increment_boxed_int_local<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    function: &str,
    prefix: bool,
    discarded: bool,
) -> Option<Result<String, String>> {
    if prefix
        || !discarded
        || code.shared_locals.contains(&id)
        || code.captured_parameters.contains(&id)
    {
        return None;
    }
    let (slot, descriptor) = code.slots.get(&id).cloned()?;
    if descriptor != "Ljava/lang/Integer;" {
        return None;
    }
    let delta: i32 = if function == "inc" { 1 } else { -1 };
    let saved = code.save_slots();
    code.load(&descriptor, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/Integer".to_owned(),
        "intValue".to_owned(),
        "()I".to_owned(),
        false,
    ));
    let temp = code.temporary("I");
    code.store("I", temp);
    code.load("I", temp);
    add_increment(code, "I", delta);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "java/lang/Integer".to_owned(),
        "valueOf".to_owned(),
        "(I)Ljava/lang/Integer;".to_owned(),
        false,
    ));
    code.store(&descriptor, slot);
    code.free_temporaries(saved);
    Some(Ok("V".to_owned()))
}

/// An assignment to a Java property that has a setter `setX`, called on the receiver's class.
fn set_java_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    value: &Expr<'a>,
) -> Result<(), String> {
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        return Err("assigning a property of this kind is not lowered yet".to_owned());
    };
    let Owner::Class(class) = &symbol.owner else {
        return Err(format!(
            "assigning property {} of a package is not lowered yet",
            symbol.name
        ));
    };
    if symbol.origin != Origin::Java || symbol.java_field {
        return Err(format!(
            "assigning property {} is not lowered yet ({:?} java_field={})",
            symbol.name, symbol.origin, symbol.java_field
        ));
    }
    let receiver =
        dispatch.ok_or_else(|| format!("the property {} needs a receiver", symbol.name))?;
    expression(code, facades, receiver)?;
    let descriptor = descriptor(&symbol.ty)?;
    let pushed = expression(code, facades, value)?;
    if pushed != descriptor && !(pushed.starts_with('L') && descriptor.starts_with('L')) {
        return Err(format!(
            "the value of property {} does not have its type",
            symbol.name
        ));
    }
    let named = receiver_class(receiver).unwrap_or_else(|| class.clone());
    let interface = owner_is_interface(facades, &named);
    let setter = format!("set{}", symbol.name[..1].to_uppercase() + &symbol.name[1..]);
    code.insn(Insn::Method(
        if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        },
        jvm_name(&named.internal_name()),
        setter,
        format!("({descriptor})V"),
        interface,
    ));
    Ok(())
}

/// The class of a receiver's static type, which kotlinc names in a call even for a member that the
/// class inherits.
/// The class that a type erases to: a class, or the first bound of a type parameter.
fn erased_class(ty: &Type) -> Option<ClassId> {
    match ty {
        Type::Class { id, .. } => Some(id.clone()),
        Type::Flexible(lower, _) => erased_class(lower),
        Type::Param { id, .. } => {
            let bound = TYPE_PARAM_BOUNDS.with(|table| {
                table
                    .borrow()
                    .get(id.0 as usize)
                    .and_then(|bounds| bounds.first().cloned())
            });
            bound.and_then(|bound| erased_class(&bound))
        }
        _ => None,
    }
}

fn receiver_class(receiver: &Expr<'_>) -> Option<ClassId> {
    match receiver.ty() {
        Type::Class { id, .. } => Some(id),
        // A platform value of a Java class (`ConcurrentHashMap.keys`, a `KeySetView!`) is read
        // through its own class.
        Type::Flexible(lower, _) => match *lower {
            Type::Class { id, .. } => Some(id),
            _ => None,
        },
        _ => None,
    }
}

fn get_property<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    dispatch: Option<&Expr<'a>>,
    line: u32,
) -> Result<String, String> {
    if let (kt_front::fir::PropertyTarget::Property(symbol), Some(receiver)) = (property, dispatch)
        && symbol.name == "code"
        && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Char")
    {
        // A `Char` is an `int` on the stack, so its code is the value itself; the `@InlineOnly`
        // getter's expansion resets the last line (see the `Char.code` value above).
        let descriptor = expression(code, facades, receiver)?;
        code.line_reset_at = Some(code.line_count());
        code.char_code_reset_at = Some(code.line_count());
        return Ok(descriptor);
    }
    if let (kt_front::fir::PropertyTarget::Property(symbol), Some(receiver)) = (property, dispatch)
        && symbol.name == "size"
        && matches!(&receiver.ty(), Type::Class { id, .. } if matches!(id.internal_name().as_str(), "kotlin/Array" | "kotlin/ByteArray" | "kotlin/IntArray" | "kotlin/LongArray" | "kotlin/ShortArray" | "kotlin/CharArray" | "kotlin/BooleanArray" | "kotlin/FloatArray" | "kotlin/DoubleArray"))
    {
        // The size of an array is its length. An array of arrays (`Array<IntArray>`) is cast to `Object[]`
        // first (derived from kotlinc output: `arrayOf(intArrayOf(1)).size` is `checkcast [Object; arraylength`).
        let pushed = expression(code, facades, receiver)?;
        if pushed.starts_with("[[") {
            code.insn(Insn::Type(op::CHECKCAST, "[Ljava/lang/Object;".to_owned()));
        }
        code.op(op::ARRAYLENGTH);
        return Ok("I".to_owned());
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.java_field
        && symbol.is_static
        && (dispatch.is_none() || matches!(dispatch, Some(Expr::Object { .. })))
    {
        // A static field of a Java class (or enum constant like `HttpClient.Version.HTTP_1_1`) is read with `getstatic`.
        let Owner::Class(class) = &symbol.owner else {
            return Err(format!(
                "the Java field {} of a package is not lowered yet",
                symbol.name
            ));
        };
        let descriptor = descriptor(&symbol.ty)?;
        let owner = jvm_name(&class.internal_name());
        if let Some(constant) = facades.java_const_value(&owner, &symbol.name) {
            push_constant(code, &constant, &descriptor);
            return Ok(descriptor);
        }
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    if let kt_front::fir::PropertyTarget::Property(symbol) = property
        && symbol.java_field
        && !symbol.is_static
        && let Some(receiver) = dispatch
    {
        // An instance field of a Java class (`this.def` on `GZIPOutputStream`) is read with `getfield`.
        let Owner::Class(class) = &symbol.owner else {
            return Err(format!(
                "the Java field {} of a package is not lowered yet",
                symbol.name
            ));
        };
        expression(code, facades, receiver)?;
        let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let descriptor = descriptor(&symbol.ty)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            jvm_name(&owner.internal_name()),
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    let kt_front::fir::PropertyTarget::Property(symbol) = property else {
        // A Java getter seen as a property: `invokevirtual` of the getter on the receiver.
        let kt_front::fir::PropertyTarget::JavaAccessor { getter, .. } = property else {
            return Err("a property of this kind is not lowered yet".to_owned());
        };
        let Owner::Class(class) = &getter.owner else {
            return Err(format!(
                "the getter {} of a package is not lowered yet",
                getter.name
            ));
        };
        let receiver =
            dispatch.ok_or_else(|| format!("the getter {} needs a receiver", getter.name))?;
        expression(code, facades, receiver)?;
        // The getter is a call: its name on a line of its own (`Duration.between(\n a,\n b\n).seconds`)
        // marks that line at the call, after the receiver (derived from kotlinc output, `letelvis15s4`).
        if line != 0 && receiver.line() != 0 && line != receiver.line() {
            let mapped = code.map_line(line);
            code.line_mark(mapped);
        }
        let descriptor = function_descriptor(getter)?;
        let owner = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let interface = owner_is_interface(facades, &owner);
        code.insn(Insn::Method(
            if interface {
                op::INVOKEINTERFACE
            } else {
                op::INVOKEVIRTUAL
            },
            jvm_name(&owner.internal_name()),
            getter.name.clone(),
            descriptor.clone(),
            interface,
        ));
        return Ok(descriptor[descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")
            + 1..]
            .to_owned());
    };
    let Owner::Class(class) = &symbol.owner else {
        return package_property(code, facades, symbol, dispatch);
    };
    let owner = class.internal_name();
    let descriptor = descriptor(&symbol.ty)?;
    // The entries of an enum class are read through its static `getEntries()`, which kotlinc calls
    // without a receiver.
    if dispatch.is_none()
        && symbol.name == "entries"
        && symbol.declaration.is_none()
        && descriptor == "Lkotlin/enums/EnumEntries;"
    {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            "getEntries".to_owned(),
            format!("(){descriptor}"),
            false,
        ));
        return Ok(descriptor);
    }
    // A `@JvmField` of a library object is a static field of its class, which kotlinc reads with
    // `getstatic` and no receiver.
    if matches!(symbol.origin, Origin::Kotlin)
        && let Some(field) = facades.static_field(&owner, &symbol.name)
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            field.clone(),
        ));
        return Ok(field);
    }
    // A `@JvmField` property of a source companion or object is a public static field on the outer
    // class/interface (for a companion) or on the object itself, read directly with `getstatic`.
    if is_jvm_field(symbol) {
        if let Some((outer, _)) = facades.companion_of(&owner) {
            code.insn(Insn::Field(
                op::GETSTATIC,
                outer,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
        if is_object_class(&owner) {
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
        if let Some(receiver) = dispatch {
            expression(code, facades, receiver)?;
            code.insn(Insn::Field(
                op::GETFIELD,
                owner,
                symbol.name.clone(),
                descriptor.clone(),
            ));
            return Ok(descriptor);
        }
    }
    let receiver = dispatch.ok_or_else(|| {
        format!(
            "property {} without a receiver is not lowered yet",
            symbol.name
        )
    })?;
    // A property with a getter and no backing field is read through its getter.
    // An interface's property has no backing field: it is read through its getter.
    let has_field = !owner_is_interface(facades, class)
        && !symbol
            .declaration
            .is_some_and(|declaration| declaration.delegate.is_some())
        && (symbol.constructor_parameter.is_some()
            || !symbol.declaration.is_some_and(|declaration| {
                declaration.getter.is_some() && declaration.initializer.is_none()
            }));
    // A public inline function's body reads its class's properties through their getters, as kotlinc does,
    // since its code is copied into other classes.
    // A property with a custom getter is read through it, inside its class too, private or not: a private
    // getter with `invokespecial` (kotlinc, derived from kotlinc output, probes of `show() = y + 1`).
    // A `lateinit` property is read through its getter inside its class too: the getter checks it (fixture `lateinit15r19m`).
    // A private one has no getter: its field is read and checked where it is read (fixture `lateinit15r19q_a`).
    let private_lateinit =
        symbol.is_lateinit && symbol.visibility == kt_front::symbols::Visibility::Private;
    let through_getter = (code.public_inline
        && symbol.visibility != kt_front::symbols::Visibility::Private
        && matches!(receiver, Expr::This { .. })
        && code.this_class.as_deref() == Some(owner.as_str()))
        || has_custom_getter(symbol)
        || (symbol.is_lateinit && !private_lateinit);
    let overriding = symbol
        .declaration
        .is_some_and(|d| d.modifiers.has("override"))
        || symbol
            .constructor_parameter
            .is_some_and(|p| p.modifiers.has("override"));
    let inside = has_field
        && !through_getter
        && !overriding
        && symbol.modality != kt_front::symbols::Modality::Open
        && facades.companion_of(&owner).is_none()
        // A lambda's receiver of the class's type is read through the lambda, not the method's `this`.
        && matches!(receiver, Expr::This { target: kt_front::fir::ThisTarget::Class(_), .. })
        && code.this_class.as_deref() == Some(owner.as_str())
        // A lambda of an anonymous object that took the enclosing class's `this` is a method of the
        // object: it calls the getter.
        && !code.foreign_this;
    // A final property of the class read through any other value of the class is read from its field
    // too, as kotlinc does inside the class (except companion properties, which live on the outer class).
    let through_value = has_field
        && !inside
        && !through_getter
        && !overriding
        && symbol.modality == kt_front::symbols::Modality::Final
        && facades.companion_of(&owner).is_none()
        // A lambda's method of the class (static, without `this`) reads the field too.
        && !code.foreign_this
        && (code.this_class.as_deref() == Some(owner.as_str())
            || code.this_class.is_none() && code.owner == owner)
        && matches!(&receiver.ty(), Type::Class { id, .. } if id.internal_name() == owner);
    // The backing field of a companion's property is a static field of the outer class. The outer
    // class reads it directly, public or private, as kotlinc does; other classes call the getter, or
    // the accessor of a private field.
    let companion_outer = has_field
        .then(|| {
            facades
                .companion_of(&owner)
                .filter(|(outer, _)| !facades.is_interface(outer))
                .map(|(outer, _)| outer)
        })
        .flatten();
    if let Some(outer) = companion_outer
        .as_ref()
        .filter(|outer| code.owner == **outer)
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            outer.clone(),
            symbol.name.clone(),
            descriptor.clone(),
        ));
        return Ok(descriptor);
    }
    let private_companion_outer =
        companion_outer.filter(|_| symbol.visibility == kt_front::symbols::Visibility::Private);
    if let Some(outer) = private_companion_outer {
        facades.request_member_at(
            &outer,
            crate::access::Synthetic::CompanionField {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            outer,
            crate::access::companion_field_accessor(&symbol.name),
            format!("(){descriptor}"),
            false,
        ));
        return Ok(descriptor);
    }
    let private_field = has_field
        && !inside
        && !through_value
        && symbol.visibility == kt_front::symbols::Visibility::Private
        && code.this_class.as_deref() != Some(owner.as_str());
    if inside && is_object_class(&owner) {
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if inside {
        load_this(code, class)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if through_value && is_object_class(&owner) {
        object_field_receiver(code, facades, symbol, receiver)?;
        code.insn(Insn::Field(
            op::GETSTATIC,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if through_value {
        expression(code, facades, receiver)?;
        code.insn(Insn::Field(
            op::GETFIELD,
            owner,
            symbol.name.clone(),
            descriptor.clone(),
        ));
        if private_lateinit {
            lateinit_read_check(code, &symbol.name);
        }
    } else if private_field {
        // A private field read from another class goes through the owner's static accessor.
        expression(code, facades, receiver)?;
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::Field {
                field: symbol.name.clone(),
                descriptor: descriptor.clone(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            crate::access::field_accessor(&symbol.name),
            format!("(L{owner};){descriptor}"),
            false,
        ));
    } else {
        // The length of a string literal is a constant, which kotlinc folds.
        if let (
            Expr::Const {
                value: kt_front::fir::Constant::String(text),
                ..
            },
            "length",
        ) = (receiver, symbol.name.as_str())
        {
            code.push_int(
                i32::try_from(text.encode_utf16().count()).expect("a string is shorter than 2^31"),
            );
            return Ok("I".to_owned());
        }
        // A getter on a line of its own after its receiver (`xs.filter { }\n.values`): the chain
        // starts on its receiver's first line, and the getter's call marks its own line after the
        // receiver, as kotlinc's `visitCall` marks a call after its arguments (derived from kotlinc
        // output, `chainproplines15s3c`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitCall
        let receiver_start = expr_start_line(receiver);
        let own_line = line != 0 && receiver.line() != 0 && line != receiver.line();
        if own_line && receiver_start != 0 && receiver_start < line {
            code.line(receiver_start);
        }
        let pushed = expression(code, facades, receiver)?;
        // A built-in class that is a Java class (`String.length`) has the Java method under the
        // property's own name; a Kotlin property has its getter. The receiver's class names it.
        let named = receiver_class(receiver).unwrap_or_else(|| class.clone());
        let java_name = jvm_name(&named.internal_name());
        // So is an erased generic property (`entry.value.length` of a `Map.Entry<String, String>`).
        if matches!(receiver, Expr::Call { .. } | Expr::GetProperty { .. })
            && pushed.starts_with('L')
            && pushed != format!("L{java_name};")
            && java_name != "java/lang/Object"
        {
            code.insn(Insn::Type(op::CHECKCAST, java_name.clone()));
        }
        if own_line {
            code.line(line);
        } else if line != 0
            && (code.source_reset_at == Some(code.line_count())
                || (code.line_reset_at == Some(code.line_count())
                    && matches!(receiver, Expr::Call { function, .. } if function.flags.inline)))
        {
            // After an inline call with a lambda, the getter's call marks its line again
            // (`pick(p) { it.first }.length`), as `visitCall` does after the line reset. A library inline
            // receiver (`xs.apply { add(1) }.size`) resets the line too, and the getter's call marks it again.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
            let mapped = code.map_line(line);
            code.line_mark(mapped);
        }
        // `Map.keys`, `values` and `entries` are `keySet()`, `values()` and `entrySet()`, even where the Java class
        // has a method of the same name (`ConcurrentHashMap.keys()` is an `Enumeration`).
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/BuiltinSpecialProperties.kt
        let (owner, name) = if let Some(special) = special_builtin_getter(class, &symbol.name) {
            (java_name, special.to_owned())
        // A built-in property that the Java class has as a method of its own name (`StringBuilder.length()`,
        // `CharSequence.length`) is that method: the class's name is the Java one, so no rename is needed.
        } else if matches!(symbol.origin, Origin::Builtin)
            && facades.has_nullary_method(&java_name, &symbol.name)
        {
            (java_name, symbol.name.clone())
        } else if class.internal_name() == "kotlin/Enum"
            || (class.internal_name().starts_with("kotlin/collections/") && symbol.name == "size")
        {
            // `name` and `ordinal` are the Java methods `name()` and `ordinal()` of `java.lang.Enum`, and
            // `size` is `size()` of the collections.
            (named.internal_name(), symbol.name.clone())
        } else {
            let mut getter = crate::mangle::getter_name(&symbol.name, &symbol.ty);
            // An `internal` property of a source class/companion has its getter mangled with the module name.
            if matches!(symbol.origin, Origin::Source { .. })
                && symbol.visibility == kt_front::symbols::Visibility::Internal
            {
                getter = format!("{getter}${}", facades.module_suffix());
            }
            (java_name, getter)
        };
        let interface = owner_is_interface(facades, &named);
        // A private getter is called with `invokespecial`, as kotlinc calls private members.
        let private = symbol.visibility == kt_front::symbols::Visibility::Private;
        code.insn(Insn::Method(
            if private {
                op::INVOKESPECIAL
            } else if interface {
                op::INVOKEINTERFACE
            } else {
                op::INVOKEVIRTUAL
            },
            owner,
            name,
            format!("(){descriptor}"),
            interface && !private,
        ));
    }
    Ok(descriptor)
}

/// The JVM method of a built-in collection property that is not named by its getter.
fn special_builtin_getter(class: &ClassId, name: &str) -> Option<&'static str> {
    // The size of an atomic array is the JDK's `length()`.
    // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/SpecialGenericSignatures.kt (the atomics of its JVM builtins)
    if name == "size"
        && matches!(
            class.internal_name().as_str(),
            "kotlin/concurrent/atomics/AtomicIntArray"
                | "kotlin/concurrent/atomics/AtomicLongArray"
                | "kotlin/concurrent/atomics/AtomicArray"
        )
    {
        return Some("length");
    }
    if !matches!(
        class.internal_name().as_str(),
        "kotlin/collections/Map" | "kotlin/collections/MutableMap"
    ) {
        return None;
    }
    match name {
        "keys" => Some("keySet"),
        "values" => Some("values"),
        "entries" => Some("entrySet"),
        _ => None,
    }
}

/// The JVM name of the getter of a property: `get` and the name with a capital first letter.
/// The JVM name of a property's setter: `setX`.
pub fn setter_name(property: &str) -> String {
    let mut chars = property.chars();
    match chars.next() {
        Some(first) => format!("set{}{}", first.to_uppercase(), chars.as_str()),
        None => "set".to_owned(),
    }
}

/// The visibility of a `var`'s setter when it is written with one (`private set`, `protected set`); None for
/// a setter with the property's visibility or none. The setter's visibility is its own, not the property's.
/// Derived from kotlinc output (fixture `cvar15r19f`: `Box` has no `setSize`; `privset15r19g`: `protected
/// set` is a `protected final setProt`).
pub fn setter_visibility(
    property: &kt_front::symbols::PropertySymbol<'_>,
) -> Option<kt_front::symbols::Visibility> {
    if !property.is_var {
        return None;
    }
    let modifiers = &property.declaration?.setter.as_ref()?.modifiers;
    if modifiers.has("private") {
        Some(kt_front::symbols::Visibility::Private)
    } else if modifiers.has("protected") {
        Some(kt_front::symbols::Visibility::Protected)
    } else {
        None
    }
}

/// Whether a property's setter is `private`: kotlinc writes no setter method for it, and the property's
/// reference is read-only (fixture `cvar15r19f`).
pub fn private_setter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    setter_visibility(property) == Some(kt_front::symbols::Visibility::Private)
}

pub fn getter_name(property: &str) -> String {
    let mut chars = property.chars();
    match chars.next() {
        Some(first) => format!("get{}{}", first.to_uppercase(), chars.as_str()),
        None => "get".to_owned(),
    }
}

/// Pushes one argument for the parameter at `index` of a function, as a call passes it. Returns
/// whether the argument is a default, whose placeholder is passed with its bit set in the mask.
pub fn push_argument<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    index: usize,
    argument: &Argument<'a>,
) -> Result<bool, String> {
    let value = match argument {
        Argument::Value(value) => value,
        Argument::Default => {
            let parameter = function
                .params
                .get(index)
                .ok_or_else(|| format!("{}: a default argument has no parameter", function.name))?;
            placeholder(code, &descriptor(&parameter.ty)?)?;
            return Ok(true);
        }
        Argument::Vararg(elements, element) => {
            vararg_array(code, facades, function, elements, element.as_ref())?;
            return Ok(false);
        }
    };
    // A smart cast passed on as its declared type needs no cast: the operand is passed.
    let value = match value {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => &**operand,
        other => other,
    };
    // Platform `Int!` values given to an erased type parameter (`listOf(m.get(k))`, `id(local)`): kotlinc passes a
    // call's value unread and unboxes and reboxes a local, which is not lowered yet (row 15s4i17).
    if let Some(parameter) = function.params.get(index)
        && matches!(parameter.ty, Type::Param { .. })
        && parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
        && matches!(value.ty(), Type::Flexible(..))
        && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L'))
        && match value {
            Expr::Call {
                function: callee, ..
            } => matches!(callee.origin, Origin::Java),
            Expr::GetLocal { .. } => true,
            _ => false,
        }
    {
        return Err(format!(
            "a platform `Int!` of a Java call or a local given to the type parameter of {} is not lowered yet (row 15s4i17)",
            function.name
        ));
    }
    // A callable reference of a Kotlin function type given to a Java functional interface is passed as the
    // `FunctionN` it is, cast to the interface (`m.merge(k, 1, Integer::sum)`), which is not lowered yet (row 15s4i16).
    if let Some(parameter) = function.params.get(index)
        && (matches!(value, Expr::CallableReference { sam: None, .. })
            || matches!(value, Expr::Lambda(lambda) if lambda.from_reference))
        && value
            .ty()
            .class_id()
            .is_some_and(|id| id.package.starts_with("kotlin"))
        && descriptor(&parameter.ty).is_ok_and(|d| d.starts_with("Ljava/"))
    {
        return Err(format!(
            "a callable reference given to the Java interface of {} is not lowered yet (row 15s4i16)",
            function.name
        ));
    }
    // A function value that is not a lambda or a reference (a local `val f: (Int, Int) -> Int`) given to a Java
    // functional interface is a SAM conversion of the value, which is not lowered yet: it was checkcast to the
    // interface (a `ClassCastException` at run time).
    if let Some(parameter) = function.params.get(index)
        && !matches!(value, Expr::Lambda(_))
        && crate::lambda::is_function_type(&value.ty())
        && descriptor(&parameter.ty)
            .is_ok_and(|d| d.starts_with("Ljava/") && d != OBJECT_DESCRIPTOR)
    {
        return Err(format!(
            "a function value given to the Java interface method {} is not lowered yet (row 15s4i16h)",
            function.name
        ));
    }
    let check_slots = function
        .params
        .get(index)
        .and_then(|parameter| reserve_platform_check(code, value, &parameter.ty));
    // A generic value given to an erased parameter is passed as the `Object` it is: kotlinc
    // coerces a call's value to the parameter's JVM type only (derived from kotlinc output:
    // `l.elementAt(0) to l.elementAtOrNull(1)` has no `checkcast`, `ParametersKt.toParameter`).
    // An `Any` parameter (`println(message: Any?)`) is the `Object` too: kotlinc passes the value as is
    // (derived from kotlinc output, `println(xs.maxByOrNull { it.length })`: no `checkcast String`).
    code.erased_argument = function.params.get(index).is_some_and(|parameter| {
        parameter_descriptor(parameter).as_deref() == Ok(OBJECT_DESCRIPTOR)
    });
    // A platform local given for a primitive parameter is pushed as its wrapper, so its `checkNotNull` reads the
    // slot (kotlinc: `aload; checkNotNull; aload; intValue`; derived from kotlinc output, row 15r35aq9).
    code.keep_platform_wrapper = matches!(value, Expr::GetLocal { .. })
        && function.params.get(index).is_some_and(|parameter| {
            descriptor(&parameter.ty).is_ok_and(|d| !d.starts_with('L') && d != "V")
        });
    let pushed = expression(code, facades, value);
    code.keep_platform_wrapper = false;
    if let Some(saved) = check_slots {
        code.free_temporaries(saved);
    }
    let mut pushed = pushed?;
    // A platform local given to a non-null parameter is checked as an extension receiver is.
    if let Some(parameter) = function.params.get(index) {
        check_platform_local(code, value, &parameter.ty);
    }
    // A `Unit` call (a `void` method) passed as a value pushes the `Unit` object, as kotlinc
    // materializes it (`gen(foo(s))`).
    if pushed == "V"
        && !is_nothing(&value.ty())
        && function.params.get(index).is_some_and(|parameter| {
            matches!(parameter.ty, Type::Param { .. })
                || descriptor(&parameter.ty).is_ok_and(|d| d.starts_with('L'))
        })
    {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
        pushed = "Lkotlin/Unit;".to_owned();
    }
    // A value class passed for a type parameter (`listOf(Name("a"))`) is boxed (`box-impl`).
    if let Some(parameter) = function.params.get(index)
        && matches!(parameter.ty, Type::Param { .. })
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = &value.ty()
        && value_class_underlying(id).as_deref() == Some(pushed.as_str())
    {
        pushed = box_for(code, &pushed, &value.ty());
    }
    // A wrapper passed for a primitive parameter (a smart cast of `Long?` to `Long`) is unboxed.
    if let Some(parameter) = function.params.get(index)
        && let Ok(wanted) = descriptor(&parameter.ty)
        && !wanted.starts_with('L')
        && pushed.starts_with('L')
        && !matches!(&parameter.ty, Type::Class { id, .. } if value_class_underlying(id).is_some())
    {
        // A value that is its wrapper already (`Long?` smart cast to `Long`) is unboxed by the
        // wrapper's own accessor, with no cast (`Long.longValue`), as kotlinc does.
        if crate::lambda::boxed(&wanted) == pushed && matches!(value.ty(), Type::Flexible(..)) {
            // A platform `Int!` call given for a primitive parameter is checked under its text, then read
            // with `Number.intValue` (kotlinc: `dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast
            // Number; intValue`, derived from kotlinc output, fixture platop15r35aq8 `takes(ai(n))`).
            let local = matches!(value, Expr::GetLocal { .. });
            let var = matches!(value, Expr::GetLocal { id, .. } if code.var_locals.contains(id));
            if var {
                return Err(
                    "a platform `var` given for a primitive parameter is not lowered yet (row 15r35aq16)".to_owned(),
                );
            }
            pushed = unbox_platform_operand(code, pushed, value, &wanted, !local)?;
        } else if crate::lambda::boxed(&wanted) == pushed {
            let length = code.insns.len();
            unbox_wrapper(code, &wanted);
            code.insns.remove(length);
            pushed = wanted;
        } else {
            pushed = crate::lambda::unbox_result(code, &wanted)?;
        }
    }
    // A value class passed as its underlying value (a boxed one is unboxed first).
    if let Some(parameter) = function.params.get(index)
        && let Type::Class {
            id,
            nullable: false,
            ..
        } = &parameter.ty
        && let Some(underlying) = value_class_underlying(id)
        && pushed == format!("L{};", id.internal_name())
        && descriptor(&parameter.ty)? == underlying
    {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            id.internal_name(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        pushed = underlying;
    }
    if let Some(parameter) = function.params.get(index)
        && let Some(text) = platform_text(value)
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && !is_nullable(&parameter.ty)
    {
        // A platform value of a Java field or call passed to a non-null parameter is checked, as kotlinc does.
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        reified_platform_cast(code, &pushed);
    }
    if let Some(parameter) = function.params.get(index) {
        // A primitive passed for a type parameter is boxed, as the erased parameter takes an object;
        // a reference is cast to the erasure of the parameter (its first bound).
        // A primitive passed for a reference parameter (a type parameter, or a nullable `Int?`) is boxed.
        if !pushed.starts_with('L')
            && (matches!(parameter.ty, Type::Param { .. })
                || descriptor(&parameter.ty)?.starts_with('L'))
        {
            // A value class is boxed by its own `box-impl`, as its type is the argument's.
            // The boxed value is cast to the erasure of a type parameter with a bound (`Comparable`), as
            // kotlinc does (derived from kotlinc output, `pick(1, 2)` of `T : Comparable<T>`).
            let boxed = box_for(code, &pushed, &value.ty());
            if matches!(parameter.ty, Type::Param { .. }) {
                checkcast_parameter(code, value, &boxed, &parameter.ty)?;
            }
            return Ok(false);
        }
        checkcast_parameter(code, value, &pushed, &parameter.ty)?;
    }
    Ok(false)
}

/// The arguments of a call, in order. An argument whose class is a subclass of the parameter's
/// class is cast to the parameter's class, as kotlinc does; `null` and `Any` parameters are not.
///
/// A parameter left to its default pushes a placeholder (`0` or `null`), and its bit is set in the
/// returned mask, which the call passes to the function's `$default` method.
pub fn arguments<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
) -> Result<u32, String> {
    let mut mask = 0;
    for (index, argument) in args.iter().enumerate() {
        if push_argument(code, facades, function, index, argument)? {
            mask |= 1 << index;
        }
    }
    Ok(mask)
}

/// The leftmost source line of an expression (walking through chained call/property receivers),
/// used as the start line of a multi-line vararg or argument expression.
pub(crate) fn expr_start_line(expr: &Expr<'_>) -> u32 {
    // A member extension's dispatch receiver is implicit (no source can qualify it), so the
    // expression starts at its extension receiver; derived from kotlinc output
    // (`ClientFilters$FollowRedirects.toNewLocation`).
    match expr {
        Expr::Call {
            extension: Some(r), ..
        }
        | Expr::Call {
            dispatch: Some(r), ..
        }
        | Expr::GetProperty {
            extension: Some(r), ..
        }
        | Expr::GetProperty {
            dispatch: Some(r), ..
        }
        | Expr::TypeOp { operand: r, .. } => {
            let inner = expr_start_line(r);
            if inner != 0 { inner } else { expr.line() }
        }
        Expr::Elvis { left: r, .. }
        | Expr::Equality { left: r, .. }
        | Expr::Comparison { left: r, .. } => {
            let inner = expr_start_line(r);
            if inner != 0 { inner } else { expr.line() }
        }
        _ => expr.line(),
    }
}

/// kotlinc marks the call's line again when an inline receiver's expansion ended the line and no
/// entry was written since (`xs.apply { add(1) }.flatten()`, `xs.apply { add(1) }.isEmpty()`), as
/// after the getter's inline receiver (`Expr::Call` in `getter`). Only for calls without arguments:
/// with one, kotlinc marks before the argument that is not a local load, and a boxed argument moves
/// the mark (`indexOf(1)`, `plusElement(v())`), which is not derived yet (row 15s7g4).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
fn mark_after_inline_receiver(
    code: &mut Code<'_>,
    receiver: &Expr<'_>,
    args: &[Argument<'_>],
    call_line: u32,
) {
    if call_line != 0
        && args.is_empty()
        && matches!(receiver, Expr::Call { function, .. } if function.flags.inline)
        && code.line_reset_at == Some(code.line_count())
    {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
}

/// Like `arguments`, but emits each value argument's source line before evaluating it and, when
/// `restore_line` is true, restores `call_line` after arguments before the call instruction.
/// When `track_call_line` is true (`Expr::Call`, not `Expr::New`), records `call_line` in
/// `code.current_call_line` for inline lambda class bridge line numbers.
pub fn arguments_with_lines<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
    restore_line: bool,
    track_call_line: bool,
) -> Result<u32, String> {
    let saved_call_line = code.current_call_line;
    if track_call_line && call_line != 0 {
        code.current_call_line = Some(call_line);
    }
    let mut mask = 0;
    let mut moved = false;
    let after_inline = std::mem::take(&mut code.args_after_inline) && !function.flags.inline;
    for (index, argument) in args.iter().enumerate() {
        match argument {
            Argument::Value(value) => {
                let arg_line = expr_start_line(value);
                // After an inline receiver's expansion reset kotlinc's last line, the first argument
                // whose expression marks its own line writes the call's line before it: a constant
                // (`xs.apply { add(1) }.plus(2)`: `line 1: 27` at the `iconst_2`) or a local load
                // (`indexOf(n)`, `line 9: 25` at the `iload`). Derived from kotlinc output; kotlinc
                // marks through `visitConst`/`visitGetValue` (ExpressionCodegen.kt), reset by
                // LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded. Not for inline callees (their
                // arguments are not generated by `gen`), lambdas (own line) or inline call arguments.
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
                let inline_reset = after_inline
                    && call_line != 0
                    && arg_line == call_line
                    && code.line_reset_at == Some(code.line_count())
                    && !matches!(value, Expr::Lambda(_))
                    && !matches!(value, Expr::Call { function, .. } if function.flags.inline);
                if inline_reset {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
                // A lambda marks its own line (`lambda::lambda`).
                if arg_line != 0 && !inline_reset {
                    if !matches!(value, Expr::Lambda(_)) {
                        code.line(arg_line);
                    }
                    if arg_line != call_line {
                        moved = true;
                    }
                }
                // After a `Char.code` argument reset kotlinc's last line, the call's line is marked
                // before the next argument that is not a plain local load (`foo(c.code, 1)` has
                // `line 19: 1` at the `iconst_1`). Same rule as `line_before_non_load` (15r30c).
                // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
                if call_line != 0
                    && code.char_code_reset_at == Some(code.line_count())
                    && !matches!(value, Expr::GetLocal { .. })
                {
                    let mapped = code.map_line(call_line);
                    code.line_mark(mapped);
                }
            }
            Argument::Default => {
                if moved && call_line != 0 {
                    code.line(call_line);
                }
            }
            Argument::Vararg(elements, _) => {
                if elements
                    .iter()
                    .any(|(_, e)| expr_start_line(e) != call_line)
                {
                    moved = true;
                }
            }
        }
        if push_argument(code, facades, function, index, argument)? {
            mask |= 1 << index;
        }
    }
    code.current_call_line = saved_call_line;
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
    // (the call's line is marked before the call instruction; without arguments it is new only
    // after an inline expansion forgot the current line, derived from kotlinc output).
    if restore_line
        && call_line != 0
        && (!args.is_empty() || code.line_reset_at == Some(code.line_count()))
    {
        // An argument's inline expansion reset kotlinc's last line: the call's line is written again
        // (`foo(c.code)` has `line 25: 1` at the `invokestatic`).
        if code.char_code_reset_at == Some(code.line_count()) {
            let mapped = code.map_line(call_line);
            code.line_mark(mapped);
        } else {
            code.line(call_line);
        }
    }
    Ok(mask)
}

/// The name of a static Java field read as a platform value (`Instant.EPOCH`), if the expression is one.
/// The text that kotlinc names a platform value by in its null check: the name of a Java field, or the
/// name of a Java method with its arguments left out (`systemUTC(...)`).
/// A platform value (of a Java method or field) given to a non-null extension receiver is checked, as
/// kotlinc does, under the text of the call (`array().isEmpty()`).
pub(crate) fn check_platform_receiver(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    pushed: &str,
    receiver_type: &Type,
) {
    check_platform_local(code, value, receiver_type);
    if !is_nullable(receiver_type)
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && let Some(text) = platform_text(value)
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
}

/// A platform value's not-null check (`IMPLICIT_NOTNULL`) holds the value in a temporary taken before
/// the value is computed (`irLetS`), so the slots of the value's own temporaries and inlined locals
/// come after it; the temporary itself becomes a `dup` (`TemporaryVariablesEliminationTransformer`).
/// Returns the slots to restore once the value is computed, when the value is checked.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
pub(crate) fn reserve_platform_check(
    code: &mut Code<'_>,
    value: &Expr<'_>,
    ty: &Type,
) -> Option<u16> {
    (platform_text(value).is_some() && !is_nullable(ty)).then(|| {
        let saved = code.save_slots();
        code.temporary(OBJECT_DESCRIPTOR);
        saved
    })
}

/// kotlinc casts a checked platform value to its non-null type, a cast its redundant-cast elimination
/// drops except in a method with a reified marker, which it does not optimize.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
pub(crate) fn reified_platform_cast(code: &mut Code<'_>, pushed: &str) {
    if code.reified_marker && pushed.starts_with('L') && pushed != OBJECT_DESCRIPTOR {
        code.insn(Insn::Type(
            op::CHECKCAST,
            pushed[1..pushed.len() - 1].to_owned(),
        ));
    }
}

/// A local of a platform type (a `with` receiver of `System.getProperty(..)`) given to a non-null
/// extension receiver is checked with `Intrinsics.checkNotNull` before its load, the first time
/// only: kotlinc's `RedundantNullCheckMethodTransformer` drops the later checks of the same local.
pub(crate) fn check_platform_local(code: &mut Code<'_>, value: &Expr<'_>, receiver_type: &Type) {
    let platform_parameter =
        matches!(value, Expr::GetLocal { id, .. } if code.platform_parameters.contains(id));
    if is_nullable(receiver_type)
        || !(platform_parameter || matches!(value.ty(), Type::Flexible(..)))
    {
        return;
    }
    check_platform_slot(code);
}

/// Checks the local just loaded (`aload`) with `Intrinsics.checkNotNull`, once per slot.
fn check_platform_slot(code: &mut Code<'_>) {
    let Some(&Insn::Var(op::ALOAD, slot)) = code.insns.last() else {
        return;
    };
    if !code.checked_platform_slots.insert(slot) {
        return;
    }
    code.insns.pop();
    code.insn(Insn::Var(op::ALOAD, slot));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "checkNotNull".to_owned(),
        "(Ljava/lang/Object;)V".to_owned(),
        false,
    ));
    code.insn(Insn::Var(op::ALOAD, slot));
}

/// A call of a Java class's `toString()`: a non-null `String`, as it overrides `Any.toString()`, which
/// kotlinc checks where it is stored or returned (`val text = StringWriter().toString()`), though not
/// where it is passed on.
// A `toString` on a nullable receiver (`d: Duration?`, `d.toString()`) is `Any?.toString()`, which is
// `String.valueOf(Object)` with no `checkNotNullExpressionValue` (derived from kotlinc output, fixture
// nulltostring15s8e); only a non-null Java receiver's platform `toString()` gets the check.
pub(crate) fn is_java_to_string(value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call {
        function,
        dispatch: Some(receiver),
        safe: false,
        ..
    } if matches!(function.origin, Origin::Java)
        && function.name == "toString"
        && function.params.is_empty()
        && !function.flags.is_static
        && !matches!(receiver.as_ref(), Expr::Super { .. })
        && !receiver.ty().is_marked_nullable())
}

/// A built-in collection property read on a Java class that overrides its getter with a narrower
/// type (`ConcurrentHashMap.keys`, a `KeySetView`): the built-in getter (`keySet()Set`) is called,
/// and its value is cast to the override's type where it is used as one (a member call on it).
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/scopes/JavaClassUseSiteMemberScope.kt:syntheticPropertyFromOverride
fn is_java_override_value(value: &Expr<'_>) -> bool {
    matches!(value, Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(_),
        ..
    } if matches!(symbol.origin, Origin::Builtin)
        && matches!(&symbol.owner, Owner::Class(class) if special_builtin_getter(class, &symbol.name).is_some()))
}

pub(crate) fn platform_text(value: &Expr<'_>) -> Option<String> {
    // A built-in `Map` property read on a Java class (`ConcurrentHashMap.values`) is a platform
    // value. Only those of `special_builtin_getter` are handled.
    if let Expr::GetProperty {
        property: kt_front::fir::PropertyTarget::Property(symbol),
        dispatch: Some(receiver),
        extension: None,
        ..
    } = value
        && matches!(symbol.origin, Origin::Builtin)
        && matches!(&symbol.owner, Owner::Class(class) if special_builtin_getter(class, &symbol.name).is_some())
        && matches!(value.ty(), Type::Class { .. } | Type::Flexible(..))
        && receiver_class(receiver)
            .is_some_and(|class| !class.internal_name().starts_with("kotlin/"))
        && !matches!(
            descriptor(&value.ty()).as_deref(),
            Ok("I" | "Z" | "J" | "C" | "D" | "F" | "B" | "S")
        )
    {
        return Some(format!("<get-{}>(...)", symbol.name));
    }
    if is_java_to_string(value) {
        return Some("toString(...)".to_owned());
    }
    // A JDK member whose result the table enhances (`Optional.of`, `Optional.get`) is enhanced to a
    // non-platform type (predefinedEnhancementInfo.kt), but kotlinc still checks its result under
    // the call's text (derived from kotlinc output: `of(...)`, `get(...)`).
    if let Expr::Call { function, .. } = value
        && matches!(function.origin, Origin::Java)
        && let Owner::Class(class) = &function.owner
        && let Some(descriptor) = function.jvm_descriptor.as_deref()
        && kt_front::predefined::lookup(&class.internal_name(), &function.name, descriptor)
            .is_some_and(|entry| entry.ret.is_some())
        && !is_nullable(&value.ty())
    {
        return Some(format!("{}(...)", function.name));
    }
    // `getOrDefault` on a Java map class (`HashMap`) is the Java default method of the mapped `Map`
    // (`@PlatformDependent`), a platform result; on a Kotlin `Map` receiver it is the built-in
    // non-platform member. Checked under the call's text (derived from kotlinc output).
    // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/FirJvmDelegatedMembersFilter.kt:shouldNotGenerateDelegatedMember
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        ..
    } = value
        && matches!(function.origin, Origin::Builtin)
        && function.name == "getOrDefault"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/collections/Map")
        && receiver_class(receiver)
            .is_some_and(|class| !class.internal_name().starts_with("kotlin/"))
        && !is_nullable(&value.ty())
    {
        return Some("getOrDefault(...)".to_owned());
    }
    if !matches!(value.ty(), Type::Flexible(..)) {
        return None;
    }
    match value {
        Expr::Call { function, .. } => Some(format!("{}(...)", function.name)),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::JavaAccessor { getter, .. },
            ..
        } => Some(format!("{}(...)", getter.name)),
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } if symbol.visibility == kt_front::symbols::Visibility::Private
            && matches!(symbol.owner, Owner::Class(ref c) if c.relative.ends_with(".Companion") || c.relative == "Companion") =>
        {
            Some(format!(
                "{}(...)",
                crate::access::companion_field_accessor(&symbol.name)
            ))
        }
        // A Kotlin property whose type is a platform type argument of its receiver (`entry.value` of
        // a `Map.Entry` of a Java map) is read by its getter (derived from kotlinc output:
        // `<get-value>(...)`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            ..
        } if !symbol.java_field
            && !matches!(symbol.origin, Origin::Java)
            && matches!(symbol.ty, Type::Param { .. }) =>
        {
            Some(format!("<get-{}>(...)", symbol.name))
        }
        _ => platform_java_field(value).map(str::to_owned),
    }
}

fn platform_java_field<'a>(value: &'a Expr<'_>) -> Option<&'a str> {
    match value {
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            dispatch,
            ..
        } if symbol.java_field
            && matches!(symbol.ty, Type::Flexible(..))
            && (dispatch.is_none() || symbol.is_static) =>
        {
            // A static field imported by its name (`import java.time.Duration.ZERO`) is read through
            // its class.
            Some(&symbol.name)
        }
        _ => None,
    }
}

/// The elements of a `vararg` with the elements of its spread `arrayOf(...)` calls in place of the
/// calls: `listOf(*arrayOf("x"), y)` stores `"x"` and `y` in one array, with no `SpreadBuilder`. An
/// empty `arrayOf()` adds nothing.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/VarargLowering.kt:addVararg
fn flatten_array_of_spreads<'s, 'a>(
    elements: &'s [(bool, Expr<'a>)],
    out: &mut Vec<&'s (bool, Expr<'a>)>,
) {
    for item in elements {
        if item.0
            && let Expr::Call { function, args, .. } = &item.1
            && matches!(function.origin, Origin::Builtin)
            && matches!(
                function.name.as_str(),
                "arrayOf"
                    | "intArrayOf"
                    | "longArrayOf"
                    | "charArrayOf"
                    | "booleanArrayOf"
                    | "byteArrayOf"
                    | "shortArrayOf"
                    | "doubleArrayOf"
                    | "floatArrayOf"
            )
            && let [Argument::Vararg(inner, _)] = args.as_slice()
        {
            flatten_array_of_spreads(inner, out);
        } else {
            out.push(item);
        }
    }
}

/// The array of a `vararg` parameter: an empty one is `anewarray` of no elements; otherwise the
/// array is kept in a temporary while each element is stored, as kotlinc does. Reference elements
/// only; spread arguments (`*array`) are not lowered yet.
pub(crate) fn vararg_array<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    elements: &[(bool, Expr<'a>)],
    inferred: Option<&Type>,
) -> Result<(), String> {
    let mut flat = Vec::with_capacity(elements.len());
    flatten_array_of_spreads(elements, &mut flat);
    let elements = flat.as_slice();
    let parameter = function
        .params
        .iter()
        .find(|parameter| parameter.vararg_element.is_some())
        .ok_or_else(|| {
            format!(
                "{}: a vararg argument has no vararg parameter",
                function.name
            )
        })?;
    let element = parameter.vararg_element.as_ref().ok_or_else(|| {
        format!(
            "{}: a vararg argument has no vararg parameter",
            function.name
        )
    })?;
    // A generic element type is the type of the arguments (kotlinc's inferred type), which must agree.
    let element_descriptor = if let Some(inferred) = inferred
        && matches!(element, Type::Param { .. })
        && !matches!(inferred, Type::Param { .. } | Type::Error)
    {
        // The element type the call inferred (`CharSequence` for a `String` and a `StringBuilder`).
        if let Some(class) = value_class_element(inferred) {
            class
        } else {
            let wanted = descriptor(inferred)?;
            if wanted.starts_with('L') || wanted.starts_with('[') {
                wanted
            } else {
                crate::lambda::boxed(&wanted)
            }
        }
    } else if matches!(element, Type::Param { .. }) {
        match elements.first() {
            Some((_, first)) => {
                let wanted = descriptor(&first.ty())?;
                for (_, value) in elements {
                    if descriptor(&value.ty())? != wanted {
                        return Err(format!(
                            "{}: vararg arguments of different types are not lowered yet",
                            function.name
                        ));
                    }
                }
                // A generic `vararg` of primitives is an array of their wrappers (`arrayOf(n)` is `Integer[]`,
                // its `T` is a reference): the elements are boxed into it (derived from kotlinc output, row 15r35aq16).
                if let Some(class) = value_class_element(&first.ty()) {
                    class
                } else if wanted.starts_with(['L', '[']) {
                    wanted
                } else {
                    crate::lambda::boxed(&wanted)
                }
            }
            None => OBJECT_DESCRIPTOR.to_owned(),
        }
    } else if let Some(class) = value_class_element(element) {
        class
    } else {
        descriptor(element)?
    };
    // A primitive element is an array of its primitive type (`newarray`, then the typed store); a
    // reference or array element is an `anewarray` of its class or array descriptor.
    let array = format!("[{element_descriptor}");
    if elements.iter().any(|(spread, _)| *spread) {
        return spread_array(code, facades, elements, &element_descriptor, &array);
    }
    let (create, store) = match element_descriptor.as_str() {
        "Z" => (Some(4), op::BASTORE),
        "C" => (Some(5), op::CASTORE),
        "F" => (Some(6), op::FASTORE),
        "D" => (Some(7), op::DASTORE),
        "B" => (Some(8), op::BASTORE),
        "S" => (Some(9), op::SASTORE),
        "I" => (Some(10), op::IASTORE),
        "J" => (Some(11), op::LASTORE),
        _ => (None, op::AASTORE),
    };
    let new_array = |code: &mut Code<'a>| match create {
        Some(atype) => code.insn(Insn::IntOp(op::NEWARRAY, atype)),
        None => {
            let element_name = if element_descriptor.starts_with('L') {
                element_descriptor[1..element_descriptor.len() - 1].to_owned()
            } else {
                element_descriptor.clone()
            };
            code.insn(Insn::Type(op::ANEWARRAY, element_name));
        }
    };
    if elements.is_empty() {
        code.push_int(0);
        new_array(code);
        return Ok(());
    }
    let vararg_line = expr_start_line(&elements[0].1);
    if vararg_line != 0 {
        code.line(vararg_line);
    }
    let slot = code.temporary(&array);
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    new_array(code);
    code.store(&array, slot);
    for (index, (_, value)) in elements.iter().enumerate() {
        if vararg_line != 0 {
            code.line(vararg_line);
        }
        code.load(&array, slot);
        code.push_int(i32::try_from(index).expect("too many arguments"));
        let elem_line = expr_start_line(value);
        if elem_line != 0 {
            code.line(elem_line);
        }
        let mut pushed = expression(code, facades, value)?;
        // A call result of a function value that is stored as a reference (`listOf(a("1"))` with
        // `a: (String) -> Int`) stays the `Integer` that `invoke` returned: the unboxing that the
        // call's value took is removed, not undone by a second boxing.
        // Rule derived from kotlinc 2.4.21 output (`listOf(a("1"), a("22"))`), upstream path not checked.
        if element_descriptor.starts_with('L')
            && matches!(pushed.as_str(), "I" | "Z" | "C" | "J" | "D" | "F")
            && matches!(value, Expr::Call { function, .. }
                if matches!(function.return_type, Type::Param { .. })
                    || descriptor(&function.return_type).is_ok_and(|erased| erased == OBJECT_DESCRIPTOR))
            && code.insns.len() >= 2
            && matches!(
                &code.insns[code.insns.len() - 2],
                Insn::Type(op::CHECKCAST, _)
            )
            && matches!(&code.insns[code.insns.len() - 1], Insn::Method(op::INVOKEVIRTUAL, _, _, unboxed, _)
                if *unboxed == format!("(){pushed}"))
        {
            code.insns.truncate(code.insns.len() - 2);
            pushed = OBJECT_DESCRIPTOR.to_owned();
        }
        // The store of an element marks no line, so the line an inline call's expansion repeats at its
        // end is not written (`listOfNotNull(.., x.takeIf { })`).
        if matches!(value, Expr::Call { function, .. } if function.flags.inline)
            && !code.has_insn_since_last_line()
            && let [.., (_, before), (_, last)] = code.lines.as_slice()
            && before == last
        {
            code.lines.pop();
        }
        // A primitive stored in an array of references is boxed first; a value class by its `box-impl`
        // (`listOf(u, 5u)` of `UInt`s).
        if element_descriptor.starts_with('L') && !pushed.starts_with('L') {
            box_for(code, &pushed, &value.ty());
        }
        code.op(store);
    }
    if vararg_line != 0 {
        code.line(vararg_line);
    }
    code.load(&array, slot);
    Ok(())
}

/// The array of a `vararg` with spread arguments (`*array`). A single spread is a copy of the array
/// (`Arrays.copyOf`); other arguments go through a `SpreadBuilder`, which adds each value and each
/// spread array, and then makes the array (`toArray`). Reference elements only.
fn spread_array<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    elements: &[&(bool, Expr<'a>)],
    element_descriptor: &str,
    array: &str,
) -> Result<(), String> {
    // A primitive element (`I`, `J`, ...) has a `kotlin/jvm/internal/<Type>SpreadBuilder` and a primitive array.
    let primitive = element_descriptor.len() == 1;
    if !primitive && !element_descriptor.starts_with('L') {
        return Err("a spread of an array of arrays is not lowered yet".to_owned());
    }
    if let [(true, value)] = elements {
        // An array made by `arrayOf(...)` is fresh, so it is passed as it is.
        if matches!(value, Expr::Call { function, .. } if function.name == "arrayOf") {
            expression(code, facades, value)?;
            return Ok(());
        }
        // The array is pushed twice, for its length, as kotlinc pushes it. A computed array is first
        // stored in a local, which is then pushed.
        if matches!(value, Expr::GetLocal { .. }) {
            expression(code, facades, value)?;
            expression(code, facades, value)?;
        } else {
            // The local of the spread array is numbered before the value's own locals (derived from kotlinc
            // output: `count(*list.map { }.toTypedArray())` keeps slot 1 for the array).
            let slot = code.temporary(array);
            code.initializer_value =
                matches!(value, Expr::Call { function, .. } if function.flags.inline);
            let pushed = expression(code, facades, value);
            code.initializer_value = false;
            let pushed = pushed?;
            code.store(&pushed, slot);
            code.load(&pushed, slot);
            code.load(&pushed, slot);
        }
        code.op(op::ARRAYLENGTH);
        // A primitive array is copied by its own `copyOf` (`([II)[I`), which returns its type, so it has no `checkcast`.
        // Derived from kotlinc 2.4.21 output (`total(*a)`, `a: IntArray`), upstream path not read.
        if primitive {
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "java/util/Arrays".to_owned(),
                "copyOf".to_owned(),
                format!("([{element_descriptor}I){array}"),
                false,
            ));
            return Ok(());
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/util/Arrays".to_owned(),
            "copyOf".to_owned(),
            "([Ljava/lang/Object;I)[Ljava/lang/Object;".to_owned(),
            false,
        ));
        code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
        return Ok(());
    }
    if primitive {
        return primitive_spread_builder(code, facades, elements, element_descriptor, array);
    }
    const BUILDER: &str = "kotlin/jvm/internal/SpreadBuilder";
    let builder = format!("L{BUILDER};");
    let slot = code.temporary(&builder);
    code.insn(Insn::Type(op::NEW, BUILDER.to_owned()));
    code.op(op::DUP);
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        BUILDER.to_owned(),
        "<init>".to_owned(),
        "(I)V".to_owned(),
        false,
    ));
    code.store(&builder, slot);
    for (spread, value) in elements {
        code.load(&builder, slot);
        expression(code, facades, value)?;
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            BUILDER.to_owned(),
            if *spread { "addSpread" } else { "add" }.to_owned(),
            "(Ljava/lang/Object;)V".to_owned(),
            false,
        ));
    }
    code.load(&builder, slot);
    code.load(&builder, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        BUILDER.to_owned(),
        "size".to_owned(),
        "()I".to_owned(),
        false,
    ));
    let element_name = element_descriptor[1..element_descriptor.len() - 1].to_owned();
    code.insn(Insn::Type(op::ANEWARRAY, element_name));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        BUILDER.to_owned(),
        "toArray".to_owned(),
        "([Ljava/lang/Object;)[Ljava/lang/Object;".to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, array.to_owned()));
    Ok(())
}

/// A `vararg` of a primitive with spread arguments and other values (`total(1, *a, 2)`): a
/// `kotlin/jvm/internal/<Type>SpreadBuilder` adds each value (`add`) and each spread array
/// (`addSpread`), then makes the array (`toArray`). Unlike the reference builder, it is not loaded
/// for a size and makes no `anewarray` or `checkcast`. Derived from kotlinc 2.4.21 output
/// (`IntSpreadBuilder`, `LongSpreadBuilder`, `CharSpreadBuilder`); upstream path not read.
fn primitive_spread_builder<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    elements: &[&(bool, Expr<'a>)],
    element_descriptor: &str,
    array: &str,
) -> Result<(), String> {
    let name = match element_descriptor {
        "I" => "Int",
        "J" => "Long",
        "C" => "Char",
        "Z" => "Boolean",
        "B" => "Byte",
        "S" => "Short",
        "D" => "Double",
        _ => "Float",
    };
    let builder = format!("kotlin/jvm/internal/{name}SpreadBuilder");
    let descriptor = format!("L{builder};");
    let slot = code.temporary(&descriptor);
    code.insn(Insn::Type(op::NEW, builder.clone()));
    code.op(op::DUP);
    code.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        builder.clone(),
        "<init>".to_owned(),
        "(I)V".to_owned(),
        false,
    ));
    code.store(&descriptor, slot);
    for (spread, value) in elements {
        code.load(&descriptor, slot);
        expression(code, facades, value)?;
        let (method, wanted) = if *spread {
            ("addSpread", OBJECT_DESCRIPTOR.to_owned())
        } else {
            ("add", element_descriptor.to_owned())
        };
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            builder.clone(),
            method.to_owned(),
            format!("({wanted})V"),
            false,
        ));
    }
    code.load(&descriptor, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        builder,
        "toArray".to_owned(),
        format!("(){array}"),
        false,
    ));
    Ok(())
}

/// Whether a call starts with an empty `vararg` array. Such a call's code begins with the array,
/// which emits no line of its own, so kotlinc sets the call's line at the call instead.
fn starts_with_empty_vararg<'a>(args: &[Argument<'a>]) -> bool {
    matches!(args.first(), Some(Argument::Vararg(elements, _)) if elements.is_empty())
}

/// A `T::class` value (a `KClass` through `Reflection.getOrCreateKotlinClass`, not `T::class.java`).
/// It marks no line at its start: its line is marked after the value, at the instruction that
/// takes it (the `return`'s `areturn`, the local's store), as kotlinc has it.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitClassReference
pub(crate) fn is_unbound_class(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::ClassLiteral { bound: None, .. })
}

/// A `return` of a `T::class` value: its line is left to the `return` (see `is_unbound_class`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitReturn
fn is_unbound_class_return(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Return { value: Some(value), .. } if is_unbound_class(value))
}

/// Whether an expression is a call that starts with an empty `vararg` argument.
fn is_empty_vararg_call<'a>(expr: &Expr<'a>) -> bool {
    matches!(expr, Expr::Call { args, .. } if starts_with_empty_vararg(args))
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

impl PlatformCheck {
    pub(crate) fn begin(code: &mut Code<'_>) -> Self {
        PlatformCheck {
            slot: code.temporary(OBJECT_DESCRIPTOR),
            outer: code.type_op_line.take(),
            inner: None,
        }
    }

    /// Called once the value is computed: restores the enclosing type operator's line.
    pub(crate) fn end(mut self, code: &mut Code<'_>) -> Self {
        self.inner = std::mem::replace(&mut code.type_op_line, self.outer);
        self
    }

    /// Writes the check of the value on the stack; returns whether the temporary was kept.
    pub(crate) fn emit(&self, code: &mut Code<'_>, text: String) -> bool {
        let kept = self.inner.filter(|line| code.last_line() != Some(*line));
        if let Some(line) = kept {
            code.insn(Insn::Var(op::ASTORE, i32::from(self.slot)));
            code.raw_line(line);
            code.insn(Insn::Var(op::ALOAD, i32::from(self.slot)));
        } else {
            code.op(op::DUP);
        }
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        if kept.is_some() {
            code.insn(Insn::Var(op::ALOAD, i32::from(self.slot)));
        }
        kept.is_some()
    }
}

const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";
/// The marker that a synthetic constructor with defaults takes last.
const MARKER_DESCRIPTOR: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";
const UNIT_OBJECT: &str = "Lkotlin/Unit;";

/// The value of a parameter's default: a primitive default of a reference parameter (`Int? = 0`) is
/// boxed, as kotlinc boxes it.
pub fn default_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    default: &Expr<'a>,
    parameter_descriptor: &str,
    non_null: bool,
) -> Result<String, String> {
    let pushed = expression(code, facades, default)?;
    // The store of a default value marks no line: the line an expansion wrote after it is kotlinc's
    // next mark, which the `$default` method's call writes (derived from kotlinc output: `f$default`
    // has its line at the call after `listOf()`'s store, a constructor's none).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    if std::mem::take(&mut code.line_after_expansion)
        && let Some(last) = code.last_line()
    {
        code.drop_line_at_end(last);
        code.line_reset_at = Some(code.line_count());
    }
    // A platform value (of a Java method or field) given to a non-null parameter is checked, as kotlinc
    // does, under the text of the call.
    if non_null
        && pushed.starts_with('L')
        && let Some(text) = platform_text(default)
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    if !pushed.starts_with('L') && parameter_descriptor.starts_with('L') {
        return Ok(crate::lambda::box_value(code, &pushed));
    }
    Ok(pushed)
}

pub fn placeholder<'a>(code: &mut Code<'a>, descriptor: &str) -> Result<(), String> {
    match descriptor {
        "I" | "Z" | "C" => code.push_int(0),
        "J" => code.op(op::LCONST_0),
        "D" => code.op(op::DCONST_0),
        "F" => code.op(op::FCONST_0),
        d if d.starts_with('L') || d.starts_with('[') => code.op(op::ACONST_NULL),
        other => {
            return Err(format!(
                "a default argument of type {other} is not lowered yet"
            ));
        }
    }
    Ok(())
}

/// Rejects a default argument where the call does not pass a mask (members, constructors, Java).
fn no_defaults(mask: u32, name: &str) -> Result<(), String> {
    if mask == 0 {
        Ok(())
    } else {
        Err(format!(
            "{name}: default arguments are not lowered here yet"
        ))
    }
}

pub fn checkcast_parameter<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: &str,
    parameter: &Type,
) -> Result<(), String> {
    if matches!(
        value,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) {
        return Ok(());
    }
    let target = descriptor(parameter)?;
    let Some(internal) = target
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
    else {
        return Ok(());
    };
    // The cast of an inline expansion's erased value, which is the last instruction.
    let erased_cast = code.erased_value_cast.take().is_some_and(|at| {
        code.insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            == Some(at)
    });
    if internal == "java/lang/Object" {
        if is_function_invoke(value) || erased_cast {
            code.drop_checkcast();
        }
        return Ok(());
    }
    if target == pushed || !pushed.starts_with('L') {
        return Ok(());
    }
    // A function value's `invoke` already emitted a `checkcast` from `Object` to its return class
    // (`Response`); when immediately cast again to a supertype parameter (`HttpMessage`), replace
    // that cast rather than stacking two `checkcast`s. So is the cast of an erased expansion value
    // (`apply { }` of a class `this` returned as a supertype).
    if is_function_invoke(value) || erased_cast {
        code.drop_checkcast();
    }
    code.insn(Insn::Type(op::CHECKCAST, internal.to_owned()));
    Ok(())
}

pub(crate) fn is_function_invoke(value: &Expr<'_>) -> bool {
    matches!(
        value,
        Expr::Call { function, dispatch: Some(_), .. }
            if function.name == "invoke"
                && matches!(&function.owner, Owner::Class(class)
                    if class.package == "kotlin" && class.relative.starts_with("Function"))
    )
}

/// `new C(args)`: the object is created, duplicated under the arguments, and its constructor called.
/// kotlinc's redundant boxing elimination in its simplest case: a primitive boxed and at once
/// unboxed (`Character.valueOf(C); checkcast Character; charValue()`, a primitive given to an
/// inlined lambda through `Function1.invoke`'s `Object`) stays the primitive.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
/// A `checkcast` of the `null` that is just pushed is dropped: a cast of a known null is a no-op, and
/// kotlinc's cleanup removes it (`ifEmpty { null }` of an inlined body has no cast after its `null`).
fn remove_null_casts(insns: Vec<Insn>) -> Vec<Insn> {
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    for insn in insns {
        if matches!(insn, Insn::Type(op::CHECKCAST, _))
            && matches!(
                out.iter().rev().find(|i| !matches!(i, Insn::Label(_))),
                Some(Insn::Op(op::ACONST_NULL))
            )
            && out
                .last()
                .is_some_and(|i| matches!(i, Insn::Op(op::ACONST_NULL)))
        {
            continue;
        }
        out.push(insn);
    }
    out
}

/// kotlinc's redundant boxing elimination of a boxed local: a primitive boxed and stored into a
/// temporary (`Integer.valueOf; astore n`, the receiver of an inlined `also`) whose every load is
/// unboxed at once (`aload n; checkcast Number; intValue`) or used as the primitive (`aload n;
/// ireturn`) keeps the primitive in the local. A two-slot value takes one more slot: the locals
/// after it move up by one.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:transform
/// Moves the slots above each wide (`J`/`D`) result slot up by one. kotlinc stores the primitive result
/// of an inlined generic body boxed in a one-slot local, and `RedundantBoxingMethodTransformer` unboxes
/// it to a wide local: `buildVariablesRemapping` adds the width to every index above the box's
/// variable, across the whole method, so the locals allocated before the expansion move too (`forEach`
/// before a `use { ..toLong() }` gets a hole). Measured on kotlinc output: `use { it.available().toLong() }`
/// keeps `$i$a` and the handler's temporary one slot higher. The instructions, the table and the lambda regions'
/// bases (`renumber_lambda_bodies`) are renumbered in the same space.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/RedundantBoxingMethodTransformer.kt:buildVariablesRemapping
fn wide_box_shift(boxes: &[u16]) -> impl Fn(i32) -> i32 {
    let mut boxes = boxes.to_vec();
    boxes.sort_unstable();
    boxes.dedup();
    move |slot: i32| {
        slot + boxes
            .iter()
            .filter(|&&box_slot| i32::from(box_slot) < slot)
            .count() as i32
    }
}

fn widen_wide_boxes(
    insns: Vec<Insn>,
    locals: Vec<LocalVariableNode>,
    shift: &impl Fn(i32) -> i32,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let insns = insns
        .into_iter()
        .map(|insn| match insn {
            Insn::Var(opcode, slot) => Insn::Var(opcode, shift(slot)),
            Insn::Iinc(slot, increment) => Insn::Iinc(shift(slot), increment),
            other => other,
        })
        .collect();
    let locals = locals
        .into_iter()
        .map(|mut local| {
            local.index = shift(local.index);
            local
        })
        .collect();
    (insns, locals)
}

fn remove_boxed_locals(
    mut insns: Vec<Insn>,
    mut locals: Vec<LocalVariableNode>,
    parameter_end: u16,
) -> (Vec<Insn>, Vec<LocalVariableNode>) {
    let unbox_name = |primitive: &str| match primitive {
        "I" => Some(("intValue", op::ILOAD, op::ISTORE, op::IRETURN)),
        "J" => Some(("longValue", op::LLOAD, op::LSTORE, op::LRETURN)),
        "D" => Some(("doubleValue", op::DLOAD, op::DSTORE, op::DRETURN)),
        "F" => Some(("floatValue", op::FLOAD, op::FSTORE, op::FRETURN)),
        "C" | "Z" | "S" | "B" => Some(match primitive {
            "C" => "charValue",
            "Z" => "booleanValue",
            "S" => "shortValue",
            _ => "byteValue",
        })
        .map(|name| (name, op::ILOAD, op::ISTORE, op::IRETURN)),
        _ => None,
    };
    let mut index = 0;
    while index + 1 < insns.len() {
        let Insn::Method(op::INVOKESTATIC, wrapper, name, descriptor, false) = &insns[index] else {
            index += 1;
            continue;
        };
        let Some(Insn::Var(op::ASTORE, slot)) = insns.get(index + 1) else {
            index += 1;
            continue;
        };
        let slot = *slot;
        if name != "valueOf"
            || descriptor.len() <= 3
            || !descriptor[2..].starts_with(')')
            || (slot as u16) < parameter_end
        {
            index += 1;
            continue;
        }
        let primitive = descriptor[1..2].to_owned();
        let wrapper = wrapper.clone();
        let Some((unbox, load, store, ret)) = unbox_name(&primitive) else {
            index += 1;
            continue;
        };
        // The box's live range: from its store to the next reference store of the slot, which starts
        // another value that the slot's earlier or later loads do not read (a reused slot).
        let end = insns
            .iter()
            .enumerate()
            .skip(index + 2)
            .find(|(_, insn)| matches!(insn, Insn::Var(op::ASTORE, s) if *s == slot))
            .map_or(insns.len(), |(at, _)| at);
        // A local of the slot that is live over the box (its range covers the box's store) is another
        // value of the slot: the box stays. A local that ends before the box, or starts after the
        // window, is not.
        let label_at: HashMap<usize, usize> = insns
            .iter()
            .enumerate()
            .filter_map(|(at, insn)| match insn {
                Insn::Label(label) => Some((*label, at)),
                _ => None,
            })
            .collect();
        if locals.iter().any(|local| {
            local.index == slot
                && label_at.get(&local.start).is_none_or(|start| *start < end)
                && label_at.get(&local.end).is_none_or(|stop| *stop > index)
        }) {
            index += 1;
            continue;
        }
        // Each load and how many instructions after it its unboxing takes.
        let mut loads: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut ok = true;
        for (at, insn) in insns.iter().enumerate().take(end).skip(index + 1) {
            match insn {
                Insn::Var(op::ASTORE, s) if *s == slot && at == index + 1 => {}
                Insn::Var(op::ALOAD, s) if *s == slot => {
                    let next = at + 1;
                    match insns.get(next) {
                        Some(Insn::Type(op::CHECKCAST, class))
                            if (*class == wrapper || class == "java/lang/Number")
                                && matches!(insns.get(next + 1), Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                                    if (*owner == wrapper || owner == "java/lang/Number")
                                        && method == unbox
                                        && *unboxed == format!("(){primitive}")) =>
                        {
                            loads.push((at, vec![next, next + 1]));
                        }
                        Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _))
                            if (*owner == wrapper || owner == "java/lang/Number")
                                && method == unbox
                                && *unboxed == format!("(){primitive}") =>
                        {
                            loads.push((at, vec![next]));
                        }
                        _ => match insns[next..]
                            .iter()
                            .find(|insn| !matches!(insn, Insn::Label(_)))
                        {
                            Some(Insn::Op(code)) if *code == ret => loads.push((at, Vec::new())),
                            Some(Insn::Var(code, _)) if *code == store => {
                                loads.push((at, Vec::new()));
                            }
                            _ => ok = false,
                        },
                    }
                }
                // The primitive store and load of the unboxed value (`also`'s result, `iload 0; istore 0`)
                // are accesses of the slot once it holds the primitive.
                Insn::Var(code, s) if *s == slot && (*code == store || *code == load) => {}
                Insn::Var(_, s) | Insn::Iinc(s, _) if *s == slot => ok = false,
                _ => {}
            }
            if !ok {
                break;
            }
        }
        if !ok || loads.is_empty() {
            index += 1;
            continue;
        }
        let wide = matches!(primitive.as_str(), "J" | "D");
        let mut remove: HashSet<usize> = HashSet::new();
        remove.insert(index);
        insns[index + 1] = Insn::Var(store, slot);
        for (at, unboxing) in loads {
            insns[at] = Insn::Var(load, slot);
            remove.extend(unboxing);
        }
        if wide {
            for (at, insn) in insns.iter_mut().enumerate() {
                if at == index + 1 {
                    continue;
                }
                match insn {
                    Insn::Var(_, s) | Insn::Iinc(s, _) if *s > slot => *s += 1,
                    _ => {}
                }
            }
            for local in &mut locals {
                if local.index > slot {
                    local.index += 1;
                }
            }
        }
        let mut position = 0;
        insns.retain(|_| {
            position += 1;
            !remove.contains(&(position - 1))
        });
    }
    (insns, locals)
}

fn remove_box_unbox(insns: Vec<Insn>) -> Vec<Insn> {
    let unbox_name = |primitive: &str| match primitive {
        "I" => Some("intValue"),
        "J" => Some("longValue"),
        "D" => Some("doubleValue"),
        "F" => Some("floatValue"),
        "C" => Some("charValue"),
        "Z" => Some("booleanValue"),
        "S" => Some("shortValue"),
        "B" => Some("byteValue"),
        _ => None,
    };
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let Insn::Method(op::INVOKESTATIC, wrapper, name, descriptor, false) = &insns[index]
            && name == "valueOf"
            && descriptor.len() > 3
            && descriptor.starts_with('(')
            && descriptor[2..].starts_with(')')
            && let Some(unbox) = unbox_name(&descriptor[1..2])
        {
            let primitive = &descriptor[1..2];
            let mut next = index + 1;
            if matches!(insns.get(next), Some(Insn::Type(op::CHECKCAST, class)) if class == wrapper || class == "java/lang/Number")
            {
                next += 1;
            }
            if let Some(Insn::Method(op::INVOKEVIRTUAL, owner, method, unboxed, _)) =
                insns.get(next)
                && (owner == wrapper || owner == "java/lang/Number")
                && method == unbox
                && *unboxed == format!("(){primitive}")
            {
                index = next + 1;
                continue;
            }
        }
        out.push(insns[index].clone());
        index += 1;
    }
    out
}

/// kotlinc's rewrite of a value loaded for a null check and loaded again right after it: `aload v;
/// ifnonnull L; .. L: aload v` keeps the value on the stack (`aload v; dup; ifnonnull L; pop; ..
/// L:`), with a `swap` when one load (`aload x`, or a one-slot `getstatic`) comes first; `aload v;
/// ifnull L; aload v` likewise, with the `pop` at `L` when every jump to `L` is such a check.
/// Applies to any local (`if (v == null) a else f(v)` of a parameter), not only temporaries.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyKnownSafeCallPatterns
fn simplify_known_safe_call_patterns(
    insns: Vec<Insn>,
    lines: &[(usize, u32)],
    handlers: &[TryCatchNode],
) -> Vec<Insn> {
    let line_labels: HashSet<usize> = lines.iter().map(|(label, _)| *label).collect();
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    // The next instruction after `index` that is not a label, unless a label in between has a line
    // (in kotlinc's list a line number node sits there, and the pattern does not match).
    let next_real = |index: usize| -> Option<usize> {
        let mut at = index + 1;
        while let Some(insn) = insns.get(at) {
            match insn {
                Insn::Label(label) if line_labels.contains(label) => return None,
                Insn::Label(_) => at += 1,
                _ => return Some(at),
            }
        }
        None
    };
    // The labels at the position of `label` (only labels between them).
    let group = |label: usize| -> Vec<usize> {
        let Some(&at) = position.get(&label) else {
            return Vec::new();
        };
        let mut start = at;
        while start > 0 && matches!(insns[start - 1], Insn::Label(_)) {
            start -= 1;
        }
        let mut end = at;
        while matches!(insns.get(end + 1), Some(Insn::Label(_))) {
            end += 1;
        }
        insns[start..=end]
            .iter()
            .filter_map(|insn| match insn {
                Insn::Label(label) => Some(*label),
                _ => None,
            })
            .collect()
    };
    // The jumps into a position, and whether the code before it falls through into it.
    let predecessors = |labels: &[usize]| -> (Vec<usize>, bool) {
        let mut jumps = Vec::new();
        let mut other = false;
        for (index, insn) in insns.iter().enumerate() {
            match insn {
                Insn::Jump(_, target) if labels.contains(target) => jumps.push(index),
                Insn::TableSwitch {
                    default,
                    labels: targets,
                    ..
                }
                | Insn::LookupSwitch {
                    default,
                    labels: targets,
                    ..
                } if labels.contains(default) || targets.iter().any(|t| labels.contains(t)) => {
                    other = true;
                }
                _ => {}
            }
        }
        if handlers.iter().any(|h| labels.contains(&h.handler)) {
            other = true;
        }
        let first = labels
            .first()
            .and_then(|label| position.get(label))
            .copied()
            .unwrap_or(0);
        let falls = insns[..first]
            .iter()
            .rev()
            .find(|insn| !matches!(insn, Insn::Label(_)))
            .is_some_and(|insn| {
                !matches!(
                    insn,
                    Insn::Jump(op::GOTO, _)
                        | Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW)
                        | Insn::TableSwitch { .. }
                        | Insn::LookupSwitch { .. }
                )
            });
        (jumps, other || falls)
    };
    let is_aload = |index: usize, slot: i32| matches!(insns.get(index), Some(Insn::Var(op::ALOAD, s)) if *s == slot);
    let one_slot_static = |index: usize| matches!(insns.get(index), Some(Insn::Field(op::GETSTATIC, _, _, desc)) if desc != "J" && desc != "D");
    let mut removed: HashSet<usize> = HashSet::new();
    let mut before: HashMap<usize, Vec<Insn>> = HashMap::new();
    let mut after: HashMap<usize, Vec<Insn>> = HashMap::new();
    let mut done_labels: HashSet<usize> = HashSet::new();
    for index in 0..insns.len() {
        let Insn::Var(op::ALOAD, slot) = insns[index] else {
            continue;
        };
        if removed.contains(&index) {
            continue;
        }
        let Some(jump) = next_real(index) else {
            continue;
        };
        match insns[jump] {
            Insn::Jump(op::IFNONNULL, target) => {
                if before.contains_key(&jump) {
                    continue;
                }
                let labels = group(target);
                let (jumps, other) = predecessors(&labels);
                if other || jumps != [jump] {
                    continue;
                }
                // The instruction right after the target label (no line number in between).
                let Some(&at) = position.get(&target) else {
                    continue;
                };
                if line_labels.contains(&target) {
                    continue;
                }
                let Some(first) = next_real(at) else { continue };
                if is_aload(first, slot) {
                    before.entry(jump).or_default().push(Insn::Op(op::DUP));
                    after.entry(jump).or_default().push(Insn::Op(op::POP));
                    removed.insert(first);
                } else if matches!(insns[first], Insn::Var(op::ALOAD, _)) || one_slot_static(first)
                {
                    let Some(second) = next_real(first) else {
                        continue;
                    };
                    if !is_aload(second, slot) {
                        continue;
                    }
                    before.entry(jump).or_default().push(Insn::Op(op::DUP));
                    after.entry(jump).or_default().push(Insn::Op(op::POP));
                    after.entry(first).or_default().push(Insn::Op(op::SWAP));
                    removed.insert(second);
                }
            }
            Insn::Jump(op::IFNULL, target) => {
                if done_labels.contains(&target) {
                    continue;
                }
                let labels = group(target);
                let (jumps, other) = predecessors(&labels);
                if other || jumps.is_empty() {
                    continue;
                }
                // Each jump is `aload v; ifnull L` followed by a load of `v` (after one other load).
                let mut parts: Vec<(usize, Option<usize>, usize)> = Vec::new();
                for &part in &jumps {
                    let Insn::Jump(op::IFNULL, _) = insns[part] else {
                        break;
                    };
                    let Some(load) = insns[..part]
                        .iter()
                        .rposition(|insn| !matches!(insn, Insn::Label(_)))
                    else {
                        break;
                    };
                    let Insn::Var(op::ALOAD, v) = insns[load] else {
                        break;
                    };
                    if next_real(load) != Some(part) {
                        break;
                    }
                    let Some(first) = next_real(part) else { break };
                    // derived from kotlinc output: a reload that is returned (`if (v != null) return v`) keeps its load.
                    if is_aload(first, v)
                        && !matches!(
                            next_real(first).and_then(|n| insns.get(n)),
                            Some(Insn::Op(op::ARETURN))
                        )
                    {
                        parts.push((part, None, first));
                    } else if matches!(insns[first], Insn::Var(op::ALOAD, _))
                        || one_slot_static(first)
                    {
                        let Some(second) = next_real(first) else {
                            break;
                        };
                        if !is_aload(second, v) {
                            break;
                        }
                        parts.push((part, Some(first), second));
                    } else {
                        break;
                    }
                }
                if parts.len() != jumps.len() {
                    continue;
                }
                for (part, swap_after, load) in parts {
                    before.entry(part).or_default().push(Insn::Op(op::DUP));
                    removed.insert(load);
                    if let Some(first) = swap_after {
                        after.entry(first).or_default().push(Insn::Op(op::SWAP));
                    }
                }
                // The `pop` goes after the labels at the target, so a line that starts there is the
                // `pop`'s (derived from kotlinc output: `ServerFilters$ValidateRequestTracingHeaders`,
                // `else -> next(..)` has its line at the `pop`).
                let Some(at) = labels
                    .iter()
                    .filter_map(|label| position.get(label))
                    .max()
                    .copied()
                else {
                    continue;
                };
                after.entry(at).or_default().push(Insn::Op(op::POP));
                done_labels.insert(target);
            }
            _ => {}
        }
    }
    if removed.is_empty() && before.is_empty() {
        return insns;
    }
    let mut out = Vec::with_capacity(insns.len() + 4);
    for (index, insn) in insns.into_iter().enumerate() {
        if let Some(inserted) = before.remove(&index) {
            out.extend(inserted);
        }
        if !removed.contains(&index) {
            out.push(insn);
        }
        if let Some(inserted) = after.remove(&index) {
            out.extend(inserted);
        }
    }
    out
}

/// kotlinc's removal of redundant `goto`s: a `goto` to a label right after it (only labels and `nop`s
/// between) becomes a `nop`, and a jump to a label followed by a `goto` jumps to that `goto`'s
/// target. A line entry stops both, as kotlinc keeps jumps over line numbers.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantGotoMethodTransformer.kt:transform
fn remove_redundant_gotos(mut insns: Vec<Insn>, lines: &[(usize, u32)]) -> Vec<Insn> {
    let line_labels: HashSet<usize> = lines.iter().map(|(label, _)| *label).collect();
    let mut removed: Vec<usize> = Vec::new();
    let mut current: HashSet<usize> = HashSet::new();
    let mut replace: HashMap<usize, usize> = HashMap::new();
    let mut pending: Option<usize> = None;
    for index in (0..insns.len()).rev() {
        match &insns[index] {
            Insn::Label(label) => {
                // The line number node follows its label: walking backwards it comes first.
                if line_labels.contains(label) {
                    current.clear();
                    pending = None;
                }
                current.insert(*label);
                if let Some(goto) = pending {
                    replace.insert(*label, goto);
                }
            }
            Insn::Jump(op::GOTO, target) => {
                pending = Some(index);
                if current.contains(target) {
                    removed.push(index);
                } else {
                    current.clear();
                }
            }
            Insn::Op(op::NOP | OPTIONAL_NOP) => {}
            _ => {
                current.clear();
                pending = None;
            }
        }
    }
    if !replace.is_empty() {
        let targets: HashMap<usize, usize> = replace
            .iter()
            .filter_map(|(label, goto)| match insns[*goto] {
                Insn::Jump(_, target) => Some((*label, target)),
                _ => None,
            })
            .collect();
        for insn in &mut insns {
            if let Insn::Jump(_, target) = insn {
                let mut seen: Vec<usize> = Vec::new();
                let mut last = *target;
                let mut cycle = false;
                while let Some(next) = targets.get(&last) {
                    if seen.contains(next) {
                        cycle = true;
                        break;
                    }
                    seen.push(*next);
                    last = *next;
                }
                if !cycle {
                    *target = last;
                }
            }
        }
    }
    for index in removed {
        insns[index] = Insn::Op(OPTIONAL_NOP);
    }
    insns
}

/// kotlinc's dead code elimination: instructions not reachable from the entry (nor from the handler of
/// a range with reachable code) go, with the line entries whose run has only dead instructions, and
/// the handlers left with empty ranges. Labels stay, as locals and lines refer to them.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/DeadCodeEliminationMethodTransformer.kt:transform
fn eliminate_dead_code(
    insns: Vec<Insn>,
    lines: Vec<(usize, u32)>,
    handlers: Vec<TryCatchNode>,
) -> (Vec<Insn>, Vec<(usize, u32)>, Vec<TryCatchNode>) {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    let at = |label: &usize| position.get(label).copied();
    let mut live = vec![false; insns.len()];
    let mut work: Vec<usize> = vec![0];
    let mut handler_done = vec![false; handlers.len()];
    loop {
        while let Some(index) = work.pop() {
            if index >= insns.len() || live[index] {
                continue;
            }
            live[index] = true;
            match &insns[index] {
                Insn::Jump(opcode, target) => {
                    if let Some(to) = at(target) {
                        work.push(to);
                    }
                    if *opcode != op::GOTO {
                        work.push(index + 1);
                    }
                }
                Insn::TableSwitch {
                    default, labels, ..
                }
                | Insn::LookupSwitch {
                    default, labels, ..
                } => {
                    work.extend(std::iter::once(default).chain(labels).filter_map(&at));
                }
                Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW) => {}
                _ => work.push(index + 1),
            }
        }
        // A handler is live when its range has a live instruction.
        let mut more = false;
        for (index, handler) in handlers.iter().enumerate() {
            if handler_done[index] {
                continue;
            }
            let (Some(start), Some(end)) = (at(&handler.start), at(&handler.end)) else {
                continue;
            };
            if (start..end).any(|i| live[i] && !matches!(insns[i], Insn::Label(_))) {
                handler_done[index] = true;
                if let Some(to) = at(&handler.handler) {
                    work.push(to);
                    more = true;
                }
            }
        }
        if !more {
            break;
        }
    }
    let dead = |index: usize| !live[index] && !matches!(insns[index], Insn::Label(_));
    if !(0..insns.len()).any(dead) {
        return (insns, lines, handlers);
    }
    // Whether each position is reached: a label is when the code before it falls into it or a live
    // jump or a live handler targets it.
    let mut targets: HashSet<usize> = HashSet::new();
    for (index, insn) in insns.iter().enumerate() {
        if !live[index] {
            continue;
        }
        match insn {
            Insn::Jump(_, target) => {
                targets.insert(*target);
            }
            Insn::TableSwitch {
                default, labels, ..
            }
            | Insn::LookupSwitch {
                default, labels, ..
            } => {
                targets.insert(*default);
                targets.extend(labels.iter().copied());
            }
            _ => {}
        }
    }
    for (index, handler) in handlers.iter().enumerate() {
        if handler_done[index] {
            targets.insert(handler.handler);
        }
    }
    let mut reached = vec![false; insns.len()];
    let mut falls = true;
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Label(label) => {
                falls |= targets.contains(label);
                reached[index] = falls;
            }
            _ => {
                reached[index] = live[index];
                falls = live[index]
                    && !matches!(
                        insn,
                        Insn::Jump(op::GOTO, _)
                            | Insn::Op(op::IRETURN..=op::RETURN | op::ATHROW)
                            | Insn::TableSwitch { .. }
                            | Insn::LookupSwitch { .. }
                    );
            }
        }
    }
    // A line entry is dead when its run (to the next entry of another line) has dead instructions only.
    let mut line_at: HashMap<usize, Vec<u32>> = HashMap::new();
    for (label, line) in &lines {
        if let Some(index) = at(label) {
            line_at.entry(index).or_default().push(*line);
        }
    }
    let line_dead = |label: usize, line: u32| -> bool {
        let Some(start) = at(&label) else {
            return false;
        };
        // A line entry whose own position is not reached (no live instruction falls into it and no
        // live jump targets a label of it) has no frame in kotlinc's analysis, and goes.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/DeadCodeEliminationMethodTransformer.kt:transform
        if !reached[start] {
            return true;
        }
        let mut has_dead = false;
        for index in start + 1..insns.len() {
            if let Some(found) = line_at.get(&index)
                && found.iter().any(|other| *other != line)
            {
                return has_dead;
            }
            match insns[index] {
                Insn::Label(_) => {}
                _ if live[index] => return false,
                _ => has_dead = true,
            }
        }
        true
    };
    let lines: Vec<(usize, u32)> = lines
        .into_iter()
        .filter(|(label, line)| !line_dead(*label, *line))
        .collect();
    let handlers: Vec<TryCatchNode> = handlers
        .into_iter()
        .filter(|handler| {
            let (Some(start), Some(end)) = (at(&handler.start), at(&handler.end)) else {
                return true;
            };
            (start..end).any(|i| live[i] && !matches!(insns[i], Insn::Label(_)))
        })
        .collect();
    let insns = insns
        .into_iter()
        .enumerate()
        .filter(|(index, insn)| live[*index] || matches!(insn, Insn::Label(_)))
        .map(|(_, insn)| insn)
        .collect();
    (insns, lines, handlers)
}

/// The call's line that a branch value's expansion (of a function with a body of its own) wrote at
/// its end marks nothing before the branch's `goto`: kotlinc's next mark is after the jump.
fn drop_branch_call_line(code: &mut Code<'_>, value: &Expr<'_>) {
    if let Expr::Call { function, line, .. } = value
        && function.flags.inline
        && function.flags.body_class.is_some()
    {
        let mapped = code.map_line(*line);
        code.drop_line_at_end(mapped);
    }
}

/// Whether an expression has an inline call with a lambda argument in it (not inside a lambda)
/// whose body is inlined in place (not a library body that hands it to an object, `sortedBy`).
fn has_inline_lambda_call(facades: &Module<'_>, expr: &Expr<'_>) -> bool {
    let arg_has = |args: &[Argument<'_>]| {
        args.iter().any(|argument| match argument {
            Argument::Value(value) => has_inline_lambda_call(facades, value),
            Argument::Vararg(elements, _) => elements
                .iter()
                .any(|(_, e)| has_inline_lambda_call(facades, e)),
            Argument::Default => false,
        })
    };
    match expr {
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            (function.flags.inline
                && args.iter().any(|a| {
                    matches!(
                        a,
                        Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                    )
                })
                && crate::library::invokes_lambdas_in_place(facades, function))
                || dispatch
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
                || extension
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
                || arg_has(args)
        }
        Expr::New { args, .. } => arg_has(args),
        Expr::Elvis { left, right, .. } => {
            has_inline_lambda_call(facades, left) || has_inline_lambda_call(facades, right)
        }
        Expr::TypeOp { operand, .. } | Expr::NotNull { operand, .. } => {
            has_inline_lambda_call(facades, operand)
        }
        Expr::Template { parts, .. } => parts.iter().any(|e| has_inline_lambda_call(facades, e)),
        Expr::GetProperty {
            dispatch,
            extension,
            ..
        } => {
            dispatch
                .as_deref()
                .is_some_and(|e| has_inline_lambda_call(facades, e))
                || extension
                    .as_deref()
                    .is_some_and(|e| has_inline_lambda_call(facades, e))
        }
        _ => false,
    }
}

/// kotlinc's constant condition elimination over the whole method: an int local whose every store
/// is the same constant (a defaulted or literal argument of an inline call, `caseSensitive = true`)
/// is that constant where it is read, so a jump on it is folded and the branch not taken is dead.
/// Only locals after the parameters, never incremented, are tracked (a conservative subset of the
/// constant propagation of kotlinc's interpreter).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/ConstantConditionEliminationMethodTransformer.kt:transform
fn fold_constant_locals(insns: Vec<Insn>, parameter_end: u16) -> Vec<Insn> {
    let mut stored: HashMap<u32, Option<i32>> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Var(op::ISTORE, slot) => {
                let value = index
                    .checked_sub(1)
                    .and_then(|before| crate::library::int_constant(&insns[before]));
                let entry = stored.entry(*slot as u32).or_insert(value);
                if *entry != value {
                    *entry = None;
                }
            }
            Insn::Iinc(slot, _) => {
                stored.insert(*slot as u32, None);
            }
            _ => {}
        }
    }
    let constants: HashMap<u32, i32> = stored
        .into_iter()
        .filter(|(slot, _)| *slot >= u32::from(parameter_end))
        .filter_map(|(slot, value)| value.map(|value| (slot, value)))
        .collect();
    if constants.is_empty() {
        return insns;
    }
    let value = |insn: &Insn| match insn {
        Insn::Var(op::ILOAD, slot) => constants.get(&(*slot as u32)).copied(),
        _ => None,
    };
    // The code left unreachable, with its line entries, goes in `eliminate_dead_code`.
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    for insn in insns {
        if let Insn::Jump(opcode, target) = &insn
            && (op::IFEQ..=op::IFLE).contains(opcode)
            && let Some(a) = out.last().and_then(value)
        {
            let holds = match *opcode {
                op::IFEQ => a == 0,
                op::IFNE => a != 0,
                op::IFLT => a < 0,
                op::IFGE => a >= 0,
                op::IFGT => a > 0,
                _ => a <= 0,
            };
            out.pop();
            if holds {
                out.push(Insn::Jump(op::GOTO, *target));
            }
            continue;
        }
        out.push(insn);
    }
    out
}

/// The pseudo-opcode of an optional `nop` (`Code::optional_nop`); none is left after `finish`.
pub const OPTIONAL_NOP: i32 = -2;

/// Keeps one of two entries of the same line at the same position (only labels between their
/// labels), the later one: an inline call that ends an inlined lambda writes its line once, as
/// kotlinc does (`pattern.toRegex().run { BiDiMapping(..) }` of `StringBiDiMappings.regex`).
fn drop_duplicate_lines(insns: &[Insn], lines: Vec<(usize, u32)>) -> Vec<(usize, u32)> {
    let mut position: HashMap<usize, usize> = HashMap::new();
    for (index, insn) in insns.iter().enumerate() {
        if let Insn::Label(label) = insn {
            position.insert(*label, index);
        }
    }
    let mut kept: Vec<(usize, u32)> = Vec::with_capacity(lines.len());
    for (label, line) in lines {
        if let Some(&(last_label, last_line)) = kept.last()
            && last_line == line
            && let (Some(&from), Some(&to)) = (position.get(&last_label), position.get(&label))
            && from < to
            && insns[from..=to]
                .iter()
                .all(|insn| matches!(insn, Insn::Label(_)))
        {
            kept.pop();
        }
        kept.push((label, line));
    }
    kept
}

/// kotlinc's last jump cleanup: a conditional jump over a `goto` to the label right after the
/// `goto` (`ifne L; goto M; L:`) becomes the negated jump to the `goto`'s target (`ifeq M; L:`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/NegatedJumpsMethodTransformer.kt:transform
fn negate_jumps_over_gotos(insns: Vec<Insn>) -> Vec<Insn> {
    fn negated(opcode: i32) -> Option<i32> {
        Some(match opcode {
            op::IFNULL => op::IFNONNULL,
            op::IFNONNULL => op::IFNULL,
            op::IFEQ => op::IFNE,
            op::IFNE => op::IFEQ,
            op::IFLT => op::IFGE,
            op::IFGE => op::IFLT,
            op::IFLE => op::IFGT,
            op::IFGT => op::IFLE,
            op::IF_ICMPEQ => op::IF_ICMPNE,
            op::IF_ICMPNE => op::IF_ICMPEQ,
            op::IF_ICMPLT => op::IF_ICMPGE,
            op::IF_ICMPGE => op::IF_ICMPLT,
            op::IF_ICMPLE => op::IF_ICMPGT,
            op::IF_ICMPGT => op::IF_ICMPLE,
            op::IF_ACMPEQ => op::IF_ACMPNE,
            op::IF_ACMPNE => op::IF_ACMPEQ,
            _ => return None,
        })
    }
    let mut out: Vec<Insn> = Vec::with_capacity(insns.len());
    let mut index = 0;
    while index < insns.len() {
        if let Insn::Jump(opcode, label) = &insns[index]
            && let Some(negated) = negated(*opcode)
            && let Some(Insn::Jump(op::GOTO, target)) = insns.get(index + 1)
            && matches!(insns.get(index + 2), Some(Insn::Label(next)) if next == label)
        {
            out.push(Insn::Jump(negated, *target));
            index += 2;
            continue;
        }
        out.push(insns[index].clone());
        index += 1;
    }
    out
}

/// kotlinc's cleanup of `nop`s, for the optional ones: a `nop` stays only when it is the first `nop`
/// of a range from a line number to the next line number or local variable boundary that has no
/// other instruction, or the first instruction of an exception handler's range; the others go.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantNopsCleanupMethodTransformer.kt:transform
fn remove_redundant_nops(
    insns: Vec<Insn>,
    lines: &[(usize, u32)],
    locals: &[LocalVariableNode],
    handlers: &[TryCatchNode],
) -> Vec<Insn> {
    if !insns
        .iter()
        .any(|insn| matches!(insn, Insn::Op(OPTIONAL_NOP)))
    {
        return insns;
    }
    let is_nop = |insn: &Insn| matches!(insn, Insn::Op(op::NOP | OPTIONAL_NOP));
    let mut line_count: HashMap<usize, usize> = HashMap::new();
    for (label, _) in lines {
        *line_count.entry(*label).or_default() += 1;
    }
    let boundaries: HashSet<usize> = locals
        .iter()
        .flat_map(|local| [local.start, local.end])
        .collect();
    let mut required: HashSet<usize> = HashSet::new();
    // A range starts at the last line number of a label, and ends at the next special label.
    let mut first_nop: Option<usize> = None;
    let mut in_range = false;
    for (index, insn) in insns.iter().enumerate() {
        match insn {
            Insn::Label(label) => {
                let lines_here = line_count.get(label).copied().unwrap_or(0);
                if boundaries.contains(label) || lines_here > 0 {
                    if in_range && let Some(nop) = first_nop {
                        required.insert(nop);
                    }
                    in_range = false;
                    first_nop = None;
                }
                if lines_here > 0 {
                    in_range = true;
                }
            }
            _ if is_nop(insn) => {
                if in_range && first_nop.is_none() {
                    first_nop = Some(index);
                }
            }
            _ => {
                in_range = false;
                first_nop = None;
            }
        }
    }
    // The first instruction of a handler's range is kept when it is a `nop`.
    for handler in handlers {
        let start = insns
            .iter()
            .position(|insn| matches!(insn, Insn::Label(label) if *label == handler.start));
        if let Some(start) = start
            && let Some(offset) = insns[start..]
                .iter()
                .position(|insn| !matches!(insn, Insn::Label(_)))
            && is_nop(&insns[start + offset])
        {
            required.insert(start + offset);
        }
    }
    insns
        .into_iter()
        .enumerate()
        .filter_map(|(index, insn)| match insn {
            Insn::Op(OPTIONAL_NOP) => required.contains(&index).then_some(Insn::Op(op::NOP)),
            other => Some(other),
        })
        .collect()
}

fn new_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    constructor: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    ty: &Type,
    call_line: u32,
    outer: Option<&Expr<'a>>,
) -> Result<String, String> {
    let Owner::Class(class) = &constructor.owner else {
        return Err("a constructor of a class is expected".to_owned());
    };
    if let Some(underlying) = value_class_underlying(class) {
        // A value class is built by its static `constructor-impl`, which checks the value.
        let [Argument::Value(value)] = args else {
            return Err(format!(
                "{}: a value class takes one value",
                constructor.name
            ));
        };
        let pushed = expression(code, facades, value)?;
        if pushed != underlying {
            return Err(format!(
                "{}: the value of a value class has another type",
                constructor.name
            ));
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.internal_name(),
            "constructor-impl".to_owned(),
            format!("({underlying}){underlying}"),
            false,
        ));
        return Ok(underlying);
    }
    // `Any()` makes a `java/lang/Object`.
    let owner = jvm_name(&class.internal_name());
    let descriptor = function_descriptor(constructor)?;
    let parameters = &descriptor[..descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1];
    // An inner class's constructor takes its outer instance first, after `new; dup` (derived from kotlinc
    // output, fixture `inner15u20`: `new In; dup; new Outer; dup; bipush 4; invokespecial Outer.<init>;
    // invokespecial In.<init>(LOuter;)V`). A constructor of an inner class without its outer instance is
    // not lowered (row 15u20h): the front end gives every inner constructor call its instance.
    let inner_parameters;
    let parameters = match outer {
        Some(_) => {
            inner_parameters = format!("(L{};{}", outer_class_name(class)?, &parameters[1..]);
            inner_parameters.as_str()
        }
        None if facades.is_inner(&class.internal_name()) => {
            return Err(format!(
                "{}: an inner class constructed without its outer instance is not lowered yet (row 15u20h)",
                constructor.name
            ));
        }
        None => parameters,
    };
    // A static method of the class (a companion property's lambda, lowered in the class) calls its own
    // private constructor directly, with no accessor (derived from kotlinc output: `MimeTypes`'s
    // `standardTypes` lambda calls `<init>(Map)`).
    let same_class = code.this_class.as_deref() == Some(owner.as_str()) || code.owner == owner;
    // A constructor with a value class parameter of a source class is private in the class file, and the class
    // holds its synthetic constructor with the `DefaultConstructorMarker`, so it is called with no accessor.
    let marked = matches!(constructor.origin, Origin::Source { .. })
        && crate::mangle::constructor_marked(constructor.params.iter().map(|param| &param.ty));
    let private_access =
        (constructor.visibility == kt_front::symbols::Visibility::Private || marked) && !same_class;
    // The accessor of a private constructor is requested before the arguments are lowered, as
    // kotlinc's `SyntheticAccessorLowering` creates it before it visits the call's arguments
    // (`MimeTypes(standardTypes.map + overrides)`: the constructor, then `access$getMap$p`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:visitFunctionAccess
    if private_access && !marked {
        facades.request_member_at(
            &owner,
            crate::access::Synthetic::Constructor {
                descriptor: format!("{parameters}V"),
                names: constructor
                    .params
                    .iter()
                    .map(|param| param.name.clone())
                    .collect(),
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
    }
    // A constructor whose argument is an inline call's value takes its arguments first, into
    // temporaries, and makes the object after them (`Mem(ByteArray(n).also { })` stores the array
    // before `new`, as kotlinc does).
    // An argument with an inline call with a lambda anywhere in it (`listOfNotNull(c?.let { })`)
    // does too: kotlinc's `UninitializedStoresProcessor` moves the `new` after the arguments.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/fixStack/UninitializedStoresProcessor.kt:run
    let inline_argument = args.iter().any(
        |argument| matches!(argument, Argument::Value(value) if has_inline_lambda_call(facades, value)),
    );
    if inline_argument
        && !private_access
        && args
            .iter()
            .all(|argument| matches!(argument, Argument::Value(_) | Argument::Default))
    {
        let saved = code.save_slots();
        // The arguments are on the stack, then stored top first, each in the next temporary.
        let mut descriptors = Vec::with_capacity(args.len());
        let mut mask: u32 = 0;
        for (index, argument) in args.iter().enumerate() {
            // An argument on another line marks it where it starts; the constructor's line written at the
            // same place (where kotlinc's moved `new` was) stays.
            if let Argument::Value(value) = argument {
                let start = expr_start_line(value);
                if start != 0 && start != call_line {
                    code.line_keeping(start);
                }
            }
            // An `@InlineOnly` expansion keeps its slots while the arguments are made (kotlinc's temporary
            // of the argument takes the slot after them).
            code.inline_only_argument = true;
            code.keep_expansion_slots = true;
            // Inside an inlined lambda, kotlinc's `new; dup` are still under the arguments when an
            // expansion among them spills the stack (derived from kotlinc output:
            // `BiDiBodyLensSpec.toLens$lambda$0`, `trycatchlet15s5c`).
            let uninitialized = code.uninitialized_below;
            if !code.marker_scope.is_empty() {
                code.uninitialized_below = 2;
            }
            let reset_before = code.line_reset_at;
            let pushed = push_argument(code, facades, constructor, index, argument);
            code.uninitialized_below = uninitialized;
            // An argument read after an expansion marks its line, which kotlinc forgot: the reset is
            // used up (`LensFailure(metas.map(::Invalid), e, ..)`: `e`'s mark, no mark of the call).
            if reset_before.is_some()
                && code.line_reset_at == reset_before
                && matches!(argument, Argument::Value(value) if !matches!(value, Expr::Const { .. }))
            {
                code.line_reset_at = None;
            }
            code.inline_only_argument = false;
            code.keep_expansion_slots = false;
            if pushed? {
                mask |= 1 << index;
            }
            descriptors.push(parameter_descriptor(&constructor.params[index])?);
        }
        // A call with defaults passes the mask and a `null` marker, stored like the arguments.
        if mask != 0 {
            code.push_int(mask as i32);
            code.op(op::ACONST_NULL);
            descriptors.push("I".to_owned());
            descriptors.push("Ljava/lang/Object;".to_owned());
        }
        // The constructor call marks its line after its arguments, at the first store (kotlinc's mark
        // is deduplicated, and reset by an expansion among the arguments).
        // A call with defaults writes no mark here (kotlinc's `LensFailure(.., cause = e)` has none).
        if call_line != 0 && mask == 0 {
            // The line an argument's expansion wrote after it marks nothing: the call's is next.
            if code.line_after_expansion
                && let Some(last) = code.last_line()
            {
                code.drop_line_at_end(last);
            }
            let mapped = code.map_line(call_line);
            code.line_mark(mapped);
        }
        // Their slots come after every other local of the method (`Code::finish`).
        let mut temporaries = vec![(0u16, String::new()); descriptors.len()];
        let mut offset = code.late_end;
        for (index, pdesc) in descriptors.iter().enumerate().rev() {
            let at = code.insn_count();
            code.store(pdesc, 0);
            code.late_sites.push((at, offset));
            temporaries[index] = (offset, pdesc.clone());
            offset += if matches!(pdesc.as_str(), "J" | "D") {
                2
            } else {
                1
            };
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/processUninitializedStores.kt:run
        code.late_end = offset;
        code.insn(Insn::Type(op::NEW, owner.clone()));
        code.op(op::DUP);
        for (offset, pdesc) in &temporaries {
            let at = code.insn_count();
            code.load(pdesc, 0);
            code.late_sites.push((at, *offset));
        }
        let target = if mask == 0 {
            format!("{parameters}V")
        } else {
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &parameters[..parameters.len() - 1]
            )
        };
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            target,
            false,
        ));
        code.free_temporaries(saved);
        return self::descriptor(ty);
    }
    code.insn(Insn::Type(op::NEW, owner.clone()));
    code.op(op::DUP);
    if let Some(outer) = outer {
        expression(code, facades, outer)?;
    }
    let mask = arguments_with_lines(code, facades, constructor, args, call_line, true, false)?;
    if private_access {
        // A private constructor called from another class goes through the constructor that the
        // owner holds for it, which takes the `DefaultConstructorMarker` after the parameters.
        if mask != 0 {
            return Err(format!(
                "{}: a private constructor with default arguments is not lowered yet",
                constructor.name
            ));
        }
        let target = format!("{parameters}V");
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            crate::access::marked_constructor(&target),
            false,
        ));
        return self::descriptor(ty);
    }
    if mask == 0 {
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            format!("{parameters}V"),
            false,
        ));
    } else {
        // A constructor call with defaults passes the mask and a `null` marker to the synthetic
        // constructor that takes a `DefaultConstructorMarker`.
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            owner,
            "<init>".to_owned(),
            format!(
                "{}I{MARKER_DESCRIPTOR})V",
                &parameters[..parameters.len() - 1]
            ),
            false,
        ));
    }
    self::descriptor(ty)
}

/// The outer class of an inner class type, written as the metadata's outer type (`Outer` for `Outer.In`;
/// derived from kotlinc output, fixture `inner15u20`: field 10 of the return type).
pub fn metadata_outer(facades: &Module<'_>, ty: &Type) -> Result<Option<String>, String> {
    match ty {
        Type::Flexible(lower, _) => metadata_outer(facades, lower),
        Type::Class { id, .. } if facades.is_inner(&id.internal_name()) => {
            outer_class_name(id).map(Some)
        }
        _ => Ok(None),
    }
}

/// Whether a type names an inner class anywhere in it, in its type arguments included. The metadata
/// of such a type needs its outer type, which is written for a function's return type only (row 15u20j).
pub fn mentions_inner_class(facades: &Module<'_>, ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, upper) => {
            mentions_inner_class(facades, lower) || mentions_inner_class(facades, upper)
        }
        Type::Class { id, args, .. } => {
            facades.is_inner(&id.internal_name())
                || args.iter().any(|arg| match arg {
                    TypeArg::Type(_, ty) => mentions_inner_class(facades, ty),
                    TypeArg::Star => false,
                })
        }
        _ => false,
    }
}

/// The internal name of the class an inner class is nested in (`Outer` for `Outer$In`), derived from its
/// id (the class's `relative` name without its last segment).
pub(crate) fn outer_class_name(class: &kt_front::names::ClassId) -> Result<String, String> {
    let (outer, _) = class.relative.rsplit_once('.').ok_or_else(|| {
        format!(
            "{}: an inner class is nested in a class",
            class.internal_name()
        )
    })?;
    Ok(kt_front::names::ClassId::new(class.package.clone(), outer).internal_name())
}

/// A member function of a source class, called on its receiver with `invokevirtual`.
/// Whether a class type is an interface, whose members are called with `invokeinterface`.
pub(crate) fn owner_is_interface(facades: &Module<'_>, id: &kt_front::names::ClassId) -> bool {
    facades.is_interface(&id.internal_name())
}

fn call_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    if function.flags.jvm_static && facades.companion_of(owner).is_none() {
        // A `@JvmStatic` member of an object is a static method: the object is not passed.
        return call_static_member(code, facades, function, args, call_line);
    }
    if call_line != 0 && receiver.line() != 0 && receiver.line() != call_line {
        code.line(receiver.line());
    }
    // A smart-cast receiver of a member that its original type declares is called on that type, with
    // no cast (`e.printStackTrace(..)` of a `Throwable` smart-cast to `Exception`).
    let receiver = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if matches!((&function.owner, erased_class(&operand.ty())),
            (Owner::Class(declaring), Some(original))
                if jvm_name(&declaring.internal_name()) == jvm_name(&original.internal_name())
                    && jvm_name(&original.internal_name()) != "java/lang/Object") =>
        {
            operand.as_ref()
        }
        other => other,
    };
    // An implicit `this` receiver has no line of its own: the call's line is written before its load
    // (`rep(t, { }, { })` in an initializer, `line 9` at the `aload_0`; derived from kotlinc output).
    let implicit_receiver = call_line != 0
        && (receiver.line() == 0 || receiver.line() == call_line)
        && matches!(receiver, Expr::This { .. });
    if implicit_receiver {
        code.line(call_line);
    }
    // A receiver that is a constructor call or a call is evaluated under this call's line for the
    // bridge line of an inline lambda class in its arguments (`Spec(.., { }, { })` then `.required(..)`
    // on a later line: the bridge is at `.required`; derived from kotlinc output).
    let saved_receiver_line = code.current_call_line;
    if call_line != 0 && matches!(receiver, Expr::Call { .. } | Expr::New { .. }) {
        code.current_call_line = Some(call_line);
    }
    let pushed = expression(code, facades, receiver);
    code.current_call_line = saved_receiver_line;
    let pushed = pushed?;
    // If a generic call receiver erased to a supertype (`HttpMessage`) of the target receiver
    // class (`Request`), cast it before evaluating arguments and invoking the member.
    // So is a built-in property read through a Java override of its getter
    // (`ConcurrentHashMap.keys`, `keySet()Set` cast to `KeySetView`).
    if (matches!(receiver, Expr::Call { .. }) || is_java_override_value(receiver))
        && pushed.starts_with('L')
        && let Some(id) = erased_class(&receiver.ty())
    {
        let target = jvm_name(&id.internal_name());
        if pushed != format!("L{target};") && target != "java/lang/Object" {
            code.insn(Insn::Type(op::CHECKCAST, target));
        }
    }
    // When calling an inherited `$default` method declared on a supertype (`LensBuilder.required$default`
    // or `PathLensSpec.of$default`) on a subtype receiver (`BiDiLensBuilder` / `BiDiPathLensSpec`),
    // cast the receiver to the declaring supertype before evaluating arguments.
    if args.iter().any(|a| matches!(a, Argument::Default))
        && let Owner::Class(declaring) = &function.owner
        && pushed.starts_with('L')
    {
        let declaring_name = jvm_name(&declaring.internal_name());
        if pushed != format!("L{declaring_name};") && declaring_name != "java/lang/Object" {
            // The line a source expansion writes again after itself is kotlinc's next mark, the
            // first argument's: the cast has none (derived from kotlinc output: `Header.enum<..>()
            // .multi.required("Allow")`).
            let again = match code.last_line() {
                Some(last) if is_source_expansion(facades, receiver) => {
                    let before = code.line_count();
                    code.drop_line_at_end(last);
                    (code.line_count() != before).then_some(last)
                }
                _ => None,
            };
            code.insn(Insn::Type(op::CHECKCAST, declaring_name));
            if let Some(line) = again {
                code.line_forced(line);
            }
        }
    }
    if call_line != 0 && call_line != receiver.line() && !implicit_receiver {
        code.line(call_line);
    }
    code.args_after_inline =
        matches!(receiver, Expr::Call { function, .. } if function.flags.inline);
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    mark_after_inline_receiver(code, receiver, args, call_line);
    // The `invoke` of a class that implements a function type returns the boxed result.
    let boxed_invoke = function.name == "invoke"
        && matches!(&function.owner, Owner::Class(declaring)
            if facades.function_arity(&declaring.internal_name()) == Some(function.params.len()));
    let mut descriptor = if boxed_invoke {
        boxed_function_descriptor(function)?
    } else {
        java_member_descriptor(function)?
    };
    // A `super` call is not virtual; any other call goes to the receiver's static class, as kotlinc
    // names it even for a member inherited from a superclass.
    let (mut opcode, mut owner) = match receiver {
        Expr::Super {
            ty: Type::Class { id, .. },
            ..
        } => (op::INVOKESPECIAL, id.internal_name()),
        other => match erased_class(&other.ty()) {
            Some(id)
                if owner_is_interface(facades, &id)
                    && matches!(&function.owner, Owner::Class(decl) if decl.internal_name() == "kotlin/Any") =>
            {
                (op::INVOKEVIRTUAL, "java/lang/Object".to_owned())
            }
            Some(id) if owner_is_interface(facades, &id) => {
                (op::INVOKEINTERFACE, jvm_name(&id.internal_name()))
            }
            Some(id) => (op::INVOKEVIRTUAL, jvm_name(&id.internal_name())),
            None => (op::INVOKEVIRTUAL, owner.to_owned()),
        },
    };
    // A private member is called directly, with `invokespecial`, from its own class (as kotlinc
    // calls it). From another class it is called through the owner's static accessor, which takes
    // the receiver as its first argument.
    let mut name = method_name(function);
    // A private member with defaults is called through its `$default` method, which is static.
    if function.visibility == kt_front::symbols::Visibility::Private
        && mask == 0
        && let Owner::Class(declaring) = &function.owner
    {
        // An object's static initializer (`<clinit>`, no `this`) is its own class too.
        if code.this_class.as_deref() != Some(declaring.internal_name().as_str())
            && code.owner != declaring.internal_name()
        {
            let mut names = Vec::new();
            if function.receiver.is_some() {
                names.push("$receiver".to_owned());
            }
            names.extend(function.params.iter().map(|p| p.name.clone()));
            facades.request_member_at(
                &declaring.internal_name(),
                crate::access::Synthetic::Call {
                    name: name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            name = crate::access::call_accessor(&name);
            descriptor = format!("(L{};{}", declaring.internal_name(), &descriptor[1..]);
            opcode = op::INVOKESTATIC;
            owner = declaring.internal_name();
        } else {
            opcode = op::INVOKESPECIAL;
            owner = declaring.internal_name();
        }
    }
    // `compareAndExchange` of an atomic is the stdlib's static `AtomicIntrinsicsKt.compareAndExchange`
    // (the JDK method is not used), with the receiver as its first parameter.
    // Kotlin: libraries/stdlib/jvm/src/kotlin/concurrent/internal/AtomicIntrinsics.kt:compareAndExchange
    if mask == 0
        && opcode == op::INVOKEVIRTUAL
        && name == "compareAndExchange"
        && matches!(&function.owner, Owner::Class(declaring) if declaring.internal_name().starts_with("kotlin/concurrent/atomics/"))
    {
        descriptor = format!("(L{owner};{}", &descriptor[1..]);
        opcode = op::INVOKESTATIC;
        owner = "kotlin/concurrent/internal/AtomicIntrinsicsKt".to_owned();
    }
    if mask != 0 {
        if opcode == op::INVOKESPECIAL {
            return Err(format!(
                "{}: a super call with default arguments is not lowered yet",
                function.name
            ));
        }
        // A member with defaults is called through its static `$default` method, which takes the
        // receiver first, the mask and a `null` marker.
        let Owner::Class(declaring) = &function.owner else {
            return Err(format!(
                "{}: a member of a class is expected",
                function.name
            ));
        };
        let close = descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        let return_part = match &function.flags.default_return_type {
            Some(ty) => self::descriptor(ty)?,
            None => descriptor[close + 1..].to_owned(),
        };
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            declaring.internal_name(),
            format!("{}$default", method_name(function)),
            format!(
                "(L{};{}I{OBJECT_DESCRIPTOR}){return_part}",
                declaring.internal_name(),
                &descriptor[1..close]
            ),
            owner_is_interface(facades, declaring),
        ));
        return Ok(return_part);
    }
    code.insn(Insn::Method(
        opcode,
        owner,
        name,
        descriptor.clone(),
        opcode == op::INVOKEINTERFACE,
    ));
    let returned = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if boxed_invoke {
        let wanted = descriptor_of_type(&function.return_type)?;
        if wanted != returned {
            let (wrapper, method) = match wanted.as_str() {
                "I" => ("java/lang/Integer", "intValue"),
                "Z" => ("java/lang/Boolean", "booleanValue"),
                "C" => ("java/lang/Character", "charValue"),
                "J" => ("java/lang/Long", "longValue"),
                "D" => ("java/lang/Double", "doubleValue"),
                "F" => ("java/lang/Float", "floatValue"),
                other => return Err(format!("a boxed result of {other} is not lowered yet")),
            };
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                method.to_owned(),
                format!("(){wanted}"),
                false,
            ));
            return Ok(wanted);
        }
    }
    Ok(returned)
}

/// The descriptor of a function's method when it overrides a generic member of a function type:
/// its result is boxed when it is a primitive (`(String)Ljava/lang/Integer;` for `(String) -> Int`).
pub fn boxed_function_descriptor(function: &FunctionSymbol<'_>) -> Result<String, String> {
    let descriptor = function_descriptor(function)?;
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    Ok(format!(
        "{}{}",
        &descriptor[..=close],
        crate::lambda::boxed(&descriptor[close + 1..])
    ))
}

fn descriptor_of_type(ty: &Type) -> Result<String, String> {
    descriptor(ty)
}

/// A member extension `dispatch.f(extension, args)`: the dispatch receiver, then the extension
/// receiver, then the arguments. A private member is called with `invokespecial`, as kotlinc does.
fn call_member_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    dispatch: &Expr<'a>,
    extension: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let Owner::Class(declaring) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    // A stacked receiver that is a load of a temporary (`aload_2` of a link, stored and tested) is
    // read after the dispatch receiver, as kotlinc's call does (`aload_0; aload_2; invokespecial`),
    // so the load moves past the dispatch instead of a `swap` (derived from kotlinc output,
    // `objext15s5e`).
    let moved_load = if matches!(extension, Expr::GetLocal { id, .. } if *id == STACKED) {
        code.insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
            .and_then(|at| match code.insns[at] {
                Insn::Var(opcode, slot) if (op::ILOAD..=op::ALOAD).contains(&opcode) => {
                    Some((at, opcode, slot))
                }
                _ => None,
            })
    } else {
        None
    };
    // The labels after the load (its call line) stay after it.
    let labels_after = moved_load.map(|(at, _, _)| {
        code.insns.remove(at);
        code.insns.split_off(at)
    });
    expression(code, facades, dispatch)?;
    if let Some((_, opcode, slot)) = moved_load {
        code.insn(Insn::Var(opcode, slot));
        code.insns.extend(labels_after.unwrap_or_default());
    } else if matches!(extension, Expr::GetLocal { id, .. } if *id == STACKED) {
        // A stacked receiver of a safe call is under the dispatch receiver that was just pushed.
        code.op(op::SWAP);
    }
    let receiver_type = function
        .receiver
        .as_ref()
        .ok_or_else(|| format!("{}: an extension member has a receiver type", function.name))?;
    let pushed = expression(code, facades, extension)?;
    check_platform_local(code, extension, receiver_type);
    if pushed != descriptor(receiver_type)? {
        checkcast_parameter(code, extension, &pushed, receiver_type)?;
    }
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let mut descriptor = function_descriptor(function)?;
    let private = function.visibility == kt_front::symbols::Visibility::Private;
    let mut name = method_name(function);
    let (opcode, owner_name, interface) = if private && code.owner != declaring.internal_name() {
        let declaring_name = declaring.internal_name();
        let mut names = Vec::new();
        if function.receiver.is_some() {
            names.push("$receiver".to_owned());
        }
        names.extend(function.params.iter().map(|p| p.name.clone()));
        facades.request_member_at(
            &declaring_name,
            crate::access::Synthetic::Call {
                name: name.clone(),
                descriptor: descriptor.clone(),
                names,
            },
            code.last_line().unwrap_or(u32::MAX),
            code.static_initializer,
        );
        name = crate::access::call_accessor(&name);
        descriptor = format!("(L{declaring_name};{}", &descriptor[1..]);
        (op::INVOKESTATIC, declaring_name, false)
    } else {
        let owner = if private {
            declaring.clone()
        } else {
            receiver_class(dispatch).unwrap_or_else(|| declaring.clone())
        };
        let interface = !private && owner_is_interface(facades, &owner);
        let opcode = if private {
            op::INVOKESPECIAL
        } else if interface {
            op::INVOKEINTERFACE
        } else {
            op::INVOKEVIRTUAL
        };
        (opcode, jvm_name(&owner.internal_name()), interface)
    };
    // A safe access's stacked receiver: the call's line is written at the invoke, after the start
    // line of the chain that the dispatch wrote (`line_at` drops an entry at the same position
    // when the start line differs). Derived from kotlinc output (`memberextline15s5e`: `line 6` at
    // `invokespecial`, after `line 3` at the dispatch).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionAccess
    // Any other call marks its line after its arguments too (`ys\n.norm()`: `line 9` at the invoke).
    if call_line != 0 {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    code.insn(Insn::Method(
        opcode,
        owner_name,
        name,
        descriptor.clone(),
        interface,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

/// A `@JvmStatic` member called as a static method of its class, with the mask and marker of its
/// `$default` method when a parameter is left to its default.
/// A member of a value class called on its value: the member is a static method of the class, named
/// after the function, which takes the underlying value of the receiver, then the parameters, as
/// kotlinc calls it (`Duration.compareTo-LRDsOJo(JJ)I`).
fn call_value_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
) -> Result<String, String> {
    let Owner::Class(class) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    let class_name = class.internal_name();
    let underlying = value_class_underlying(class).ok_or_else(|| {
        format!(
            "{}: the underlying type of the value class is unknown",
            function.name
        )
    })?;
    let pushed = expression(code, facades, receiver)?;
    if pushed.starts_with('L') {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class_name.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
    }
    let mask = arguments(code, facades, function, args)?;
    no_defaults(mask, &function.name)?;
    let mut parameters = String::new();
    for parameter in &function.params {
        parameters.push_str(&parameter_descriptor(parameter)?);
    }
    let returned = descriptor(&function.return_type)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        class_name,
        method_name(function),
        format!("({underlying}{parameters}){returned}"),
        false,
    ));
    Ok(returned)
}

fn call_static_member<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let Owner::Class(declaring) = &function.owner else {
        return Err(format!(
            "{}: a member of a class is expected",
            function.name
        ));
    };
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    // After an inline argument's expansion the last line is reset, and a static call writes its line
    // again even when it equals the last one (derived from kotlinc output: `Objects.requireNonNull(
    // s.replaceFirstChar { it })` has `line 4` at its `invokestatic`, probe `tests/pending/s15s4c`).
    if call_line != 0
        && args.iter().any(|argument| {
            matches!(argument, Argument::Value(Expr::Call { function, .. }) if function.flags.inline)
        })
        && code.line_reset_at == Some(code.line_count())
    {
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    // A Java member is called with the descriptor of its class file (`Integer.valueOf:(I)Ljava/lang/Integer;`),
    // not the one its Kotlin types map to: a `java.lang.Integer` result is the platform type `Int!`.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapReturnType
    let descriptor = java_member_descriptor(function)?;
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    let return_part = &descriptor[close + 1..];
    let owner = declaring.internal_name();
    if mask == 0 {
        // A static method of a Java interface is an `InterfaceMethod` (`Comparator.comparing`, `Stream.of`).
        let interface = owner_is_interface(facades, declaring);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            method_name(function),
            descriptor.clone(),
            interface,
        ));
    } else {
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner,
            format!("{}$default", method_name(function)),
            format!(
                "({}I{OBJECT_DESCRIPTOR}){return_part}",
                &descriptor[1..close]
            ),
            false,
        ));
    }
    Ok(return_part.to_owned())
}

/// The descriptor of a function as the JVM calls it: a Java member's is the class file's own, the
/// descriptor of its Kotlin types otherwise.
fn java_member_descriptor(function: &FunctionSymbol<'_>) -> Result<String, String> {
    match (&function.origin, &function.jvm_descriptor) {
        (Origin::Java, Some(descriptor)) => Ok(descriptor.clone()),
        _ => function_descriptor(function),
    }
}

/// A library extension function: a static method of its facade whose first parameter is the
/// receiver. The receiver is passed as the parameter's type, cast when it is a subclass of it.
/// A call that is not inlined must not reach a function with a reified type parameter: its body is a stub
/// that throws `UnsupportedOperationException` at run time, and kotlinc always inlines it.
fn refuse_reified_call(facades: &Module<'_>, function: &FunctionSymbol<'_>) -> Result<(), String> {
    if function.flags.inline
        && function
            .type_params
            .iter()
            .any(|id| facades.is_reified(*id))
    {
        return Err(format!(
            "{}: a call of a reified inline function that is not inlined is not lowered yet (row 15u24)",
            function.name
        ));
    }
    Ok(())
}

fn call_static_extension<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    receiver: &Expr<'a>,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let receiver_type = function.receiver.as_ref().ok_or_else(|| {
        format!(
            "{}: an extension function has a receiver type",
            function.name
        )
    })?;
    let wanted = descriptor(receiver_type)?;
    // A smart-cast receiver (`body` smart-cast to `StreamBody`) passed to an extension taking its
    // original supertype (`Body`) needs no cast, just like regular arguments in `push_argument`.
    let receiver = match receiver {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } if descriptor(&operand.ty()).ok().as_deref() == Some(wanted.as_str()) => operand.as_ref(),
        other => other,
    };
    // A receiver on the call's line is marked too when the last entry is another line (an inline
    // call's line written at its start): kotlinc's marks dedupe against the last line only.
    if call_line != 0
        && receiver.line() != 0
        && (receiver.line() != call_line
            || code.last_line() != Some(code.map_line(receiver.line())))
    {
        code.line(receiver.line());
    }
    // The slots of a platform receiver's value come after its check's temporary (a `vararg` array of
    // an `appendIfNotBlank` in a chain under `.append(..)`).
    let check_slots = reserve_platform_check(code, receiver, receiver_type);
    // A generic receiver of an erased one (`A.to`) is passed as the `Object` it is (`push_argument`).
    code.erased_argument =
        matches!(receiver_type, Type::Param { .. }) && wanted == OBJECT_DESCRIPTOR;
    code.call_nesting += 1;
    let pushed = expression(code, facades, receiver);
    code.call_nesting -= 1;
    if let Some(saved) = check_slots {
        code.free_temporaries(saved);
    }
    let mut pushed = pushed?;
    // A primitive receiver of an erased type parameter or a reference type is boxed, as `push_argument`
    // boxes a primitive for an object parameter (`a to a * a`, `a.to(3)` on an `Int`: the `Pair` takes
    // `Integer`s). Derived from kotlinc output (probe `inlpair15u23`); the upstream rule was not fetched.
    if !pushed.starts_with('L')
        && !pushed.starts_with('[')
        && pushed != "V"
        && wanted.starts_with('L')
    {
        pushed = box_for(code, &pushed, &receiver.ty());
    }
    check_platform_local(code, receiver, receiver_type);
    // A type-parameter receiver is not checked (`Duration.between(..).coerceAtLeast(..)`); derived from
    // kotlinc output (probe `genrecv15s8s`), the upstream rule was not fetched.
    if let Some(text) = platform_text(receiver)
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && !is_nullable(receiver_type)
        && !matches!(receiver_type, Type::Param { .. })
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        reified_platform_cast(code, &pushed);
    }
    if pushed != wanted {
        checkcast_parameter(code, receiver, &pushed, receiver_type)?;
    }
    if call_line != 0 && call_line != receiver.line() {
        code.line(call_line);
    }
    code.args_after_inline =
        matches!(receiver, Expr::Call { function, .. } if function.flags.inline);
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    mark_after_inline_receiver(code, receiver, args, call_line);
    let descriptor = function_descriptor(function)?;
    let return_part = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if mask == 0 {
        let mut target_name = method_name(function);
        if function.visibility == kt_front::symbols::Visibility::Private
            && matches!(function.origin, Origin::Source { .. })
            && code.owner != owner
        {
            let mut names = vec!["$receiver".to_owned()];
            names.extend(function.params.iter().map(|p| p.name.clone()));
            facades.request_member_at(
                owner,
                crate::access::Synthetic::StaticCall {
                    name: target_name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            target_name = crate::access::call_accessor(&target_name);
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            target_name,
            descriptor,
            false,
        ));
    } else {
        // A call that leaves parameters to their defaults goes through the library's `$default`.
        let parameters = &descriptor[..descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")];
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            format!("{}$default", method_name(function)),
            format!("{parameters}I{OBJECT_DESCRIPTOR}){return_part}"),
            false,
        ));
    }
    Ok(return_part)
}

/// A static method of a Java class: the class is named by its internal name, and the descriptor
/// comes from the parameter and return types.
/// A `@JvmStatic` member of a companion, called through the class name: an instance call on the
/// companion, which kotlinc reads from its outer class's field.
fn call_companion_static<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    companion: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let (outer, field) = facades
        .companion_of(companion)
        .ok_or_else(|| format!("{}: a companion is expected", function.name))?;
    code.insn(Insn::Field(
        op::GETSTATIC,
        outer,
        field,
        format!("L{companion};"),
    ));
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let descriptor = function_descriptor(function)?;
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        companion.to_owned(),
        method_name(function),
        descriptor.clone(),
        false,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

/// A call of a local function, which is a static method of its file's facade (see `lower_function`).
/// The descriptor a `toX()` conversion of a primitive gives, by the name of the conversion.
fn primitive_conversion_target(name: &str) -> Option<&'static str> {
    match name {
        "toByte" => Some("B"),
        "toShort" => Some("S"),
        "toChar" => Some("C"),
        "toInt" => Some("I"),
        "toLong" => Some("J"),
        "toFloat" => Some("F"),
        "toDouble" => Some("D"),
        _ => None,
    }
}

/// Converts the primitive on the stack from `source` to the primitive `target`, by the instructions
/// kotlinc uses (`i2b`, `l2i` then `i2s`). `B`, `S` and `C` are ints on the stack.
fn convert_primitive<'a>(code: &mut Code<'a>, source: &str, target: &str) {
    let mut from = match source {
        "B" | "S" | "C" => "I",
        other => other,
    };
    let steps: &[(&str, i32)] = match (from, target) {
        (a, b) if a == b => &[],
        ("I", "J") => &[("J", op::I2L)],
        ("I", "F") => &[("F", op::I2F)],
        ("I", "D") => &[("D", op::I2D)],
        ("J", "I") => &[("I", op::L2I)],
        ("J", "F") => &[("F", op::L2F)],
        ("J", "D") => &[("D", op::L2D)],
        ("F", "I") => &[("I", op::F2I)],
        ("F", "J") => &[("J", op::F2L)],
        ("F", "D") => &[("D", op::F2D)],
        ("D", "I") => &[("I", op::D2I)],
        ("D", "J") => &[("J", op::D2L)],
        ("D", "F") => &[("F", op::D2F)],
        _ => &[],
    };
    for (next, opcode) in steps {
        code.op(*opcode);
        from = next;
    }
    // A narrower integer type is the int conversion of its value.
    let narrow = match target {
        "B" => Some(op::I2B),
        "S" => Some(op::I2S),
        "C" => Some(op::I2C),
        _ => None,
    };
    if let Some(opcode) = narrow {
        if from == "J" || from == "F" || from == "D" {
            let to_int = match from {
                "J" => op::L2I,
                "F" => op::F2I,
                _ => op::D2I,
            };
            code.op(to_int);
        }
        if !(source == target) {
            code.op(opcode);
        }
    }
}

fn call_local<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    key: u32,
    receiver: Option<&Expr<'a>>,
    args: &[Argument<'a>],
) -> Result<String, String> {
    let (owner, name, captures) = facades.local_function(key).ok_or_else(|| {
        format!(
            "{}: a local function is called before it is lowered",
            function.name
        )
    })?;
    // A recursive call of the local function with a computed argument, inside an inlined lambda
    // (`memo.getOrPut(n) { f(n - 1) }` in `f`): kotlinc keeps the lambda's marker slot occupied,
    // so the next local takes the slot after it, and rmt frees it. Derived from kotlinc output
    // (probes `q3`, `r3`; a constant argument, `f(1)`, and a call of another function, `base(n - 1)`,
    // keep the slot free as rmt does). Refused until row 15u31a.
    if name == code.function_name
        && !code.lambda_scope.is_empty()
        && args.iter().any(|argument| match argument {
            Argument::Value(value) => !matches!(value, Expr::Const { .. }),
            _ => true,
        })
    {
        return Err(format!(
            "{}: a recursive call of a local function with an argument inside an inlined lambda is refused (row 15u31a)",
            function.name
        ));
    }
    for capture in &captures {
        match capture {
            Capture::Local { id, .. } => {
                load_capture(code, *id)?;
            }
            _ => {
                return Err(format!(
                    "{}: a local function that takes a receiver or `this` is not lowered yet",
                    function.name
                ));
            }
        }
    }
    if let Some(receiver) = receiver {
        let receiver_type = function.receiver.as_ref().ok_or_else(|| {
            format!(
                "{}: an extension function has a receiver type",
                function.name
            )
        })?;
        let pushed = expression(code, facades, receiver)?;
        let wanted = descriptor(receiver_type)?;
        if pushed != wanted {
            checkcast_parameter(code, receiver, &pushed, receiver_type)?;
        }
    }
    let mask = arguments(code, facades, function, args)?;
    no_defaults(mask, &function.name)?;
    let descriptor =
        crate::facade::with_local_captures(&function_descriptor(function)?, &captures)?;
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner,
        name,
        descriptor.clone(),
        false,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

fn call_static<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    owner: &str,
    args: &[Argument<'a>],
    call_line: u32,
) -> Result<String, String> {
    refuse_reified_call(facades, function)?;
    let mask = arguments_with_lines(code, facades, function, args, call_line, true, true)?;
    no_defaults(mask, &function.name)?;
    let descriptor = java_member_descriptor(function)?;
    // A static method of a Java interface is an `InterfaceMethod` (`Comparator.comparing`).
    let interface = facades.is_interface(owner);
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        owner.to_owned(),
        method_name(function),
        descriptor.clone(),
        interface,
    ));
    Ok(descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned())
}

fn call_source_function<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    file: usize,
    args: &[Argument<'a>],
    line: u32,
) -> Result<String, String> {
    let facade = facades
        .get(file)
        .ok_or_else(|| format!("{}: the file of the function is unknown", function.name))?;
    let mask = arguments_with_lines(code, facades, function, args, line, true, true)?;
    if starts_with_empty_vararg(args) {
        // An empty `vararg` array emits no line of its own, so the call's line is set at the call.
        code.line(line);
    }
    let descriptor = function_descriptor(function)?;
    let return_part = descriptor[descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis")
        + 1..]
        .to_owned();
    if mask == 0 {
        let mut target_name = method_name(function);
        if function.visibility == kt_front::symbols::Visibility::Private && code.owner != *facade {
            let names = function.params.iter().map(|p| p.name.clone()).collect();
            facades.request_member_at(
                facade,
                crate::access::Synthetic::StaticCall {
                    name: target_name.clone(),
                    descriptor: descriptor.clone(),
                    names,
                },
                code.last_line().unwrap_or(u32::MAX),
                code.static_initializer,
            );
            target_name = crate::access::call_accessor(&target_name);
        }
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade.clone(),
            target_name,
            descriptor,
            false,
        ));
    } else {
        // A call with defaults passes the mask of the defaulted parameters and a `null` marker to
        // the `$default` method, which computes the defaults and calls the function.
        let parameters = &descriptor[..descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")];
        code.push_int(mask as i32);
        code.op(op::ACONST_NULL);
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            facade.clone(),
            format!("{}$default", method_name(function)),
            format!("{parameters}I{OBJECT_DESCRIPTOR}){return_part}"),
            false,
        ));
        return Ok(return_part);
    }
    Ok(return_part)
}

/// `println(value)` on `System.out` (or `print`, with `method`). A parameter or local is loaded after
/// `System.out`; an `Int` that is not one goes through a temporary local; any other value is computed
/// first and `swap` puts the stream under it.
fn println<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    args: &[Argument<'a>],
    line: u32,
    method: &str,
) -> Result<String, String> {
    let [Argument::Value(value)] = args else {
        return Err("println takes one argument in this back end".to_owned());
    };
    // The `println` call is a statement, but its argument is used: an inline call of the argument is not a
    // discarded value (derived from kotlinc output, fixture `printlnwide15u22c`: `println(runCatching { 5 }.getOrNull())`).
    code.statement_call = false;
    code.call_discarded = false;
    let out = |code: &mut Code<'a>| {
        code.insn(Insn::Field(
            op::GETSTATIC,
            "java/lang/System".to_owned(),
            "out".to_owned(),
            "Ljava/io/PrintStream;".to_owned(),
        ));
    };
    let print = |code: &mut Code<'a>, parameter: &str| {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/io/PrintStream".to_owned(),
            method.to_owned(),
            format!("({parameter})V"),
            false,
        ));
    };
    // A value an anonymous object captured is its field, which is computed first as other values
    // are (derived from kotlinc output, `anondelegjava15s1a2`).
    // A custom setter's backing field is read as a value that is computed first (`getfield; istore_2`).
    // A local of a platform type of a primitive (`val x = Integer.valueOf(3)`) is unboxed to be passed, so it
    // goes through a temporary as a computed value does (kotlinc: `iload_0; istore_1; getstatic; iload_1`).
    // A value class is printed as its `box-impl` (`println(Object)`), not as its underlying primitive,
    // so it is never read by this fast path (derived from kotlinc output, fixture uprint15u13f1).
    if matches!(value, Expr::GetLocal { id, .. }
        if (code.slots.contains_key(id) || !code.captured_fields.contains_key(id))
            && !code.backing_field.as_ref().is_some_and(|field| field.local == *id))
        && !(matches!(value.ty(), Type::Flexible(..))
            && descriptor(&value.ty()).is_ok_and(|d| !d.starts_with('L')))
        && !is_primitive_value_class(&value.ty())
    {
        out(code);
        let pushed = expression(code, facades, value)?;
        let pushed = box_short_byte(code, pushed);
        print(code, &print_parameter(&pushed, &value.ty())?);
        return Ok("V".to_owned());
    }
    let saved = code.save_slots();
    code.println_call = std::ptr::from_ref(value) as usize;
    // The value goes to `println(Object)` as is: an inline call's result is not cast to its class
    // (derived from kotlinc output, `println(xs.maxByOrNull { it.length })`: no `checkcast String`).
    code.erased_argument = matches!(value, Expr::Call { .. });
    let entries_before = code.lines.len();
    let pushed = expression(code, facades, value);
    code.erased_argument = false;
    code.println_call = 0;
    let pushed = pushed?;
    // A call's result is cast to its type for the use of a value, and `println` takes an `Object`.
    // An inline call's value is not cast by its call, so the cast before it is not the call's own.
    let pushed = if matches!(value, Expr::Call { function, .. } if !function.flags.inline)
        && code.drop_checkcast()
    {
        OBJECT_DESCRIPTOR.to_owned()
    } else {
        pushed
    };
    // A call of a platform type of a primitive (`a()` of `Int!`, its declared result the wrapper) is read as
    // the primitive for `println(Int)`, which kotlinc picks: `dup; checkNotNullExpressionValue("a(...)")`,
    // `checkcast Number; intValue`.
    // Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/ (println overload of a platform Int)
    let pushed = match value {
        Expr::Call { function, .. }
            if !matches!(function.origin, Origin::Java)
                && let Ok(wanted) = descriptor(&value.ty())
                && !wanted.starts_with('L')
                && pushed == crate::lambda::boxed(&wanted) =>
        {
            code.op(op::DUP);
            code.insn(Insn::Ldc(Constant::String(format!(
                "{}(...)",
                function.name
            ))));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullExpressionValue".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
            crate::lambda::unbox_result(code, &wanted)?
        }
        _ => pushed,
    };
    // A value class value is boxed by its `box-impl` before `println(Object)`. A local or a parameter is
    // boxed into a temporary, as kotlinc does (`iload_0; box-impl; astore_1; getstatic; aload_1`); a computed
    // value is boxed on the stack and swapped under the stream (`invokestatic direct; box-impl; getstatic; swap`).
    let value_class = is_primitive_value_class(&value.ty()) && !pushed.starts_with('L');
    let pushed = if value_class {
        box_for(code, &pushed, &value.ty())
    } else {
        pushed
    };
    // A value of a function of the module that is inlined ends with a `nop` (its expansion has a nested one or a
    // lambda), and kotlinc keeps such a value in a temporary too.
    let inlined_value = matches!(
        value,
        Expr::Call { function, .. }
            if function.flags.inline
    );
    // A value class local boxed for the call: kotlinc writes the line of the call where the inline body
    // starts (at `getstatic`), not at the statement's start, since the box writes no line of its own. The
    // statement's entry, written before the argument, is replaced (derived from kotlinc output, fixture uprint15u13f1).
    let value_class_local = value_class && matches!(value, Expr::GetLocal { .. });
    let statement_line = code.map_line(line);
    if value_class_local
        && code.lines.len() == entries_before
        && code
            .lines
            .last()
            .is_some_and(|&(_, entry)| entry == statement_line)
        && code.pinned_line != Some(code.lines.len() - 1)
    {
        code.lines.pop();
    }
    if is_primitive_int(&pushed)
        || matches!(pushed.as_str(), "J" | "D" | "F")
        || value_class_local
        || (matches!(value, Expr::GetLocal { .. })
            && matches!(value.ty(), Type::Flexible(..))
            && width_one(&pushed))
        || (is_control_flow(value)
            && width_one(&pushed)
            && (matches!(value, Expr::When { .. }) || !pushed.starts_with('L')))
        || (inlined_value && width_one(&pushed))
    {
        let temporary = code.temporary(&pushed);
        if inlined_value {
            code.drop_line_at_end(line);
        }
        code.store(&pushed, temporary);
        if inlined_value {
            // kotlinc marks the call's line again after an inline expansion (`line 2: 10` at
            // `getstatic`, derived from kotlinc output of `println("x".apply { })`).
            code.line_again(line);
        } else if is_control_flow(value) || value_class_local {
            code.line(line);
        }
        out(code);
        code.load(&pushed, temporary);
    } else {
        if !width_one(&pushed) {
            return Err("println of a long or double is not lowered yet (row 15u22c)".to_owned());
        }
        out(code);
        code.op(op::SWAP);
    }
    let pushed = box_short_byte(code, pushed);
    print(code, &print_parameter(&pushed, &value.ty())?);
    code.free_temporaries(saved);
    Ok("V".to_owned())
}

/// A `Short` or `Byte` value boxed for `println(Object)`: `Short.valueOf` or `Byte.valueOf` on the value
/// on the stack (derived from kotlinc output, fixture println15r44d).
// Kotlin: libraries/stdlib/jvm/src/kotlin/io/Console.kt:println (the `Short` and `Byte` overloads, lines 97-104,
// call `System.out.println(message)`, the `Object` overload, so the value is boxed).
fn box_short_byte<'a>(code: &mut Code<'a>, pushed: String) -> String {
    if matches!(pushed.as_str(), "S" | "B") {
        crate::lambda::box_value(code, &pushed)
    } else {
        pushed
    }
}

/// Whether a value comes from control flow (a `when` or an `if`), which kotlinc stores in a
/// temporary before it is used as an argument.
fn is_control_flow<'a>(expr: &Expr<'a>) -> bool {
    matches!(expr, Expr::When { .. } | Expr::If { .. })
}

/// The closing brace of a `when` that is the value of an expression body: kotlinc's line for the
/// return that follows it.
/// The last source line of an expression: a call's closing line, or its last argument's.
pub(crate) fn expr_last_line(expr: &Expr<'_>) -> u32 {
    match expr {
        Expr::Call {
            line,
            end_line,
            args,
            ..
        } => {
            let from_args = match args.last() {
                Some(Argument::Value(value)) => expr_last_line(value),
                _ => 0,
            };
            (*line).max(*end_line).max(from_args)
        }
        Expr::New { line, end_line, .. } => (*line).max(*end_line),
        Expr::Block { end_line, line, .. } => (*line).max(*end_line),
        other => other.line(),
    }
}

pub fn closing_line_of<'a>(code: &mut Code<'a>, value: &Expr<'a>) {
    let inner = match value {
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => operand.as_ref(),
        other => other,
    };
    if let Expr::When { end_line, .. }
    | Expr::AnonymousObject { end_line, .. }
    | Expr::Try { end_line, .. } = inner
    {
        code.line(*end_line);
    } else if let Expr::Comparison { left, right, .. } | Expr::Equality { left, right, .. } = inner
    {
        // A comparison whose right operand ends on a later line returns on that line (its value
        // ends there; derived from kotlinc output, `letelvis15s4`).
        let last = expr_last_line(right);
        if last > expr_start_line(left) {
            let mapped = code.map_line(last);
            code.line_mark(mapped);
        }
    } else if let Expr::And { left, right, .. } | Expr::Or { left, right, .. } = inner {
        // `a &&\n b.all {\n .. }` returns on the line where its right operand ends (derived from
        // kotlinc output: `HeadersKt.areSameHeadersAs`).
        // The value is jumped on in a condition, so an inline call in it leaves its line set
        // (`IrInlineCodegen`: `markLineNumberAfterInlineIfNeeded(isInsideIfCondition)`).
        let last = expr_last_line(right);
        if last > expr_start_line(left) {
            code.line(last);
        }
    } else if let Expr::If {
        otherwise: Some(otherwise),
        ..
    } = inner
        && let Expr::Block { end_line, .. } = otherwise.as_ref()
    {
        code.line(*end_line);
    } else if let Expr::Elvis { right, .. } = inner
        && let Expr::When { end_line, .. } = right.as_ref()
    {
        // `a ?: when (..) { .. }`: the join of the elvis is the closing brace of the `when`
        // (`isSameOrigin$effectivePort`'s `areturn` in `local15r35c`).
        code.line(*end_line);
    } else if let Expr::Elvis { right, .. } = inner
        && let Expr::Call { line, end_line, .. } = right.as_ref()
        && *end_line != 0
        && *end_line != *line
    {
        // `a ?: error(\n"..")`: the join is the call's last line (`errorinplace15g6dj`, measured).
        code.line(*end_line);
    } else if let Expr::Lambda(lambda) = inner
        && let Expr::Block { end_line, .. } = &*lambda.body
    {
        code.line(*end_line);
    } else if let Expr::Call {
        function,
        args,
        line,
        end_line,
        ..
    } = inner
        && !function.flags.inline
    {
        if *end_line != 0 && *end_line != *line {
            code.line(*end_line);
        } else if let Some(Argument::Value(last_arg)) = args.last() {
            let last_inner = match last_arg {
                Expr::TypeOp {
                    operator: kt_front::fir::TypeOperator::SmartCast,
                    operand,
                    ..
                } => operand.as_ref(),
                other => other,
            };
            if let Expr::Lambda(lambda) = last_inner
                && let Expr::Block { end_line, .. } = &*lambda.body
            {
                code.line(*end_line);
            } else if *end_line == 0 || *end_line == *line {
                // An operator call (`a +\n xs\n.map { }`) ends where its last operand ends.
                let last = expr_last_line(last_inner);
                if last > *line {
                    code.line(last);
                }
            }
        }
    } else if let Expr::New { line, end_line, .. } = inner
        && *end_line != 0
        && *end_line != *line
    {
        code.line(*end_line);
    } else if let Expr::Call {
        function,
        args,
        safe,
        line,
        ..
    } = inner
        && function.flags.inline
        && function.flags.body_class.is_some()
        && let Some(Argument::Value(Expr::Lambda(lambda))) = args.last()
        && let Expr::Block { end_line, .. } = &*lambda.body
        && (!*safe || *end_line != *line)
    {
        if code.has_insn_since_last_line() && !code.last_expansion_jumps {
            code.line_forced(*end_line);
        } else {
            code.line(*end_line);
        }
    } else if let Expr::Call {
        function,
        args,
        safe: false,
        ..
    } = inner
        && function.flags.inline
        && function.flags.body_class.is_some()
        && let Some(Argument::Value(Expr::CallableReference { line, .. })) = args.last()
        && code.has_insn_since_last_line()
    {
        // A callable reference inlined as a lambda ends on its own line, which the return is on
        // again (derived from kotlinc output: `= xs.let(::P)` ends with `nop` and `areturn` on the
        // reference's line).
        code.line_forced(*line);
    }
    // The return of a call of an inline function without lambdas, which spans lines, is on its
    // closing line, not on the call's line that the expansion writes again (`StringBiDiMappings.locale`).
    if let Expr::Call {
        function,
        line,
        end_line,
        ..
    } = value
        && function.flags.inline
        && *end_line != 0
        && *end_line != *line
        && !function
            .params
            .iter()
            .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline)
        && !code.has_insn_since_last_line()
        && let Some((_, last)) = code.lines.last_mut()
        && *last == *line
    {
        *last = *end_line;
    }
    // A return of an inline call with a lambda's value is on the call's line again, as kotlinc writes it
    // (an expansion without such a lambda writes it already).
    if let Expr::Call { function, line, .. } = value
        && function.flags.inline
        && function.flags.body_class.is_none()
        && function
            .params
            .iter()
            .any(|parameter| crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline)
    {
        code.line_again(*line);
    }
}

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
}

fn try_expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    parts: TryParts<'_, 'a>,
) -> Result<String, String> {
    let TryParts {
        body,
        catches,
        finally,
        result,
        line,
        copy_line,
    } = parts;
    let start = code.new_label();
    code.mark(start);
    code.line(line);
    code.op(op::NOP);
    // The body's locals end where its value is computed, and the value's temporary is taken after
    // them, in the first free slot (a local of the body's slot).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
    // The value's temporary is taken after the body's value is generated (see below), except for an
    // inline call as the body, which takes it first.
    // An `also` (or `apply`) as the body (`try { f().also(g) } catch ..`) keeps its receiver in a temporary,
    // which is the value: the expansion's locals end before the value's temporary is taken, and the
    // temporary takes the value's slot (derived from kotlinc output: `CredentialsProviderKt$Refreshing$2.refresh`,
    // `astore 6` at the receiver and again at the try's value). A `let` drops its receiver, so it keeps the
    // temporary first (`spillorder15g6bn`).
    fn ends_with_inline_call(body: &Expr) -> bool {
        match body {
            Expr::Call { function, .. } => {
                function.flags.inline && matches!(function.name.as_str(), "also" | "apply")
            }
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(value)) if ends_with_inline_call(value))
            }
            _ => false,
        }
    }
    let block_body = result != "V"
        && (matches!(body, Expr::Block { statements, .. }
            if statements.iter().any(|statement| matches!(statement, Statement::Local { .. })))
            || ends_with_inline_call(body));
    // An inline call as the body (`next(it).let { }`) takes its temporary first: its dropped receiver
    // temporary is the one kotlinc keeps for the value (`spillorder15g6bn`).
    fn ends_with_any_inline(body: &Expr) -> bool {
        match body {
            Expr::Call { function, .. } => function.flags.inline,
            Expr::Block { statements, .. } => {
                matches!(statements.last(), Some(Statement::Expr(value)) if ends_with_any_inline(value))
            }
            _ => false,
        }
    }
    let inline_body = ends_with_any_inline(body);
    let mut value_slot =
        (result != "V" && !block_body && inline_body).then(|| code.temporary(result));
    let in_body = !catches.is_empty() && finally.is_none();
    if in_body {
        code.try_bodies += 1;
    }
    // The locals of a `try` body that returns end with the body: a `catch` takes their slots again
    // (derived from kotlinc output, `compslot15s4`).
    let body_scope = (in_body && ends_with_return(body)).then(|| code.open_scope());
    code.branch_block = block_body;
    let value = part_value(code, facades, body, result);
    code.branch_block = false;
    if in_body {
        code.try_bodies -= 1;
    }
    let value = value?;
    // The value's temporary is allocated once the body's value is generated, not before it
    // (Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo,
    // `aTry.tryResult.accept(this, data)`, then `frameMap.enterTemp(tryAsmType)`). The body's own
    // temporaries are freed by then, so a `replaceFirstChar` receiver in the body keeps its slot
    // (derived from kotlinc output, `tryslot15s4j`: `parseSameSite` receiver in slot 2, value after).
    if result != "V" && value_slot.is_none() {
        value_slot = Some(code.temporary(result));
    }
    store_value(code, body, &value, result, value_slot)?;
    let body_end = code.new_label();
    code.mark(body_end);
    if let Some(scope) = body_scope {
        code.close_scope(scope, body_end);
    }
    let end = code.new_label();
    if let Some(finally) = finally {
        finally_copy(code, facades, finally)?;
        code.line(finally_end(finally));
    }
    // A body that returns leaves no path to the end, so kotlinc writes no jump there.
    if finally.is_some() || !ends_with_return(body) {
        code.insn(Insn::Jump(op::GOTO, end));
    }
    let mut handler_ranges = Vec::new();
    for (index, catch) in catches.iter().enumerate() {
        let handler = code.new_label();
        code.mark(handler);
        code.line(catch.line);
        let exception = descriptor(&catch.ty)?;
        code.handlers.push(TryCatchNode {
            start,
            end: body_end,
            handler,
            catch_type: Some(class_internal_name(&catch.ty)?),
        });
        let scope = code.open_scope();
        let caught = code.next_slot();
        code.store(&exception, caught);
        let after = code.here();
        code.declare(catch.parameter, &exception, after, false);
        let value = part_value(code, facades, &catch.body, result)?;
        store_value(code, &catch.body, &value, result, value_slot)?;
        let catch_end = code.new_label();
        code.mark(catch_end);
        handler_ranges.push((handler, catch_end));
        let close = code.here();
        code.close_scope(scope, close);
        if let Some(finally) = finally {
            finally_copy(code, facades, finally)?;
            code.line(finally_end(finally));
        }
        if finally.is_some() || (index + 1 < catches.len() && !ends_with_return(&catch.body)) {
            code.insn(Insn::Jump(op::GOTO, end));
        }
    }
    if let Some(finally) = finally {
        let any = code.new_label();
        code.handlers.push(TryCatchNode {
            start,
            end: body_end,
            handler: any,
            catch_type: None,
        });
        for (handler, catch_end) in &handler_ranges {
            code.handlers.push(TryCatchNode {
                start: *handler,
                end: *catch_end,
                handler: any,
                catch_type: None,
            });
        }
        code.mark(any);
        code.line(finally_line(finally));
        let caught = code.temporary("Ljava/lang/Throwable;");
        code.store("Ljava/lang/Throwable;", caught);
        let self_end = code.new_label();
        code.mark(self_end);
        code.handlers.push(TryCatchNode {
            start: any,
            end: self_end,
            handler: any,
            catch_type: None,
        });
        finally_copy(code, facades, finally)?;
        code.load("Ljava/lang/Throwable;", caught);
        code.op(op::ATHROW);
    }
    code.mark(end);
    if let Some(slot) = value_slot {
        if copy_line {
            code.line(line);
        }
        code.load(result, slot);
    }
    Ok(result.to_owned())
}

/// The value of a `try` part, stored in the temporary of the `try` (or dropped for a `try` without a
/// value).
fn ends_with_null(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        } => true,
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_null(last))
        }
        _ => false,
    }
}

fn store_value<'a>(
    code: &mut Code<'a>,
    part: &Expr<'a>,
    value: &str,
    result: &str,
    slot: Option<u16>,
) -> Result<(), String> {
    match slot {
        Some(slot) if value == result || (value.starts_with('L') && result.starts_with('L')) => {
            if value != result && result != OBJECT_DESCRIPTOR && !ends_with_null(part) {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    result[1..result.len() - 1].to_owned(),
                ));
            }
            // The line an inline expansion left for its value is not marked at the store of the
            // `try`'s temporary: kotlinc's last line is unknown after inlining, and the store marks
            // none (`try { .. xs.fold(b) { } } catch ..`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitTryWithInfo
            if std::mem::take(&mut code.line_after_expansion)
                && let Some(last) = code.last_line()
            {
                code.drop_line_at_end(last);
            }
            code.store(result, slot);
            Ok(())
        }
        Some(_) if value == "V" => Ok(()),
        None if value == "V" => Ok(()),
        // A statement's `try` drops the value of each part.
        None => {
            discard(code, value);
            Ok(())
        }
        _ => Err("a part of a try does not have the type of the try".to_owned()),
    }
}

/// The value of a part of a `try`. An empty block has no value: nothing is pushed when the `try`
/// has none, and `Unit` otherwise.
fn part_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    part: &Expr<'a>,
    result: &str,
) -> Result<String, String> {
    if matches!(part, Expr::Block { statements, .. } if statements.is_empty()) {
        if result == "V" {
            return Ok("V".to_owned());
        }
        code.insn(Insn::Field(
            op::GETSTATIC,
            "kotlin/Unit".to_owned(),
            "INSTANCE".to_owned(),
            "Lkotlin/Unit;".to_owned(),
        ));
        return Ok("Lkotlin/Unit;".to_owned());
    }
    expression(code, facades, part)
}

/// The statements of a `finally` block, copied where kotlinc copies them (their values are dropped).
fn finally_copy<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    finally: &Expr<'a>,
) -> Result<(), String> {
    match finally {
        Expr::Block { statements, .. } => {
            block_statements(code, facades, statements)?;
            Ok(())
        }
        other => {
            expression(code, facades, other)?;
            Ok(())
        }
    }
}

/// The line of the closing brace of a `finally` block.
fn finally_end(finally: &Expr<'_>) -> u32 {
    match finally {
        Expr::Block { end_line, .. } => *end_line,
        other => other.line(),
    }
}

/// The line of the first statement of a `finally` block, which its catch-all handler is on.
fn finally_line(finally: &Expr<'_>) -> u32 {
    match finally {
        Expr::Block { statements, .. } => match statements.first() {
            Some(Statement::Expr(value)) => value.line(),
            _ => finally.line(),
        },
        other => other.line(),
    }
}

fn width_one(descriptor: &str) -> bool {
    width(descriptor) == 1
}

/// The parameter type of `println` for a value: its primitive type, or `Object` for references.
// Kotlin: libraries/stdlib/jvm/src/kotlin/io/Console.kt:println (the `CharArray` overload, `System.out.println(message)`
// with a `char[]`, and `print`'s); a nullable `CharArray` is the `Any?` overload (`Object`).
fn print_parameter(descriptor: &str, ty: &Type) -> Result<String, String> {
    let non_null_char_array = matches!(
        ty,
        Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/CharArray"
    );
    Ok(match descriptor {
        "I" | "Z" | "C" | "J" | "D" | "F" => descriptor.to_owned(),
        "[C" if non_null_char_array => descriptor.to_owned(),
        "V" => return Err("println of a value without a type".to_owned()),
        _ => "Ljava/lang/Object;".to_owned(),
    })
}

fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Unit")
}

pub(crate) fn is_nothing(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Nothing")
}

impl Code<'_> {
    /// `Object.getClass()` on the value on the stack.
    fn get_class(&mut self) {
        self.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Object".to_owned(),
            "getClass".to_owned(),
            "()Ljava/lang/Class;".to_owned(),
            false,
        ));
    }
}

/// The end of a path that a call of a function returning `Nothing` does not leave: kotlinc throws a
/// `KotlinNothingValueException` after the call, as the code after it is unreachable.
fn nothing_value_exception(code: &mut Code<'_>) {
    code.insn(Insn::Type(
        op::NEW,
        "kotlin/KotlinNothingValueException".to_owned(),
    ));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        "kotlin/KotlinNothingValueException".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    code.op(op::ATHROW);
}

/// The value of one `when` condition over the subject: `temporary == constant`.
fn case_value<'a>(condition: &Expr<'a>, temporary: LocalId) -> Result<i32, String> {
    match condition {
        Expr::Equality {
            operator: kt_front::fir::EqualityOperator::Equals,
            left,
            right,
            ..
        } => match (&**left, &**right) {
            (
                Expr::GetLocal { id, .. },
                Expr::Const {
                    value: kt_front::fir::Constant::Int(value),
                    ..
                },
            ) if *id == temporary => Ok(*value),
            _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
        },
        _ => Err("a when condition other than a constant is not lowered yet".to_owned()),
    }
}

/// One branch of a `when`: its value on the stack when the `when` has one, else its statements.
pub(crate) fn when_branch<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
    result: Option<&str>,
) -> Result<(), String> {
    if std::env::var("RMT_DEBUG_WB").is_ok() {
        eprintln!(
            "when_branch result={result:?} body={}",
            match body {
                Expr::Block { .. } => "block",
                Expr::New { .. } => "new",
                Expr::Call { .. } => "call",
                _ => "other",
            }
        );
    }
    match result {
        Some(descriptor) => {
            // The locals of a branch's block end where its value is computed, before the jump to
            // the end, as in an `if` branch (`if_expression`): kotlinc lowers a `when` to `if`s
            // (`bytesRead` in http4k `GZippingInputStream.read`, `64 19 4 bytesRead`).
            code.branch_block = matches!(body, Expr::Block { .. });
            let pushed = expression(code, facades, body);
            code.branch_block = false;
            let mut pushed = pushed?;
            // A primitive value of a `when` whose result is its wrapper (`Int?`) is boxed.
            if !pushed.starts_with('L')
                && descriptor.starts_with('L')
                && crate::lambda::boxed(&pushed) == descriptor
            {
                crate::lambda::box_value(code, &pushed);
                pushed = descriptor.to_owned();
            }
            if pushed != descriptor
                && !(pushed.starts_with('L') && descriptor.starts_with('L'))
                && !is_nothing(&body.ty())
            {
                return Err("the branches of a when have different types".to_owned());
            }
            cast_generic_branch(code, facades, body, &pushed, descriptor);
            Ok(())
        }
        None => branch(code, facades, body),
    }
}

/// The line of a value whose code starts with the read of a local (`it.f(..)`, `x`), which
/// kotlinc marks at that read.
fn reads_local_first(value: &Expr<'_>) -> Option<u32> {
    match value {
        Expr::GetLocal { line, .. } | Expr::This { line, .. } if *line != 0 => Some(*line),
        // A property of `this` or of an object starts with the read of its receiver.
        Expr::GetProperty {
            dispatch: None,
            extension: None,
            line,
            ..
        } if *line != 0 => Some(*line),
        Expr::Call {
            dispatch: Some(receiver),
            extension: None,
            safe: false,
            ..
        }
        | Expr::Call {
            dispatch: None,
            extension: Some(receiver),
            safe: false,
            ..
        }
        | Expr::GetProperty {
            dispatch: Some(receiver),
            extension: None,
            safe: false,
            ..
        } => reads_local_first(receiver),
        _ => None,
    }
}

/// A `when` without a subject: each branch's conditions are Boolean, and jump to its body when one
/// holds. The conditions of a branch are tested in order, the last one jumping to the next branch.
fn conditional_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
    // A `when` over a subject copied to a temporary has no `nop` at its line (kotlinc's output of
    // fixture whenin15u10 and of a multi-line probe), a subject-less `when` has one.
    nop: bool,
) -> Result<(), String> {
    let end = code.new_label();
    code.line(line);
    if nop {
        code.op(op::NOP);
    }
    let else_index = branches
        .iter()
        .position(|branch| branch.conditions.is_empty());
    let last_check = branches
        .iter()
        .rposition(|branch| !branch.conditions.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        let Some((last, init)) = branch.conditions.split_last() else {
            continue;
        };
        let body = code.new_label();
        let next = code.new_label();
        code.line(branch.line);
        for condition in init {
            jump(code, facades, condition, body, true)?;
        }
        jump(code, facades, last, next, false)?;
        code.mark(body);
        // The branch's value marks its line where it starts (kotlinc marks the line of a read of a
        // local at the read, `it.f()` on the next line has its line at `aload`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitGetValue
        if let Some(start) = reads_local_first(&branch.body) {
            code.line(start);
        }
        when_branch(code, facades, &branch.body, result)?;
        let falls_into_end = else_index.is_none() && Some(index) == last_check && !exhaustive;
        if !ends_with_return(&branch.body) && !falls_into_end {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(next);
    }
    match else_index {
        Some(index) => {
            if !matches!(branches[index].body, Expr::Block { .. }) {
                code.line(branches[index].line);
            }
            when_branch(code, facades, &branches[index].body, result)?;
        }
        None if exhaustive => {
            const NO_WHEN_BRANCH: &str = "kotlin/NoWhenBranchMatchedException";
            code.line(line);
            code.insn(Insn::Type(op::NEW, NO_WHEN_BRANCH.to_owned()));
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                NO_WHEN_BRANCH.to_owned(),
                "<init>".to_owned(),
                "()V".to_owned(),
                false,
            ));
            code.op(op::ATHROW);
        }
        None => {}
    }
    code.mark(end);
    Ok(())
}

/// `when` over a subject. An `Int` subject is a switch (see `int_when`); a class subject is a
/// chain of `instanceof` checks (see `instance_when`). Each branch leaves its value on the stack
/// (with `result`) and jumps to the end, unless it returns or falls into the end.
fn when_expression<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    subject: Option<&(LocalId, Box<Expr<'a>>)>,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<String, String> {
    let Some((temporary, value)) = subject else {
        conditional_when(code, facades, branches, result, exhaustive, line, true)?;
        return Ok(result.unwrap_or("V").to_owned());
    };
    // A `when` over a platform `Int!`/`Long!` is not lowered yet: kotlinc tests the wrapper for `null` at each
    // branch, and rmt stored no subject (`aload` of an unset slot). Refused until lowered (row 15r35aq13).
    if matches!(value.ty(), Type::Flexible(..))
        && descriptor(&value.ty()).is_ok_and(|d| d == "I" || d == "J")
    {
        return Err(
            "a `when` over a platform `Int!`/`Long!` is not lowered yet (row 15r35aq13)".to_owned(),
        );
    }
    let saved = code.save_slots();
    // A `this` in its slot (of the class being lowered, or the extension receiver) is read as a
    // parameter is: a `when (this)` with one `is` check reads it directly (kotlinc: `aload_0; instanceof`).
    let unnamed = code
        .names
        .get(temporary)
        .is_none_or(|name| name.starts_with('<'));
    let this_slot: Option<(u16, String)> = match &**value {
        Expr::This {
            target: kt_front::fir::ThisTarget::Class(class),
            ..
        } if unnamed && code.this_class.as_deref() == Some(class.internal_name().as_str()) => code
            .this_slot
            .map(|slot| (slot, format!("L{};", class.internal_name()))),
        Expr::This {
            target: kt_front::fir::ThisTarget::Receiver(key),
            ty,
            ..
        } if unnamed && !code.inline_receivers.contains_key(key) => {
            match (code.receiver, descriptor(ty)) {
                (Some(slot), Ok(descriptor)) => Some((slot, descriptor)),
                _ => None,
            }
        }
        _ => None,
    };
    let this_subject = this_slot.is_some();
    let local = this_subject
        || matches!(&**value, Expr::GetLocal { id, .. } if code.slots.contains_key(id));
    // An enum subject, whose conditions name entries, switches through its mapping.
    let enum_class = branches
        .iter()
        .flat_map(|branch| branch.conditions.iter())
        .find_map(|condition| crate::enum_when::entry_condition(condition, *temporary))
        .map(|(class, _)| class);
    let named_subject = code
        .names
        .get(temporary)
        .filter(|name| !name.starts_with('<'))
        .cloned();
    // Single-condition `when (x) { 443 -> a; else -> b }` where `x` is a nullable boxed `Int?`
    // (`Ljava/lang/Integer;`) and not a local/named variable: kotlinc avoids storing `x` in a slot,
    // saving the primitive `Int` instead and unboxing `x` on the stack.
    if named_subject.is_none()
        && !local
        && descriptor(&value.ty()).as_deref() == Ok("Ljava/lang/Integer;")
        && branches.len() == 2
        && branches[0].conditions.len() == 1
        && branches[1].conditions.is_empty()
        && let Ok(InstanceCheck::Equals(rhs, false)) =
            instance_check(&branches[0].conditions[0], *temporary)
        && descriptor(&rhs.ty()).as_deref() == Ok("I")
    {
        let else_label = code.new_label();
        let end = code.new_label();
        reference_equality(
            code,
            facades,
            kt_front::fir::EqualityOperator::Equals,
            value,
            rhs,
            else_label,
            false,
        )?;
        if !matches!(branches[0].body, Expr::Block { .. }) {
            code.line(branches[0].line);
        }
        when_branch(code, facades, &branches[0].body, result)?;
        if !ends_with_return(&branches[0].body) {
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(else_label);
        if !matches!(branches[1].body, Expr::Block { .. }) {
            code.line(branches[1].line);
        }
        when_branch(code, facades, &branches[1].body, result)?;
        code.mark(end);
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    if named_subject.is_none()
        && !local
        && let Some(enum_class) = enum_class
    {
        let descriptor = expression(code, facades, value)?;
        let owner = code.owner.clone();
        crate::enum_when::enum_when(
            code,
            facades,
            *temporary,
            None,
            &descriptor,
            branches,
            result,
            exhaustive,
            line,
            &owner,
            &enum_class,
        )?;
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    let subject_scope = named_subject.as_ref().map(|_| code.open_scope());
    let (slot, descriptor) = match &**value {
        _ if this_slot.is_some() => this_slot.clone().expect("the subject is a this in a slot"),
        // A shared local's slot holds its `Ref` cell, not its value (row 15r44g): read it as an expression.
        Expr::GetLocal { id, .. }
            if code.slots.contains_key(id) && !code.shared_locals.contains(id) =>
        {
            code.slot_of(*id)
        }
        // An unnamed `Int` subject that is an expression stays on the stack: no branch can read it, so kotlinc
        // switches on the value without a temporary (`when (size) { 0 -> .. }`).
        other
            if named_subject.is_none()
                && crate::code::descriptor(&other.ty()).is_ok_and(|d| d == "I") =>
        {
            let descriptor = expression(code, facades, other)?;
            (u16::MAX, descriptor)
        }
        other => {
            let mut descriptor = expression(code, facades, other)?;
            // A named subject (`when (val p = lens(r))`) is a variable of the value's type: an
            // erased generic result is cast to it before the store (kotlinc's `visitVariable`).
            if named_subject.is_some()
                && descriptor == OBJECT_DESCRIPTOR
                && let Ok(wanted) = self::descriptor(&other.ty())
                && wanted.starts_with('L')
                && wanted != OBJECT_DESCRIPTOR
            {
                code.insn(Insn::Type(
                    op::CHECKCAST,
                    wanted[1..wanted.len() - 1].to_owned(),
                ));
                descriptor = wanted;
            }
            let slot = code.temporary(&descriptor);
            code.store(&descriptor, slot);
            if let Some(name) = &named_subject {
                let after = code.here();
                code.name_local(name, &descriptor, slot, after);
            }
            (slot, descriptor)
        }
    };
    // An `Int` subject over a local with a condition that is not a constant (`in 3..5`, `!in 6..9`) is not a
    // switch: kotlinc copies the subject to a temporary and tests each condition in turn, as
    // `if_icmpeq` for a constant and a materialized range value with `ifeq`/`ifne` (derived from kotlinc
    // output: fixture whenin15u10, `iload_0; istore_1`, then `iload_1; iconst_1; if_icmpeq`).
    if descriptor == "I"
        && local
        && named_subject.is_none()
        && slot != u16::MAX
        && branches
            .iter()
            .flat_map(|branch| branch.conditions.iter())
            .any(|condition| case_value(condition, *temporary).is_err())
    {
        code.load("I", slot);
        let copy = code.temporary("I");
        code.store("I", copy);
        code.alias(*temporary, copy, "I");
        conditional_when(code, facades, branches, result, exhaustive, line, false)?;
        code.free_temporaries(saved);
        return Ok(result.unwrap_or("V").to_owned());
    }
    // `when (p) { null -> null; else -> p.E }` over a local: the safe call `p?.E` on the subject
    // (`aload; dup; ifnull`). A named subject (`when (val q = p)`) is a copy of `p` in a slot of its
    // own, with its name, which the safe call reads.
    let rewritten = if local && descriptor.starts_with('L') {
        let subject = match &named_subject {
            Some(_) => Expr::GetLocal {
                id: *temporary,
                ty: value.ty(),
                line,
            },
            None => (**value).clone(),
        };
        null_when_as_safe_call(*temporary, &subject, branches)
    } else {
        None
    };
    if let Some(safe) = rewritten {
        if let Some(name) = &named_subject {
            code.load(&descriptor, slot);
            let copy = code.temporary(&descriptor);
            code.store(&descriptor, copy);
            let after = code.here();
            code.name_local(name, &descriptor, copy, after);
            code.alias(*temporary, copy, &descriptor);
        }
        let pushed = expression(code, facades, &safe)?;
        if let Some(scope) = subject_scope {
            let end = code.here();
            code.close_scope(scope, end);
        }
        code.free_temporaries(saved);
        return Ok(pushed);
    }
    // kotlinc stores an unnamed subject in a temporary (`tmp0_subject`) that its temporary-value
    // elimination removes when the subject is read in place (a local, or an `Int` value switched on
    // from the stack); the slot stays reserved while the branches are generated, and is dropped by
    // `removeUnusedLocalVariables` only when nothing else of the method uses it (a later local
    // takes the next slot: `when (s) { 0 -> 0; else -> { val u = 7; u } }` after an inline call
    // that put its marker in that slot).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    let condition_count: usize = branches.iter().map(|branch| branch.conditions.len()).sum();
    if named_subject.is_none()
        && (slot == u16::MAX
            || (local
                && (descriptor == "I"
                    || (descriptor.starts_with('L')
                        && descriptor != "Ljava/lang/String;"
                        && enum_class.is_none()
                        && condition_count < 2))))
    {
        let phantom = if slot == u16::MAX {
            "I"
        } else {
            descriptor.as_str()
        };
        let phantom = phantom.to_owned();
        code.temporary(&phantom);
    }
    if descriptor == "I" {
        // An `Int` subject that expanded inline (`when (c.code)`) leaves kotlinc's last line reset:
        // the `when`'s line is marked after the subject, and a single case's `nop` keeps that entry.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
        let subject_mark = (slot == u16::MAX && expands_inline(value) && line != 0).then_some(line);
        int_when(
            code,
            facades,
            *temporary,
            slot,
            branches,
            result,
            subject_mark,
        )?;
    } else if let Some(enum_class) = enum_class {
        let owner = code.owner.clone();
        crate::enum_when::enum_when(
            code,
            facades,
            *temporary,
            Some(slot),
            &descriptor,
            branches,
            result,
            exhaustive,
            line,
            &owner,
            &enum_class,
        )?;
    } else if descriptor == "Ljava/lang/String;"
        && !is_nullable(&value.ty())
        && let Some(cases) = string_switch_cases(branches, *temporary)
    {
        string_when(
            code,
            facades,
            *temporary,
            (slot, local),
            branches,
            &cases,
            result,
        )?;
    } else if descriptor.starts_with('L') {
        instance_when(
            code,
            facades,
            *temporary,
            (slot, descriptor),
            local,
            branches,
            result,
            exhaustive,
            line,
        )?;
    } else {
        return Err("a when over this type is not lowered yet".to_owned());
    }
    if let Some(scope) = subject_scope {
        let end = code.here();
        code.close_scope(scope, end);
    }
    code.free_temporaries(saved);
    Ok(result.unwrap_or("V").to_owned())
}

/// `when` over an `Int` subject. One constant is an `if`; two or more are a `tableswitch`, or a
/// `lookupswitch` when the constants are sparse (the table would be more than twice the cases).
fn int_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    slot: u16,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    subject_mark: Option<u32>,
) -> Result<(), String> {
    code.alias(temporary, slot, "I");
    // The `when`'s line, marked after a stacked subject: a single case's `nop` carries it (kotlinc's
    // `visitWhen` emits the `nop` for `IrStatementOrigin.WHEN`; the entry keeps it from cleanup).
    let mark_subject = |code: &mut Code<'a>, single: bool| {
        if let Some(line) = subject_mark {
            let mapped = code.map_line(line);
            code.line_mark(mapped);
            if single {
                code.op(op::NOP);
            }
        }
    };
    let mut cases: Vec<(i32, usize)> = Vec::new();
    let mut else_index = None;
    for (index, branch) in branches.iter().enumerate() {
        if branch.conditions.is_empty() {
            else_index = Some(index);
        }
        for condition in &branch.conditions {
            let value = case_value(condition, temporary)?;
            if !cases.iter().any(|(case, _)| *case == value) {
                cases.push((value, index));
            }
        }
    }
    let end = code.new_label();
    let else_label = code.new_label();
    let labels: Vec<usize> = branches.iter().map(|_| code.new_label()).collect();
    let mut reachable = vec![false; branches.len()];
    for (_, index) in &cases {
        reachable[*index] = true;
    }
    let last_reachable = reachable.iter().rposition(|&reached| reached);
    let exit_is_next = |index: usize| else_index.is_none() && Some(index) == last_reachable;

    // A subject left on the stack (`slot` is `u16::MAX`) is not loaded.
    let stacked = slot == u16::MAX;
    if cases.len() > 1 {
        if !stacked {
            code.load("I", slot);
        }
        mark_subject(code, false);
        let mut sorted: Vec<(i32, usize)> = cases
            .iter()
            .map(|&(value, index)| (value, labels[index]))
            .collect();
        sorted.sort_by_key(|&(value, _)| value);
        let low = sorted[0].0;
        let high = sorted[sorted.len() - 1].0;
        let range = i64::from(high) - i64::from(low) + 1;
        if range > 2 * sorted.len() as i64 {
            code.insn(Insn::LookupSwitch {
                default: else_label,
                keys: sorted.iter().map(|&(value, _)| value).collect(),
                labels: sorted.iter().map(|&(_, label)| label).collect(),
            });
        } else {
            let targets = (0..range)
                .map(|offset| {
                    let value = (i64::from(low) + offset) as i32;
                    sorted
                        .iter()
                        .find(|(case, _)| *case == value)
                        .map_or(else_label, |&(_, label)| label)
                })
                .collect();
            code.insn(Insn::TableSwitch {
                min: low,
                max: high,
                default: else_label,
                labels: targets,
            });
        }
        for (index, branch) in branches.iter().enumerate() {
            if !reachable[index] {
                continue;
            }
            code.mark(labels[index]);
            if !matches!(branch.body, Expr::Block { .. }) {
                code.line(branch.line);
            }
            when_branch(code, facades, &branch.body, result)?;
            if !ends_with_return(&branch.body) && !exit_is_next(index) {
                code.insn(Insn::Jump(op::GOTO, end));
            }
        }
        code.mark(else_label);
        if let Some(index) = else_index {
            if !matches!(branches[index].body, Expr::Block { .. }) {
                code.line(branches[index].line);
            }
            when_branch(code, facades, &branches[index].body, result)?;
        }
        code.mark(end);
    } else if let Some(&(value, index)) = cases.first() {
        if !stacked {
            code.load("I", slot);
        }
        mark_subject(code, true);
        if !matches!(branches[index].body, Expr::Block { .. }) {
            code.line(branches[index].line);
        }
        if value == 0 {
            code.insn(Insn::Jump(op::IFNE, else_label));
        } else {
            code.push_int(value);
            code.insn(Insn::Jump(op::IF_ICMPNE, else_label));
        }
        when_branch(code, facades, &branches[index].body, result)?;
        match else_index {
            Some(else_at) => {
                if !ends_with_return(&branches[index].body) {
                    code.insn(Insn::Jump(op::GOTO, end));
                }
                code.mark(else_label);
                if !matches!(branches[else_at].body, Expr::Block { .. }) {
                    code.line(branches[else_at].line);
                }
                when_branch(code, facades, &branches[else_at].body, result)?;
                code.mark(end);
            }
            None => code.mark(else_label),
        }
    } else if let Some(index) = else_index {
        code.line(branches[index].line);
        when_branch(code, facades, &branches[index].body, result)?;
    }
    Ok(())
}

/// The cases of a `when` over a non-null `String` subject that kotlinc lowers as a switch on the
/// subject's `hashCode()`: every condition is `subject == "constant"`, and the constants fall in
/// more than two hash buckets (fewer stay an `if` cascade). Each case is the constant and the index
/// of its branch, in condition order, a repeated constant kept only at its first branch.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:generatePrimitiveSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:StringSwitch.shouldOptimize
fn string_switch_cases(
    branches: &[kt_front::fir::WhenBranch<'_>],
    temporary: LocalId,
) -> Option<Vec<(String, usize)>> {
    let mut cases: Vec<(String, usize)> = Vec::new();
    for (index, branch) in branches.iter().enumerate() {
        for condition in &branch.conditions {
            let Ok(InstanceCheck::Equals(
                Expr::Const {
                    value: kt_front::fir::Constant::String(text),
                    ..
                },
                false,
            )) = instance_check(condition, temporary)
            else {
                return None;
            };
            if !cases.iter().any(|(case, _)| case == text) {
                cases.push((text.clone(), index));
            }
        }
    }
    let mut hashes: Vec<i32> = cases
        .iter()
        .map(|(text, _)| java_string_hash(text))
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    (hashes.len() > 2).then_some(cases)
}

/// `String.hashCode()`: `31 * h + c` over the UTF-16 units, wrapping.
fn java_string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// The order in which a `java.util.HashMap<Int, _>` built by inserting `keys` (distinct) in order
/// iterates them: by bucket (`(h ^ (h >>> 16)) & (capacity - 1)`, the capacity 16 doubled while the
/// size is above three quarters of it), then by insertion within a bucket (a resize keeps the order
/// of each bucket's split halves). Bins of eight or more keys, which `HashMap` turns into trees,
/// are not modelled.
fn java_hash_map_order(keys: &[i32]) -> Vec<usize> {
    let mut capacity: usize = 16;
    while keys.len() > capacity / 4 * 3 {
        capacity *= 2;
    }
    let bucket = |key: i32| {
        let hash = (key ^ ((key as u32) >> 16) as i32) as u32;
        hash as usize & (capacity - 1)
    };
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&index| bucket(keys[index]));
    order
}

/// `when` over a non-null `String` subject whose cases are constants in more than two hash buckets:
/// the subject's `hashCode()` switches to one bucket per hash, in the iteration order of kotlinc's
/// `HashMap` of the hashes; each bucket compares the subject with its constants (`String.equals`,
/// `ifne` to the branch) and then goes to the default. The branches follow, each with a `goto` to
/// the end, then the default (the `else` branch). The subject is read from a temporary, so a local
/// subject is copied first.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:StringSwitch.genSwitch
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:Switch.genBranchTargets
fn string_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    (mut slot, local): (u16, bool),
    branches: &[kt_front::fir::WhenBranch<'a>],
    cases: &[(String, usize)],
    result: Option<&str>,
) -> Result<(), String> {
    const STRING: &str = "Ljava/lang/String;";
    if local {
        code.load(STRING, slot);
        let copy = code.temporary(STRING);
        code.store(STRING, copy);
        slot = copy;
    }
    code.alias(temporary, slot, STRING);
    // The buckets: each hash with its constants, in case order.
    let mut buckets: Vec<(i32, Vec<(&str, usize)>)> = Vec::new();
    for (text, index) in cases {
        let hash = java_string_hash(text);
        match buckets.iter_mut().find(|(key, _)| *key == hash) {
            Some((_, strings)) => strings.push((text, *index)),
            None => buckets.push((hash, vec![(text, *index)])),
        }
    }
    let keys: Vec<i32> = buckets.iter().map(|(hash, _)| *hash).collect();
    let order = java_hash_map_order(&keys);
    let bucket_labels: Vec<usize> = buckets.iter().map(|_| code.new_label()).collect();
    let branch_labels: Vec<usize> = branches.iter().map(|_| code.new_label()).collect();
    let default = code.new_label();
    let end = code.new_label();

    code.load(STRING, slot);
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        "java/lang/String".to_owned(),
        "hashCode".to_owned(),
        "()I".to_owned(),
        false,
    ));
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/SwitchGenerator.kt:Switch.genIntSwitch
    let mut sorted: Vec<(i32, usize)> = order
        .iter()
        .map(|&bucket| (buckets[bucket].0, bucket_labels[bucket]))
        .collect();
    sorted.sort_by_key(|&(hash, _)| hash);
    let low = sorted[0].0;
    let high = sorted[sorted.len() - 1].0;
    let range = i64::from(high) - i64::from(low) + 1;
    if range > 2 * sorted.len() as i64 {
        code.insn(Insn::LookupSwitch {
            default,
            keys: sorted.iter().map(|&(hash, _)| hash).collect(),
            labels: sorted.iter().map(|&(_, label)| label).collect(),
        });
    } else {
        let labels = (0..range)
            .map(|offset| {
                let value = (i64::from(low) + offset) as i32;
                sorted
                    .iter()
                    .find(|(hash, _)| *hash == value)
                    .map_or(default, |&(_, label)| label)
            })
            .collect();
        code.insn(Insn::TableSwitch {
            min: low,
            max: high,
            default,
            labels,
        });
    }
    for &bucket in &order {
        code.mark(bucket_labels[bucket]);
        for &(text, index) in &buckets[bucket].1 {
            code.load(STRING, slot);
            code.insn(Insn::Ldc(Constant::String(text.to_owned())));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/String".to_owned(),
                "equals".to_owned(),
                "(Ljava/lang/Object;)Z".to_owned(),
                false,
            ));
            code.insn(Insn::Jump(op::IFNE, branch_labels[index]));
        }
        code.insn(Insn::Jump(op::GOTO, default));
    }
    let else_index = branches
        .iter()
        .position(|branch| branch.conditions.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        // A branch whose constants all came earlier is unreachable and left out.
        if branch.conditions.is_empty() || !cases.iter().any(|&(_, case)| case == index) {
            continue;
        }
        code.mark(branch_labels[index]);
        if !matches!(branch.body, Expr::Block { .. }) {
            code.line(branch.line);
        }
        when_branch(code, facades, &branch.body, result)?;
        if !ends_with_return(&branch.body) {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
    }
    code.mark(default);
    if let Some(index) = else_index {
        if !matches!(branches[index].body, Expr::Block { .. }) {
            code.line(branches[index].line);
        }
        when_branch(code, facades, &branches[index].body, result)?;
    }
    code.mark(end);
    Ok(())
}

/// `when` over a class subject: one `instanceof` check per branch, in order. The subject is copied
/// to a temporary only with two or more checks, as kotlinc does; each branch's line is set at its
/// check, and it jumps to the next check on failure. A branch ends with a `goto` to the end unless
/// it returns or falls into the end. An exhaustive `when` without `else` throws
/// `NoWhenBranchMatchedException` where the last check fails.
#[allow(clippy::too_many_arguments)]
fn instance_when<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    temporary: LocalId,
    (mut slot, descriptor): (u16, String),
    local: bool,
    branches: &[kt_front::fir::WhenBranch<'a>],
    result: Option<&str>,
    exhaustive: bool,
    line: u32,
) -> Result<(), String> {
    let checks: Vec<Vec<InstanceCheck<'_, 'a>>> = branches
        .iter()
        .map(|branch| {
            branch
                .conditions
                .iter()
                .map(|condition| instance_check(condition, temporary))
                .collect::<Result<_, _>>()
        })
        .collect::<Result<_, _>>()?;
    let check_count: usize = checks.iter().map(Vec::len).sum();
    if local && check_count >= 2 {
        code.load(&descriptor, slot);
        let copy = code.temporary(&descriptor);
        code.store(&descriptor, copy);
        slot = copy;
    }
    code.alias(temporary, slot, &descriptor);
    let end = code.new_label();
    let else_index = checks.iter().position(Vec::is_empty);
    let last_check = checks.iter().rposition(|check| !check.is_empty());
    for (index, branch) in branches.iter().enumerate() {
        if checks[index].is_empty() {
            continue;
        }
        let next = code.new_label();
        // A branch with several conditions jumps to its body at the first one that holds.
        let body = code.new_label();
        for (position, check) in checks[index].iter().enumerate() {
            // `null ->` is a jump on the subject's null test, on the branch's line before the
            // subject's load (derived from kotlinc output: `when (val b = f()) { null -> .. }`
            // has `ifnonnull`).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
            if let InstanceCheck::Equals(
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                },
                negated,
            ) = check
            {
                // A local subject read in place (`when (s)`) is loaded on the `when`'s line, and
                // the branch's line is at the jump (kotlinc's subject temporary, eliminated).
                if local && check_count == 1 {
                    code.line(line);
                    code.load(&descriptor, slot);
                    code.line(branch.line);
                } else {
                    if position == 0 {
                        code.line(branch.line);
                    }
                    code.load(&descriptor, slot);
                }
                let jump = match (checks[index].len() == 1, *negated) {
                    (true, false) => op::IFNONNULL,
                    (true, true) => op::IFNULL,
                    (false, false) => op::IFNULL,
                    (false, true) => op::IFNONNULL,
                };
                code.insn(Insn::Jump(
                    jump,
                    if checks[index].len() == 1 { next } else { body },
                ));
                continue;
            }
            if check_count == 1 {
                code.load(&descriptor, slot);
                code.line(branch.line);
            } else if position == 0 {
                code.line(branch.line);
                code.load(&descriptor, slot);
            } else {
                code.load(&descriptor, slot);
            }
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:Equals.invoke
            // (a `null` condition is a null check of the subject: `ifnonnull` to the next branch).
            if let InstanceCheck::Equals(
                Expr::Const {
                    value: kt_front::fir::Constant::Null,
                    ..
                },
                negated,
            ) = check
            {
                let to_next = if *negated { op::IFNULL } else { op::IFNONNULL };
                if checks[index].len() == 1 {
                    code.insn(Insn::Jump(to_next, next));
                } else {
                    let to_body = if *negated { op::IFNONNULL } else { op::IFNULL };
                    code.insn(Insn::Jump(to_body, body));
                }
                continue;
            }
            let negated = match check {
                InstanceCheck::Type(class, negated) => {
                    code.insn(Insn::Type(op::INSTANCEOF, class.clone()));
                    *negated
                }
                InstanceCheck::Equals(object, negated) => {
                    // A primitive constant is boxed before `areEqual` (derived from kotlinc output: `when (x: Any)
                    // { 1 -> .. }` is `Integer.valueOf(1)`, then `Intrinsics.areEqual`; probe p5).
                    let pushed = expression(code, facades, object)?;
                    crate::lambda::box_value(code, &pushed);
                    code.insn(Insn::Method(
                        op::INVOKESTATIC,
                        "kotlin/jvm/internal/Intrinsics".to_owned(),
                        "areEqual".to_owned(),
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
                        false,
                    ));
                    *negated
                }
            };
            if checks[index].len() == 1 {
                code.insn(Insn::Jump(if negated { op::IFNE } else { op::IFEQ }, next));
            } else {
                code.insn(Insn::Jump(if negated { op::IFEQ } else { op::IFNE }, body));
            }
        }
        if checks[index].len() > 1 {
            code.insn(Insn::Jump(op::GOTO, next));
            code.mark(body);
        }
        when_branch(code, facades, &branch.body, result)?;
        let falls_into_end = else_index.is_none() && Some(index) == last_check && !exhaustive;
        if !ends_with_return(&branch.body) && !falls_into_end {
            drop_branch_call_line(code, &branch.body);
            code.insn(Insn::Jump(op::GOTO, end));
        }
        code.mark(next);
    }
    match else_index {
        Some(index) => {
            if !matches!(branches[index].body, Expr::Block { .. }) {
                code.line(branches[index].line);
            }
            when_branch(code, facades, &branches[index].body, result)?;
        }
        None if exhaustive => {
            const NO_WHEN_BRANCH: &str = "kotlin/NoWhenBranchMatchedException";
            code.line(line);
            code.insn(Insn::Type(op::NEW, NO_WHEN_BRANCH.to_owned()));
            code.op(op::DUP);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                NO_WHEN_BRANCH.to_owned(),
                "<init>".to_owned(),
                "()V".to_owned(),
                false,
            ));
            code.op(op::ATHROW);
        }
        None => {}
    }
    code.mark(end);
    Ok(())
}

/// The JVM internal name of a class type, such as `Shape` or `java/lang/String`.
/// The name of a type as the message of a failed cast writes it (`java.net.HttpURLConnection`,
/// `org.http4k.lens.BiDiPathLens<OUT of org.http4k.lens.BiDiPathLensSpec>`).
fn kotlin_name(ty: &Type, code: &Code<'_>, facades: &Module<'_>) -> Result<String, String> {
    match ty {
        Type::Class {
            id, args, nullable, ..
        } => {
            let base = if id.package.is_empty() {
                format!("<root>.{}", id.relative)
            } else {
                format!("{}.{}", id.package, id.relative).replace('/', ".")
            };
            let mut text = base;
            if !args.is_empty() {
                text.push('<');
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        text.push_str(", ");
                    }
                    match arg {
                        TypeArg::Star => text.push('*'),
                        TypeArg::Type(variance, inner) => {
                            match variance {
                                Variance::In => text.push_str("in "),
                                Variance::Out => text.push_str("out "),
                                Variance::Invariant => {}
                            }
                            text.push_str(&kotlin_name(inner, code, facades)?);
                        }
                    }
                }
                text.push('>');
            }
            if *nullable {
                text.push('?');
            }
            Ok(text)
        }
        Type::Param { id, nullable, .. } => {
            let name = facades
                .type_param_name(*id)
                .unwrap_or_else(|| "T".to_owned());
            // A class of the root package is `<root>.C`, as kotlinc names it (`T of <root>.AKt.f`).
            let owner = if code.owner.is_empty() || code.owner.contains('/') {
                code.owner.replace(['/', '$'], ".")
            } else {
                format!("<root>.{}", code.owner.replace('$', "."))
            };
            let mut text = if owner.is_empty() {
                name
            } else {
                format!("{name} of {owner}")
            };
            if *nullable {
                text.push('?');
            }
            Ok(text)
        }
        Type::Flexible(lower, _) => kotlin_name(lower, code, facades),
        other => Err(format!("a cast to {other:?} is not lowered yet")),
    }
}

fn class_internal_name(ty: &Type) -> Result<String, String> {
    // A primitive type is tested as its wrapper: `x is Int` is `instanceof java/lang/Integer` (derived
    // from kotlinc output: `when (x) { is Int -> .. }` over an `Any` in fixture isprim15u9).
    let descriptor = descriptor(ty)?;
    let descriptor = crate::lambda::boxed(&descriptor);
    descriptor
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .map(str::to_owned)
        .ok_or_else(|| "a type check of a non-class type is not lowered yet".to_owned())
}

/// One `is` or `!is` condition on the subject temporary: the class checked, and whether negated.
/// A condition of a `when` over a class value: a type check, or an equality with an object.
enum InstanceCheck<'r, 'a> {
    /// `is C` (or `!is C` when negated).
    Type(String, bool),
    /// `== obj` (or `!=` when negated): `Intrinsics.areEqual` with the object.
    Equals(&'r Expr<'a>, bool),
}

fn instance_check<'r, 'a>(
    condition: &'r Expr<'a>,
    temporary: LocalId,
) -> Result<InstanceCheck<'r, 'a>, String> {
    match condition {
        Expr::TypeOp {
            operator,
            operand,
            target,
            ..
        } if matches!(&**operand, Expr::GetLocal { id, .. } if *id == temporary) => {
            let negated = match operator {
                kt_front::fir::TypeOperator::Is => false,
                kt_front::fir::TypeOperator::NotIs => true,
                _ => return Err("a when condition other than `is` is not lowered yet".to_owned()),
            };
            Ok(InstanceCheck::Type(class_internal_name(target)?, negated))
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(&**left, Expr::GetLocal { id, .. } if *id == temporary)
            && matches!(
                operator,
                kt_front::fir::EqualityOperator::Equals
                    | kt_front::fir::EqualityOperator::NotEquals
            ) =>
        {
            let negated = *operator == kt_front::fir::EqualityOperator::NotEquals;
            Ok(InstanceCheck::Equals(right, negated))
        }
        _ => Err(
            "a when condition other than a constant, a type check or an object is not lowered yet"
                .to_owned(),
        ),
    }
}

/// `if (condition) then else otherwise` as a value: each branch leaves its value on the stack, and
/// the `then` branch jumps to the end unless it does not complete (a `Nothing` branch).
/// A value returned for a declared class that is a supertype of the `if`'s own class (`String` for a
/// `CharSequence` return): the `if` takes the declared class as its result, so each branch is cast
/// to it before the merge, as kotlinc casts them (derived from kotlinc output: `if (c) s else f(s)`
/// returned as `CharSequence` has `checkcast CharSequence` at the end of both branches).
pub fn expression_returning<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    wanted: &str,
) -> Result<String, String> {
    if let Expr::If {
        condition,
        then,
        otherwise: Some(otherwise),
        ty,
        ..
    } = expr
        && !is_unit(ty)
        && wanted.starts_with('L')
        && wanted != OBJECT_DESCRIPTOR
        && let Ok(own) = descriptor(ty)
        && own.starts_with('L')
        && own != wanted
    {
        return if_value(code, facades, condition, then, otherwise, wanted);
    }
    expression(code, facades, expr)
}

fn if_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    then: &Expr<'a>,
    otherwise: &Expr<'a>,
    result: &str,
) -> Result<String, String> {
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    if !matches!(then, Expr::Block { .. }) {
        code.line(then.line());
    }
    code.branch_block = matches!(then, Expr::Block { .. });
    let reset_before = code.line_reset_at;
    let pushed = expression(code, facades, then);
    code.branch_block = false;
    let pushed = box_branch(code, pushed?, result, &then.ty());
    check_branch(&pushed, result)?;
    cast_generic_branch(code, facades, then, &pushed, result);
    let end = code.new_label();
    // An inline expansion that ends the `then` branch leaves kotlinc's last line unknown
    // (`lastLineNumber = -1`), so the `else` marks its line again even when it is the same line
    // (`if (..) payload.array().inputStream() else stream`, `elseline15s7`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
    let then_reset =
        code.line_reset_at != reset_before && code.line_reset_at == Some(code.line_count());
    if !is_nothing(&then.ty()) {
        // The line an inline call's expansion left for its value is not marked at the branch's
        // `goto`: kotlinc's `when` marks no line after a branch, so its next mark is the `else`'s
        // (derived from kotlinc output: `if (c) split(..).map(..) else listOf()`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
        // A source inline call without lambdas writes its line again after its expansion too.
        if (std::mem::take(&mut code.line_after_expansion) || is_source_expansion(facades, then))
            && let Some(last) = code.last_line()
        {
            code.drop_line_at_end(last);
        }
        code.insn(Insn::Jump(op::GOTO, end));
    }
    code.mark(else_label);
    if !matches!(otherwise, Expr::Block { .. }) {
        if then_reset {
            let mapped = code.map_line(otherwise.line());
            code.line_forced(mapped);
        } else {
            code.line(otherwise.line());
        }
    }
    // An `else if` is a branch of the same `when` in FIR (the raw FIR builder flattens the chain),
    // so its own branches are cast (derived from kotlinc output: `if (a) "x$v" else if (b) "y$v"
    // else "z$v"` returned as a `CharSequence` casts all three).
    if let Expr::If {
        condition,
        then,
        otherwise: Some(nested),
        ty,
        ..
    } = otherwise
        && !is_unit(ty)
    {
        if_value(code, facades, condition, then, nested, result)?;
        code.mark(end);
        return Ok(result.to_owned());
    }
    code.branch_block = matches!(otherwise, Expr::Block { .. });
    let pushed = expression(code, facades, otherwise);
    code.branch_block = false;
    let pushed = box_branch(code, pushed?, result, &otherwise.ty());
    check_branch(&pushed, result)?;
    cast_generic_branch(code, facades, otherwise, &pushed, result);
    // The line a source expansion writes again after itself is kotlinc's next mark, after the join:
    // it stays when the `else` is dead code (a folded constant condition).
    let again = match code.last_line() {
        Some(last) if is_source_expansion(facades, otherwise) => {
            let before = code.line_count();
            code.drop_line_at_end(last);
            (code.line_count() != before).then_some(last)
        }
        _ => None,
    };
    code.mark(end);
    if let Some(line) = again {
        code.line_forced(line);
    }
    Ok(result.to_owned())
}

/// Whether a value is a call of a source inline function without inlined lambdas, whose expansion
/// writes the call's line again at its end (`inline::expand`).
fn is_source_expansion(facades: &Module<'_>, value: &Expr<'_>) -> bool {
    matches!(value, Expr::Call { function, .. }
    if facades.inline(function).is_some()
        && !function.params.iter().any(|parameter| {
            crate::lambda::is_function_type(&parameter.ty) && !parameter.noinline
        }))
}

/// A branch of an `if` value whose stack type differs from the `if`'s non-`Object` result class
/// (a generic call returning `Object`, or a subclass like `Matched`/`NotMatched` for `RoutingResult`)
/// is cast to the `if`'s class at the end of the branch, as kotlinc casts it.
///
/// In a method with a reified marker, the value of an inline call with reified type parameters
/// keeps its cast to the result class too: kotlinc's redundant-cast elimination does not run there
/// (derived from kotlinc output: `if (caseSensitive) StringBiDiMappings.enum<T>() else ..` of
/// `Header.enum` casts each branch to `BiDiMapping`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/RedundantCheckCastElimination.kt:transform
fn cast_generic_branch(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    branch: &Expr<'_>,
    pushed: &str,
    result: &str,
) {
    let tail = match branch {
        Expr::Block { statements, .. } => match statements.last() {
            Some(Statement::Expr(expr)) => expr,
            _ => branch,
        },
        other => other,
    };
    if !is_nothing(&branch.ty())
        && !matches!(
            tail,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            }
        )
        && pushed.starts_with('L')
        && result.starts_with('L')
        && result != OBJECT_DESCRIPTOR
    {
        let reified = pushed == result
            && code.reified_marker
            && matches!(tail, Expr::Call { function, .. }
                if function.flags.inline
                    && function.type_params.iter().any(|param| facades.is_reified(*param)));
        if pushed == result && !reified {
            return;
        }
        // The kept cast has no line: kotlinc writes the line after an expansion at its next mark only
        // (`markLineNumberAfterInlineIfNeeded`), the `else`'s.
        if reified && let Some(last) = code.last_line() {
            code.drop_line_at_end(last);
        }
        code.insn(Insn::Type(
            op::CHECKCAST,
            result[1..result.len() - 1].to_owned(),
        ));
    }
}

/// A primitive branch of an `if` value of a reference type (`if (c) null else s.length` of `Int?`)
/// is boxed, as kotlinc coerces each branch to the `if`'s type; a value class by its `box-impl`
/// (`if (c) null else Duration.parse(s)`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
fn box_branch(code: &mut Code<'_>, pushed: String, result: &str, ty: &Type) -> String {
    if !pushed.starts_with(['L', '[']) && pushed != "V" && result.starts_with('L') {
        box_for(code, &pushed, ty)
    } else {
        pushed
    }
}

/// The branches of an `if` or a `when` value have the same type, or both are references.
fn check_branch(pushed: &str, result: &str) -> Result<(), String> {
    if pushed == "V" || pushed == result || (pushed.starts_with('L') && result.starts_with('L')) {
        Ok(())
    } else {
        Err("the branches of an if have different types".to_owned())
    }
}

/// `if (condition) then else otherwise` as a statement. The condition jumps to the `else` (or the
/// end) on its negation; the `then` branch ends with a `goto` unless it returns.
fn if_statement<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    then: &Expr<'a>,
    otherwise: Option<&Expr<'a>>,
) -> Result<(), String> {
    let else_label = code.new_label();
    jump(code, facades, condition, else_label, false)?;
    branch(code, facades, then)?;
    match otherwise {
        Some(otherwise) => {
            let end = code.new_label();
            if !ends_with_return(then) {
                code.insn(Insn::Jump(op::GOTO, end));
            }
            code.mark(else_label);
            branch(code, facades, otherwise)?;
            code.mark(end);
        }
        None => code.mark(else_label),
    }
    Ok(())
}

/// Whether a comparison's operands are not primitives, so that it is the `compareTo` call of the
/// left operand (`Duration`'s `compareTo`, a `String`'s) rather than an `int` comparison.
fn is_object_comparison(left: &Expr<'_>, compare_to: &Option<Rc<FunctionSymbol<'_>>>) -> bool {
    compare_to.is_some()
        && (is_value_class_type(&left.ty())
            || !matches!(
                descriptor(&left.ty()).as_deref(),
                Ok("I" | "Z" | "C" | "B" | "S" | "J" | "F" | "D")
            ))
}

/// Unboxes the wrapper on the stack to the primitive `wanted` (`Boolean` to `Z`).
fn unbox_wrapper<'a>(code: &mut Code<'a>, wanted: &str) -> String {
    let (wrapper, method) = match wanted {
        "I" => ("java/lang/Integer", "intValue"),
        "Z" => ("java/lang/Boolean", "booleanValue"),
        "C" => ("java/lang/Character", "charValue"),
        "J" => ("java/lang/Long", "longValue"),
        "D" => ("java/lang/Double", "doubleValue"),
        // Each primitive has its wrapper's accessor (`Short.shortValue` for a `kotlin/Short?` smart cast, row
        // 15u12d; derived from kotlinc output, fixture `nullsmart15u12d`).
        "S" => ("java/lang/Short", "shortValue"),
        "B" => ("java/lang/Byte", "byteValue"),
        _ => ("java/lang/Float", "floatValue"),
    };
    code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper.to_owned(),
        method.to_owned(),
        format!("(){wanted}"),
        false,
    ));
    wanted.to_owned()
}

/// Boxes a primitive pushed for a value of type `ty`: a value class is boxed by its `box-impl`, any
/// other type by its wrapper.
pub fn box_for<'a>(code: &mut Code<'a>, pushed: &str, ty: &Type) -> String {
    if let Type::Class { id, .. } = ty
        && value_class_underlying(id).as_deref() == Some(pushed)
    {
        let class = id.internal_name();
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.clone(),
            "box-impl".to_owned(),
            format!("({pushed})L{class};"),
            false,
        ));
        return format!("L{class};");
    }
    crate::lambda::box_value(code, pushed)
}

/// The `compareTo` call of a comparison of objects: the left operand is its receiver, and it yields
/// the `int` that the comparison tests against zero.
fn compare_call<'a>(
    left: &Expr<'a>,
    right: &Expr<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    line: u32,
) -> Expr<'a> {
    Expr::Call {
        function: Rc::clone(function),
        dispatch: Some(Box::new(left.clone())),
        extension: None,
        type_args: Vec::new(),
        args: vec![Argument::Value(right.clone())],
        safe: false,
        ty: Type::int(),
        line,
        end_line: line,
    }
}

/// A branch of an `if`: a block's statements, or one expression as a statement.
/// A comparison as a value: `1` when it holds and `0` when it does not, by the jumps of the
/// condition (a false comparison jumps to the `0`).
fn condition_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    use kt_front::fir::EqualityOperator as Eq;
    if let Some(holds) = constant_comparison(expr, facades) {
        code.push_int(i32::from(holds));
        return Ok("Z".to_owned());
    }
    if let Expr::Call {
        function,
        dispatch: Some(range),
        args,
        ..
    } = expr
        && int_range_contains(function.name.as_ref(), range, args).is_some()
    {
        let (value, low, high) =
            int_range_contains(function.name.as_ref(), range, args).expect("checked by the guard");
        return int_range_value(code, facades, value, low, high);
    }
    // A `double` or `float` `==` is itself the value: the boolean that the compare makes, as kotlinc
    // has it (the `if` and the `!=` jump on that boolean instead).
    if let Expr::Equality {
        operator: Eq::Equals,
        left,
        right,
        ..
    } = expr
        && matches!(descriptor(&left.ty()).as_deref(), Ok("D" | "F"))
    {
        let descriptor = operands(code, facades, left, right)?;
        let compare = wide_compare(&descriptor, false).ok_or_else(|| {
            "a comparison of other types is not lowered yet (row 15r44f)".to_owned()
        })?;
        let unequal = code.new_label();
        let done = code.new_label();
        code.op(compare);
        code.insn(Insn::Jump(op::IFNE, unequal));
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, done));
        code.mark(unequal);
        code.push_int(0);
        code.mark(done);
        return Ok("Z".to_owned());
    }
    let when_false = code.new_label();
    let end = code.new_label();
    jump(code, facades, expr, when_false, false)?;
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(when_false);
    code.push_int(0);
    code.mark(end);
    Ok("Z".to_owned())
}

fn branch<'a>(code: &mut Code<'a>, facades: &Module<'a>, expr: &Expr<'a>) -> Result<(), String> {
    match expr {
        Expr::Block { statements, .. } => {
            let scope = code.open_scope();
            // The last statement of a branch is its value: a wide inline result is boxed there.
            match statements.split_last() {
                Some((last @ Statement::Expr(value), rest)) if is_wide_inline_call(value) => {
                    block_statements(code, facades, rest)?;
                    code.boxed_branch = true;
                    let lowered = statement(code, facades, last);
                    code.boxed_branch = false;
                    lowered?;
                }
                _ => block_statements(code, facades, statements)?,
            }
            let end = code.here();
            code.close_scope(scope, end);
            Ok(())
        }
        // A `Unit` branch of an `if` statement that nothing uses writes no instruction (row 15r19q5).
        other if is_unit_object(other) => Ok(()),
        other => {
            let boxed = is_wide_inline_call(other);
            code.statement_call = boxed;
            code.boxed_branch = boxed;
            let pushed = expression(code, facades, other);
            code.statement_call = false;
            code.boxed_branch = false;
            let pushed = pushed?;
            discard(code, &pushed);
            if matches!(other, Expr::Call { .. }) && is_nothing(&other.ty()) {
                nothing_value_exception(code);
            }
            Ok(())
        }
    }
}

/// An inline call whose `Long` or `Double` value is a branch's value: kotlinc boxes it, as the
/// branch's type is a reference (`ifuse15s7i`: `use { it.available().toLong() }` in an `else`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
fn is_wide_inline_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if function.flags.inline)
        && matches!(descriptor(&expr.ty()).as_deref(), Ok("J" | "D"))
}

/// The `Unit` object, which has no effect when its value is not used.
pub(crate) fn is_unit_object(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Object { class, companion_of: None, .. } if class.internal_name() == "kotlin/Unit")
}

/// Drops a value that nothing uses: `pop`, or `pop2` for a long or double.
fn discard<'a>(code: &mut Code<'a>, descriptor: &str) {
    match descriptor {
        "V" => {}
        "J" | "D" => code.op(op::POP2),
        _ => code.op(op::POP),
    }
}

pub(crate) fn ends_with_return<'a>(expr: &Expr<'a>) -> bool {
    match expr {
        Expr::Return { .. } | Expr::Throw { .. } => true,
        Expr::Call { .. } if is_nothing(&expr.ty()) => true,
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if ends_with_return(last))
        }
        _ => false,
    }
}

/// Jumps to `label` when the condition is `when_true`, and falls through otherwise. Comparisons of
/// `Int` and `Boolean` values are one `if_icmp`; `&&` and `||` jump as kotlinc does.
/// The bounds of an `Int` range literal `lo..hi`, when the range is one.
/// The value and bounds of `x in lo..hi` on `Int`s (`contains` of a `rangeTo` of `Int`s with one `Int` argument).
fn int_range_contains<'r, 'a>(
    name: &str,
    range: &'r Expr<'a>,
    args: &'r [Argument<'a>],
) -> Option<(&'r Expr<'a>, &'r Expr<'a>, &'r Expr<'a>)> {
    if name != "contains" {
        return None;
    }
    let [Argument::Value(value)] = args else {
        return None;
    };
    let (low, high) = int_range_bounds(range)?;
    Some((value, low, high))
}

/// The `Int` constant of an expression.
fn int_constant(expr: &Expr<'_>) -> Option<i32> {
    match expr {
        Expr::Const {
            value: kt_front::fir::Constant::Int(value),
            ..
        } => Some(*value),
        Expr::Const {
            value: kt_front::fir::Constant::Char(value),
            ..
        } => Some(i32::from(*value)),
        _ => None,
    }
}

/// `x in lo..hi` on `Int`s as a value, as kotlinc makes it: `lo` is above `x` (`if_icmpgt`) or `x` is
/// above `hi` (`if_icmpgt`, or `x >= hi + 1` for a constant `hi`) gives `0`, else `1`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/RangeContainsLowering.kt (derived from kotlinc output: `h`, `m`, `n`)
fn int_range_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    value: &Expr<'a>,
    low: &Expr<'a>,
    high: &Expr<'a>,
) -> Result<String, String> {
    // A value that is not a local is computed once, into a temporary read by both comparisons.
    // A receiver of the function (`this in 'a'..'z'` in a `Char` extension) is a parameter too.
    let temporary = if matches!(value, Expr::GetLocal { .. })
        || (matches!(value, Expr::This { .. }) && !code.is_lambda)
    {
        None
    } else {
        let pushed = expression(code, facades, value)?;
        if pushed != "I" && pushed != "C" {
            return Err(
                "a range check of a value that is not an Int is not lowered yet (row 15r35aq10)"
                    .to_owned(),
            );
        }
        let slot = code.temporary("I");
        code.store("I", slot);
        Some(slot)
    };
    let push_value = |code: &mut Code<'a>| -> Result<(), String> {
        match temporary {
            Some(slot) => {
                code.load("I", slot);
                Ok(())
            }
            None => expression(code, facades, value).map(|_| ()),
        }
    };
    let below = code.new_label();
    let above = code.new_label();
    let end = code.new_label();
    expression(code, facades, low)?;
    push_value(code)?;
    code.insn(Insn::Jump(op::IF_ICMPGT, below));
    push_value(code)?;
    match int_constant(high) {
        Some(bound) if bound < i32::MAX && bound + 1 == 0 => {
            code.insn(Insn::Jump(op::IFGE, above));
        }
        Some(bound) if bound < i32::MAX => {
            code.push_int(bound + 1);
            code.insn(Insn::Jump(op::IF_ICMPGE, above));
        }
        _ => {
            expression(code, facades, high)?;
            code.insn(Insn::Jump(op::IF_ICMPGT, above));
        }
    }
    code.push_int(1);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(above);
    code.push_int(0);
    code.insn(Insn::Jump(op::GOTO, end));
    code.mark(below);
    code.push_int(0);
    code.mark(end);
    Ok("Z".to_owned())
}

fn int_range_bounds<'r, 'a>(range: &'r Expr<'a>) -> Option<(&'r Expr<'a>, &'r Expr<'a>)> {
    match range {
        Expr::Call {
            function,
            dispatch: Some(low),
            args,
            ..
        // A `Char` range (`c in 'a'..'z'`) is compared as `int`s, as an `Int` range is.
        } if function.name == "rangeTo"
            && matches!(descriptor(&low.ty()).as_deref(), Ok("I" | "C"))
            && matches!(args.as_slice(), [Argument::Value(high)] if descriptor(&high.ty()) == descriptor(&low.ty())) =>
        {
            let [Argument::Value(high)] = args.as_slice() else {
                return None;
            };
            Some((&**low, high))
        }
        _ => None,
    }
}

/// The right operand of `&&`/`||` that starts with a read of a local marks the read's line, as
/// kotlinc's `visitGetValue` does (`a.all { } &&\n b.all { }` marks the second line at `aload b`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitGetValue
fn mark_operand_read(code: &mut Code<'_>, operand: &Expr<'_>) {
    if let Some(start) = reads_local_first(operand) {
        code.line(start);
    }
}

/// A jump on the right operand of `&&` or `||`. A `Boolean` constant there is not tested: it jumps
/// when its value is the one the jump is taken on, and falls through otherwise (kotlinc's
/// `b && true` is `ifeq; iconst_1`, not `iconst_1; ifeq`; derived from kotlinc output, fixtures
/// platop15r35aq8 and `andconst15r35aq8`).
fn jump_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    if let Expr::Const {
        value: kt_front::fir::Constant::Boolean(value),
        ..
    } = operand
    {
        if *value == when_true {
            code.insn(Insn::Jump(op::GOTO, label));
        }
        return Ok(());
    }
    jump(code, facades, operand, label, when_true)
}

fn jump<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    condition: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::{ComparisonOperator as Cmp, EqualityOperator as Eq};
    // A comparison of two constants is a constant: kotlinc folds it, so the jump is a `goto` or nothing.
    if let Some(holds) =
        constant_comparison(condition, facades).or_else(|| primitive_null_test(condition))
    {
        if holds == when_true {
            code.insn(Insn::Jump(op::GOTO, label));
        }
        return Ok(());
    }
    // An equality or a comparison is a call in kotlinc's IR, which marks the line it starts on
    // (`a &&\n status == other.status` marks the second line).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitCall
    if let Expr::Equality { left, .. } | Expr::Comparison { left, .. } = condition
        && left.line() != 0
    {
        code.line(left.line());
    }
    match condition {
        // `a?.f() == v` is a value that kotlinc materializes, then tests with `ifeq`/`ifne`.
        Expr::Equality {
            operator: Eq::Equals,
            left,
            right,
            line,
        } if is_safe_primitive_equality(left, right) => {
            safe_primitive_equality(code, facades, left, right, *line)?;
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        // `x in lo..hi` on `Int`s is a value that kotlinc materializes, then tests with `ifeq`/`ifne`.
        Expr::Call {
            function,
            dispatch: Some(range),
            args,
            ..
        } if int_range_contains(function.name.as_ref(), range, args).is_some() => {
            condition_value(code, facades, condition)?;
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        Expr::Comparison {
            operator,
            left,
            right,
            compare_to,
            line,
        } if (is_int_zero(right) && is_int_typed(left))
            || is_object_comparison(left, compare_to) =>
        {
            match compare_to {
                Some(function) if is_object_comparison(left, compare_to) => {
                    let call = compare_call(left, right, function, *line);
                    expression(code, facades, &call)?;
                }
                _ => {
                    let operand = expression(code, facades, left)?;
                    unbox_erased_operand(code, left, operand)?;
                    // The comparison is a call that kotlinc marks at its jump, after an operand that
                    // expanded inline (`if (c.code > 0)` has `line 9: 1` at the `ifle`).
                    if *line != 0 && expands_inline(left) {
                        let mapped = code.map_line(*line);
                        code.line_mark(mapped);
                    }
                }
            }
            let opcode = match (operator, when_true) {
                (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IFLT,
                (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IFGE,
                (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IFGT,
                (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IFLE,
            };
            code.insn(Insn::Jump(opcode, label));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if is_int_zero(right)
            && is_int_typed(left)
            && platform_wrapper_primitive(left).is_none() =>
        {
            let operand = expression(code, facades, left)?;
            unbox_erased_operand(code, left, operand)?;
            let equal = matches!(operator, Eq::Equals | Eq::Identity);
            let jump_when_zero = equal == when_true;
            code.insn(Insn::Jump(
                if jump_when_zero { op::IFEQ } else { op::IFNE },
                label,
            ));
            Ok(())
        }
        Expr::Comparison {
            operator,
            left,
            right,
            ..
        } => {
            let descriptor = operands(code, facades, left, right)?;
            // The comparison is a call: its line (where it starts) is marked again at its jump,
            // after operands on other lines (`a.seconds > b(\n ..\n).seconds`; derived from kotlinc
            // output, `letelvis15s4`).
            let start = expr_start_line(left);
            let mark_again = |code: &mut Code<'a>| {
                if start != 0 {
                    let mapped = code.map_line(start);
                    code.line_mark(mapped);
                }
            };
            if let Some(compare) = wide_compare(
                &descriptor,
                matches!(operator, Cmp::Greater | Cmp::GreaterOrEqual),
            ) {
                code.op(compare);
                mark_again(code);
                let opcode = match (operator, when_true) {
                    (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IFLT,
                    (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IFGE,
                    (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IFGT,
                    (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IFLE,
                };
                code.insn(Insn::Jump(opcode, label));
                return Ok(());
            }
            let operator = match (operator, when_true) {
                (Cmp::Less, true) | (Cmp::GreaterOrEqual, false) => op::IF_ICMPLT,
                (Cmp::Less, false) | (Cmp::GreaterOrEqual, true) => op::IF_ICMPGE,
                (Cmp::Greater, true) | (Cmp::LessOrEqual, false) => op::IF_ICMPGT,
                (Cmp::Greater, false) | (Cmp::LessOrEqual, true) => op::IF_ICMPLE,
            };
            mark_again(code);
            code.insn(Insn::Jump(operator, label));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if (is_reference_operand(left) && is_reference_operand(right))
            || is_mixed_equality(left, right) =>
        {
            reference_equality(code, facades, *operator, left, right, label, when_true)
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && platform_wrapper_primitive(left).is_some()
            && platform_wrapper_primitive(right).is_some() =>
        {
            // Two platform values are compared as objects: `Intrinsics.areEqual` (derived from kotlinc output,
            // fixture platop15r35aq8: `ai(n) == ai(n)` is `invokestatic ai; invokestatic areEqual`).
            platform_object_equality(code, facades, left, right)?;
            let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } if matches!(operator, Eq::Equals | Eq::NotEquals)
            && platform_equality_primitive(left, right).is_some() =>
        {
            platform_equality(code, facades, *operator, left, right, label, when_true)
        }
        Expr::Equality {
            operator,
            left,
            right,
            ..
        } => {
            let first = expression(code, facades, left)?;
            // A platform local (`val a = ai(n)`) is typed as its primitive but stored as its wrapper: it is
            // tested for `null` and unboxed, as kotlinc has it (fixture platop15r35aq8). A smart cast is not one.
            if matches!(operator, Eq::Equals | Eq::NotEquals)
                && let Ok(prim) = descriptor(&left.ty())
                && matches!(prim.as_str(), "I" | "J")
                && !matches!(
                    &**left,
                    Expr::TypeOp {
                        operator: kt_front::fir::TypeOperator::SmartCast,
                        ..
                    }
                )
                && first == crate::lambda::boxed(&prim)
                && descriptor(&right.ty()).is_ok_and(|d| d == prim)
                && !matches!(right.ty(), Type::Flexible(..))
            {
                return platform_left_tail(
                    code, facades, *operator, &first, &prim, right, label, when_true,
                );
            }
            let descriptor = operands_after(code, facades, left, first, right)?;
            let equal = matches!(operator, Eq::Equals | Eq::Identity);
            let jump_when_equal = equal == when_true;
            if descriptor == "J" {
                code.op(op::LCMP);
                code.insn(Insn::Jump(
                    if jump_when_equal { op::IFEQ } else { op::IFNE },
                    label,
                ));
                return Ok(());
            }
            if let Some(compare) = wide_compare(&descriptor, false) {
                // kotlinc has the equality as a value, `1` or `0`, and jumps on that value.
                let unequal = code.new_label();
                let done = code.new_label();
                code.op(compare);
                code.insn(Insn::Jump(op::IFNE, unequal));
                code.push_int(1);
                code.insn(Insn::Jump(op::GOTO, done));
                code.mark(unequal);
                code.push_int(0);
                code.mark(done);
                code.insn(Insn::Jump(
                    if equal == when_true {
                        op::IFNE
                    } else {
                        op::IFEQ
                    },
                    label,
                ));
                return Ok(());
            }
            code.insn(Insn::Jump(
                if jump_when_equal {
                    op::IF_ICMPEQ
                } else {
                    op::IF_ICMPNE
                },
                label,
            ));
            Ok(())
        }
        Expr::Call {
            function,
            dispatch: Some(operand),
            args,
            ..
        } if args.is_empty()
            && function.name == "not"
            && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/Boolean") =>
        {
            jump(code, facades, operand, label, !when_true)
        }
        Expr::And { left, right, .. } if !when_true => {
            jump(code, facades, left, label, false)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, false)
        }
        Expr::Or { left, right, .. } if when_true => {
            jump(code, facades, left, label, true)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, true)
        }
        Expr::And { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, false)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, true)?;
            code.mark(skip);
            Ok(())
        }
        Expr::Or { left, right, .. } => {
            let skip = code.new_label();
            jump(code, facades, left, skip, true)?;
            mark_operand_read(code, right);
            jump_operand(code, facades, right, label, false)?;
            code.mark(skip);
            Ok(())
        }
        Expr::TypeOp {
            operator,
            operand,
            target,
            ..
        } if matches!(
            operator,
            kt_front::fir::TypeOperator::Is | kt_front::fir::TypeOperator::NotIs
        ) =>
        {
            let negated = matches!(operator, kt_front::fir::TypeOperator::NotIs);
            instance_test(code, facades, operand, target)?;
            code.insn(Insn::Jump(
                if when_true != negated {
                    op::IFNE
                } else {
                    op::IFEQ
                },
                label,
            ));
            Ok(())
        }
        other => {
            code.in_condition = matches!(other, Expr::Call { .. });
            let descriptor = expression(code, facades, other);
            code.in_condition = false;
            let mut descriptor = descriptor?;
            // A platform `Boolean!` call (`b()` of `fun b() = java.lang.Boolean.valueOf(true)`) is read with
            // `booleanValue`, with no null check (derived from kotlinc output, row 15r35aq7).
            if descriptor == crate::lambda::boxed("Z") {
                unbox_wrapper(code, "Z");
                descriptor = "Z".to_owned();
            }
            if descriptor != "Z" {
                return Err(
                    "a condition that is not Boolean is not lowered yet (row 15r35aq7)".to_owned(),
                );
            }
            code.insn(Insn::Jump(
                if when_true { op::IFNE } else { op::IFEQ },
                label,
            ));
            Ok(())
        }
    }
}

/// `x is T` as a Boolean on the stack: `instanceof`, and for a nullable `T` a `null` is a match, as
/// kotlinc tests it (`dup; ifnonnull; pop; iconst_1`).
fn instance_test<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    target: &Type,
) -> Result<(), String> {
    let pushed = expression(code, facades, operand)?;
    if !pushed.starts_with('L') {
        return Err("a type check of a primitive value is not lowered yet".to_owned());
    }
    // A call's erased result is tested as it is: kotlinc does not cast it to the call's type first
    // (`f(it) is Matched` on a `Function1.invoke` result).
    if matches!(operand, Expr::Call { .. }) {
        code.drop_checkcast();
    }
    match reified_operand(code, facades, target) {
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processReifyMarker
        // (operation 3 is `IS`, the marker names the parameter; `instanceof Object` stays until inlining).
        Some(ReifiedOperand::Marker(name)) => {
            emit_reified_marker(code, 3, &name);
            code.insn(Insn::Type(op::INSTANCEOF, "java/lang/Object".to_owned()));
            return Ok(());
        }
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:generateIsCheck
        // (derived from kotlinc output: a nullable argument tests `null` first, as `dup; ifnull; pop; iconst_1`).
        Some(ReifiedOperand::Bound(argument)) => {
            let class = bound_class(&argument)?;
            if is_nullable(&argument) {
                let otherwise = code.new_label();
                let end = code.new_label();
                code.op(op::DUP);
                code.insn(Insn::Jump(op::IFNULL, otherwise));
                code.insn(Insn::Type(op::INSTANCEOF, class));
                code.insn(Insn::Jump(op::GOTO, end));
                code.mark(otherwise);
                code.op(op::POP);
                code.push_int(1);
                code.mark(end);
            } else {
                code.insn(Insn::Type(op::INSTANCEOF, class));
            }
            return Ok(());
        }
        None => {}
    }
    let class = class_internal_name(target)?;
    if is_nullable(target) {
        let non_null = code.new_label();
        let end = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, non_null));
        code.op(op::POP);
        code.push_int(1);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(non_null);
        code.insn(Insn::Type(op::INSTANCEOF, class));
        code.mark(end);
    } else {
        code.insn(Insn::Type(op::INSTANCEOF, class));
    }
    Ok(())
}

/// The target of an `is`, `as` or `as?` on a reified type parameter.
enum ReifiedOperand {
    /// The function is compiled on its own: kotlinc's marker names the parameter, and the check is of
    /// `Object` until the function is inlined.
    Marker(String),
    /// The function is inlined with this type argument: the check is of its class.
    Bound(Type),
}

/// The reified type parameter of an `is`/`as` target, or `None` for a type that is not reified (an
/// unchecked `as T` of a non-reified `T` stays as it was).
fn reified_operand(code: &Code<'_>, facades: &Module<'_>, target: &Type) -> Option<ReifiedOperand> {
    let Type::Param { id, .. } = target else {
        return None;
    };
    let name_of = |param: &TypeParamId| {
        code.type_names
            .iter()
            .find(|(p, _)| p == param)
            .map_or_else(|| "T".to_owned(), |(_, name)| name.clone())
    };
    match code
        .reified
        .iter()
        .find(|(param, _)| param == id)
        .map(|(_, arg)| arg.clone())
    {
        // A reified parameter of the function being compiled, forwarded to the inlined call (`enum<T>()`).
        Some(Type::Param { id: outer, .. }) if facades.is_reified(outer) => {
            Some(ReifiedOperand::Marker(name_of(&outer)))
        }
        Some(argument @ Type::Class { .. }) => Some(ReifiedOperand::Bound(argument)),
        Some(_) => None,
        None if facades.is_reified(*id) => Some(ReifiedOperand::Marker(name_of(id))),
        None => None,
    }
}

/// `reifiedOperationMarker(operation, name)`: the operation id (`AS` 1, `SAFE_AS` 2, `IS` 3), then the
/// parameter's name (kotlinc's `ReifiedTypeInliner.kt:processReifyMarker`).
fn emit_reified_marker(code: &mut Code<'_>, operation: i32, name: &str) {
    code.push_int(operation);
    code.reified_marker = true;
    code.insn(Insn::Ldc(Constant::String(name.to_owned())));
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "reifiedOperationMarker".to_owned(),
        "(ILjava/lang/String;)V".to_owned(),
        false,
    ));
}

/// The name of the `Class` constant of a class literal of a type: a primitive is its wrapper, and a value
/// class is its own class.
pub(crate) fn class_literal_name(argument: &Type) -> Result<String, String> {
    match argument {
        Type::Class { id, .. } if value_class_underlying(id).is_some() => Ok(id.internal_name()),
        _ => Ok(class_constant_name(&descriptor(argument)?)),
    }
}

/// The class of a reified type argument: a primitive is its wrapper (`Int` is `java/lang/Integer`).
pub(crate) fn bound_class(argument: &Type) -> Result<String, String> {
    let descriptor = descriptor(argument)?;
    if descriptor.starts_with('L') {
        class_internal_name(argument)
    } else {
        Ok(class_constant_name(&descriptor))
    }
}

/// The check of an inlined `as` (`safe` false) or `as?` (`safe` true) to a reified type argument's class:
/// `as` throws on `null` for a non-null argument, `as?` pushes `null` for a value that is not one (derived
/// from kotlinc output; the exception's message names the type).
fn reified_cast(
    code: &mut Code<'_>,
    facades: &Module<'_>,
    argument: &Type,
    safe: bool,
) -> Result<(), String> {
    let class = bound_class(argument)?;
    if safe {
        let found = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Type(op::INSTANCEOF, class.clone()));
        code.insn(Insn::Jump(op::IFNE, found));
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(found);
    } else if !is_nullable(argument) {
        let found = code.new_label();
        let message = format!(
            "null cannot be cast to non-null type {}",
            kotlin_name(argument, code, facades)?
        );
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, found));
        code.insn(Insn::Type(
            op::NEW,
            "java/lang/NullPointerException".to_owned(),
        ));
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(message)));
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            "java/lang/NullPointerException".to_owned(),
            "<init>".to_owned(),
            "(Ljava/lang/String;)V".to_owned(),
            false,
        ));
        code.op(op::ATHROW);
        code.mark(found);
    }
    code.insn(Insn::Type(op::CHECKCAST, class));
    Ok(())
}

/// Whether an operand of an equality is a reference: a class value, or the `null` constant.
/// A `==` of a reference and a primitive value (`Boolean?` and `true`): the primitive is boxed to
/// compare with `Intrinsics.areEqual`, as the reference is.
fn is_mixed_equality(left: &Expr<'_>, right: &Expr<'_>) -> bool {
    let primitive = |expr: &Expr<'_>| matches!(descriptor(&expr.ty()), Ok(d) if !d.starts_with('L') && d != "V");
    (is_reference_operand(left) && primitive(right))
        || (primitive(left) && is_reference_operand(right))
}

/// An operand of a reference equality: a primitive is boxed to its type's wrapper.
fn reference_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<(), String> {
    let pushed = expression(code, facades, expr)?;
    if !pushed.starts_with('L') {
        box_for(code, &pushed, &expr.ty());
    }
    Ok(())
}

fn is_reference_operand(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) || matches!(descriptor(&expr.ty()), Ok(d) if d.starts_with('L'))
}

/// Whether an operand of an equality is the `null` constant.
fn is_null_constant(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    )
}

/// An expression pushed as a platform local's wrapper when it is one (a template part, a `toString()`
/// receiver): kotlinc does not unbox a platform local there, so `"$x"` appends the `Object`.
fn expression_keeping_wrapper<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
) -> Result<String, String> {
    code.keep_platform_wrapper = matches!(expr, Expr::GetLocal { .. });
    let pushed = expression(code, facades, expr);
    code.keep_platform_wrapper = false;
    pushed
}

/// Two platform values compared as objects: both are pushed as their wrappers, then `Intrinsics.areEqual`
/// (derived from kotlinc output, fixture platop15r35aq8: `ai(n) == ai(n)` is `invokestatic ai;
/// invokestatic areEqual`). A local keeps its wrapper, as its `null` is the compared value.
fn platform_object_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
) -> Result<(), String> {
    for value in [left, right] {
        code.keep_platform_wrapper = matches!(value, Expr::GetLocal { .. });
        let pushed = expression(code, facades, value);
        code.keep_platform_wrapper = false;
        let pushed = pushed?;
        if !pushed.starts_with('L') {
            box_for(code, &pushed, &value.ty());
        }
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    Ok(())
}

/// A platform `Int!` operand read as its primitive (`ai(n)` of `Int`, or `Long!`): a wrapper pushed for it
/// is unboxed with the wrapper's accessor. An argument is checked under the call's text first (kotlinc:
/// `dup; ldc "ai(...)"; checkNotNullExpressionValue; checkcast Number; intValue`); a receiver is not
/// (`ai(n).toDouble()` is `intValue; i2d`). Derived from kotlinc output (fixtures platop15r35aq8,
/// platop15r35aq9). A platform operand without a check text is an error, not wrong bytes.
pub(crate) fn unbox_platform_operand<'a>(
    code: &mut Code<'a>,
    pushed: String,
    operand: &Expr<'a>,
    wanted: &str,
    check: bool,
) -> Result<String, String> {
    if pushed != crate::lambda::boxed(wanted) {
        return Ok(pushed);
    }
    if !matches!(operand.ty(), Type::Flexible(..)) {
        return Ok(unbox_wrapper(code, wanted));
    }
    if check {
        let text = platform_text(operand).ok_or_else(|| {
            "a platform value of this shape is not lowered yet (row 15r35aq17)".to_owned()
        })?;
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
        return crate::lambda::unbox_result(code, wanted);
    }
    // The wrapper of a call is known to be one, so its `checkcast` is dropped (kotlinc: `intValue` alone).
    let length = code.insns.len();
    unbox_wrapper(code, wanted);
    code.insns.remove(length);
    Ok(wanted.to_owned())
}

/// The primitive (`I` or `J`) of a platform `Int!`/`Long!` operand: a Java call or a local of a platform
/// type, which is pushed as its wrapper or, when it is known non-null (`Integer.valueOf(n)`), unboxed.
fn platform_wrapper_primitive(expr: &Expr<'_>) -> Option<&'static str> {
    if !matches!(expr.ty(), Type::Flexible(..)) {
        return None;
    }
    match descriptor(&expr.ty()).ok()?.as_str() {
        "I" => Some("I"),
        "J" => Some("J"),
        _ => None,
    }
}

/// The primitive of an `==`/`!=` with a platform wrapper on one side and a primitive of its type on the
/// other (`ai(n) == 3`, `n == ai(n)`).
fn platform_equality_primitive(left: &Expr<'_>, right: &Expr<'_>) -> Option<&'static str> {
    let primitive = |expr: &Expr<'_>| match descriptor(&expr.ty()).ok()?.as_str() {
        "I" if !matches!(expr.ty(), Type::Flexible(..)) => Some("I"),
        "J" if !matches!(expr.ty(), Type::Flexible(..)) => Some("J"),
        _ => None,
    };
    match (
        platform_wrapper_primitive(left),
        platform_wrapper_primitive(right),
    ) {
        (Some(_), Some(_)) => None,
        (Some(wanted), None) => (primitive(right) == Some(wanted)).then_some(wanted),
        (None, Some(wanted)) => (primitive(left) == Some(wanted)).then_some(wanted),
        (None, None) => None,
    }
}

/// `ai(n) == 3` with a platform `Int!` (or `Long!`) on one side, as kotlinc has it, derived from kotlinc
/// output (fixture platop15r35aq8). A platform left operand is pushed first, the primitive right operand
/// is saved in a temporary, and the wrapper is tested for `null` (a `null` is `false` for `==`) and unboxed
/// with its accessor (`intValue`). A value known non-null (`Integer.valueOf(n)`, already unboxed) has no
/// test. A platform right operand (`n == ai(n)`) is tested with the primitive left still on the stack,
/// so a `null` pops both.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen (derived from kotlinc output)
#[allow(clippy::too_many_arguments)]
fn platform_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    left: &Expr<'a>,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    let prim = platform_equality_primitive(left, right).ok_or_else(|| {
        "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned()
    })?;
    code.keep_platform_wrapper = matches!(left, Expr::GetLocal { .. });
    let pushed = expression(code, facades, left);
    code.keep_platform_wrapper = false;
    let pushed = pushed?;
    if platform_wrapper_primitive(left).is_some() {
        return platform_left_tail(
            code, facades, operator, &pushed, prim, right, label, when_true,
        );
    }
    platform_right_tail(
        code, facades, operator, &pushed, prim, right, label, when_true,
    )
}

/// The `==` of a left operand already pushed (`pushed`): a wrapper, or the primitive of a known non-null
/// value. The right primitive is saved in a temporary before the wrapper's test (`platform_equality`).
#[allow(clippy::too_many_arguments)]
fn platform_left_tail<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    pushed: &str,
    prim: &str,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
    let unsupported =
        || "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned();
    // `ai(n) == 0`: the unboxed value is tested itself, with no temporary (derived from kotlinc output,
    // fixture platop15r35aq8: `dup; ifnonnull; pop; goto; intValue; ifne`), as the `Int?` compare does.
    if prim == "I"
        && matches!(
            right,
            Expr::Const {
                value: kt_front::fir::Constant::Int(0),
                ..
            }
        )
    {
        if pushed == crate::lambda::boxed(prim) {
            let unboxed = code.new_label();
            let fallthrough = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unboxed));
            code.op(op::POP);
            code.insn(Insn::Jump(
                op::GOTO,
                if jump_when_equal { fallthrough } else { label },
            ));
            code.mark(unboxed);
            unbox_primitive_wrapper(code, prim);
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFEQ } else { op::IFNE },
                label,
            ));
            code.mark(fallthrough);
            return Ok(());
        }
        if pushed == prim {
            code.insn(Insn::Jump(
                if jump_when_equal { op::IFEQ } else { op::IFNE },
                label,
            ));
            return Ok(());
        }
        return Err(unsupported());
    }
    let saved = code.save_slots();
    let slot = code.temporary(prim);
    if right.line() != 0 {
        code.line(right.line());
    }
    if expression(code, facades, right)? != prim {
        return Err(unsupported());
    }
    code.store(prim, slot);
    if pushed == crate::lambda::boxed(prim) {
        let unboxed = code.new_label();
        let fallthrough = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
        code.mark(fallthrough);
    } else if pushed == prim {
        code.load(prim, slot);
        compare_primitives(code, prim, jump_when_equal, label);
    } else {
        return Err(unsupported());
    }
    code.free_temporaries(saved);
    Ok(())
}

/// The `==` of a primitive left operand and a platform right operand: the left stays on the stack, and
/// a `null` pops it (`pop` for `int`, `pop2` for `long`), as kotlinc has it.
#[allow(clippy::too_many_arguments)]
fn platform_right_tail<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    pushed: &str,
    prim: &str,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let jump_when_equal = matches!(operator, Eq::Equals) == when_true;
    let unsupported =
        || "a platform equality of this shape is not lowered yet (row 15r35aq8)".to_owned();
    if pushed != prim {
        return Err(unsupported());
    }
    let right_pushed = expression_keeping_wrapper(code, facades, right)?;
    if right_pushed == crate::lambda::boxed(prim) {
        let unboxed = code.new_label();
        let fallthrough = code.new_label();
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, unboxed));
        code.op(op::POP);
        code.op(if prim == "J" { op::POP2 } else { op::POP });
        code.insn(Insn::Jump(
            op::GOTO,
            if jump_when_equal { fallthrough } else { label },
        ));
        code.mark(unboxed);
        unbox_primitive_wrapper(code, prim);
        compare_primitives(code, prim, jump_when_equal, label);
        code.mark(fallthrough);
    } else if right_pushed == prim {
        compare_primitives(code, prim, jump_when_equal, label);
    } else {
        return Err(unsupported());
    }
    Ok(())
}

/// Unboxes a platform wrapper on the stack with its accessor (`intValue`, `longValue`).
fn unbox_primitive_wrapper(code: &mut Code<'_>, prim: &str) {
    let (wrapper, method) = if prim == "I" {
        ("java/lang/Integer", "intValue")
    } else {
        ("java/lang/Long", "longValue")
    };
    code.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        wrapper.to_owned(),
        method.to_owned(),
        format!("(){prim}"),
        false,
    ));
}

/// Jumps to `target` on the primitive `==` of two `int`s or `long`s on the stack.
fn compare_primitives(code: &mut Code<'_>, prim: &str, jump_when_equal: bool, target: usize) {
    if prim == "J" {
        code.op(op::LCMP);
        code.insn(Insn::Jump(
            if jump_when_equal { op::IFEQ } else { op::IFNE },
            target,
        ));
    } else {
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IF_ICMPEQ
            } else {
                op::IF_ICMPNE
            },
            target,
        ));
    }
}

/// `left == right` or `left === right` of references. A comparison with `null` is a null test;
/// `==` is `Intrinsics.areEqual`, and `===` compares the references.
#[allow(clippy::too_many_arguments)]
fn reference_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operator: kt_front::fir::EqualityOperator,
    left: &Expr<'a>,
    right: &Expr<'a>,
    label: usize,
    when_true: bool,
) -> Result<(), String> {
    use kt_front::fir::EqualityOperator as Eq;
    let equal = matches!(operator, Eq::Equals | Eq::Identity);
    let jump_when_equal = equal == when_true;
    let is_null = |expr: &Expr<'_>| {
        matches!(
            expr,
            Expr::Const {
                value: kt_front::fir::Constant::Null,
                ..
            }
        )
    };
    if is_null(right) || is_null(left) {
        let value = if is_null(right) { left } else { right };
        expression(code, facades, value)?;
        // A generic call's value is tested as `Any?`: kotlinc does not cast it to the call's type
        // (`xs.find { .. } != null`, derived from kotlinc output), as for `is`.
        if matches!(value, Expr::Call { .. }) {
            code.drop_checkcast();
        }
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IFNULL
            } else {
                op::IFNONNULL
            },
            label,
        ));
        return Ok(());
    }
    // Comparing a nullable boxed `Int?` or `Long?` with a primitive of its type: kotlinc avoids
    // boxing the primitive by saving it in a temporary, checking the wrapper for null, and unboxing
    // it (`intValue` + `if_icmpne`/`if_icmpeq`, `longValue` + `lcmp`). An `Int` zero is not saved:
    // the unboxed value is tested itself (`count == 0` is `intValue; ifne`).
    let boxed = descriptor(&left.ty());
    let primitive = descriptor(&right.ty());
    if matches!(operator, Eq::Equals | Eq::NotEquals)
        && let (Ok(boxed), Ok(primitive)) = (boxed.as_deref(), primitive.as_deref())
        && let Some((wrapper, unbox_method)) = match (boxed, primitive) {
            ("Ljava/lang/Integer;", "I") => Some(("java/lang/Integer", "intValue")),
            ("Ljava/lang/Long;", "J") => Some(("java/lang/Long", "longValue")),
            _ => None,
        }
    {
        expression(code, facades, left)?;
        let saved = code.save_slots();
        let int_zero = primitive == "I"
            && matches!(
                right,
                Expr::Const {
                    value: kt_front::fir::Constant::Int(0),
                    ..
                }
            );
        let prim_slot = if int_zero {
            None
        } else {
            let slot = code.temporary(primitive);
            if right.line() != 0 {
                code.line(right.line());
            }
            expression(code, facades, right)?;
            code.store(primitive, slot);
            Some(slot)
        };
        let unbox = code.new_label();
        let compare = |code: &mut Code<'a>, equal_jump: bool, target: usize| {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                unbox_method.to_owned(),
                format!("(){primitive}"),
                false,
            ));
            match prim_slot {
                None => code.insn(Insn::Jump(
                    if equal_jump { op::IFEQ } else { op::IFNE },
                    target,
                )),
                Some(slot) if primitive == "J" => {
                    code.load("J", slot);
                    code.op(op::LCMP);
                    code.insn(Insn::Jump(
                        if equal_jump { op::IFEQ } else { op::IFNE },
                        target,
                    ));
                }
                Some(slot) => {
                    code.load("I", slot);
                    code.insn(Insn::Jump(
                        if equal_jump {
                            op::IF_ICMPEQ
                        } else {
                            op::IF_ICMPNE
                        },
                        target,
                    ));
                }
            }
        };
        if jump_when_equal {
            let fallthrough = code.new_label();
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unbox));
            code.op(op::POP);
            code.insn(Insn::Jump(op::GOTO, fallthrough));
            code.mark(unbox);
            compare(code, true, label);
            code.mark(fallthrough);
        } else {
            code.op(op::DUP);
            code.insn(Insn::Jump(op::IFNONNULL, unbox));
            code.op(op::POP);
            code.insn(Insn::Jump(op::GOTO, label));
            code.mark(unbox);
            compare(code, false, label);
        }
        code.free_temporaries(saved);
        return Ok(());
    }
    reference_operand(code, facades, left)?;
    reference_operand(code, facades, right)?;
    // An enum value is compared by reference.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:isEnumValue
    let enum_value = |value: &Expr<'_>| matches!(value.ty(), Type::Class { id, .. } if facades.is_enum(&id.internal_name()));
    if matches!(operator, Eq::Identity | Eq::NotIdentity) || enum_value(left) || enum_value(right) {
        code.insn(Insn::Jump(
            if jump_when_equal {
                op::IF_ACMPEQ
            } else {
                op::IF_ACMPNE
            },
            label,
        ));
        return Ok(());
    }
    code.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/jvm/internal/Intrinsics".to_owned(),
        "areEqual".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Z".to_owned(),
        false,
    ));
    code.insn(Insn::Jump(
        if jump_when_equal { op::IFNE } else { op::IFEQ },
        label,
    ));
    Ok(())
}

/// Whether an expression is an `Int` value on the stack (a comparison with `0` is a jump on it).
fn is_int_typed(expr: &Expr<'_>) -> bool {
    matches!(descriptor(&expr.ty()).as_deref(), Ok("I"))
}

fn is_int_zero<'a>(expr: &Expr<'a>) -> bool {
    matches!(
        expr,
        Expr::Const {
            value: kt_front::fir::Constant::Int(0),
            ..
        }
    )
}

/// Pushes two `Int` (or `Boolean`) operands of a comparison.
fn operands<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
) -> Result<String, String> {
    // An `Int` literal left operand of a `Long`, `Float` or `Double` right operand is that kind's constant, as
    // kotlinc folds it (`2 < x` is `ldc2_w 2l; lload; lcmp`, `2 < d` is `ldc2_w 2.0d; dload; dcmpg`; derived
    // from kotlinc output, probes grid15r44a1c).
    if let Expr::Const {
        value: kt_front::fir::Constant::Int(literal),
        ..
    } = left
        && let Ok(kind) = descriptor(&right.ty())
        && matches!(kind.as_str(), "J" | "F" | "D")
    {
        push_constant(code, &literal_constant(&kind, *literal), &kind);
        let second = expression(code, facades, right)?;
        let second = unbox_erased_operand(code, right, second)?;
        if second != kind {
            return Err("a comparison of other types is not lowered yet (row 15r44f)".to_owned());
        }
        return Ok(kind);
    }
    let first = expression(code, facades, left)?;
    operands_after(code, facades, left, first, right)
}

/// The constant of a `kind` (`J`, `F` or `D`) an `Int` literal is folded to in a comparison.
fn literal_constant(kind: &str, literal: i32) -> kt_asm::symbols::Constant {
    match kind {
        "J" => kt_asm::symbols::Constant::Long(i64::from(literal)),
        "F" => kt_asm::symbols::Constant::Float(literal as f32),
        _ => kt_asm::symbols::Constant::Double(f64::from(literal)),
    }
}

/// The operands of a comparison once its left operand is pushed (`first`), see `operands`.
fn operands_after<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    first: String,
    right: &Expr<'a>,
) -> Result<String, String> {
    let first = unbox_erased_operand(code, left, first)?;
    // A `Long`, `Float` or `Double` compared with an `Int` literal (`seconds >= 0`, `x < 2`): kotlinc makes the
    // literal that kind's constant (`lconst_0`, `lcmp`; `ldc2_w 2.0d`, `dcmpg`), derived from kotlinc output.
    if matches!(first.as_str(), "J" | "F" | "D")
        && let Expr::Const {
            value: kt_front::fir::Constant::Int(literal),
            ..
        } = right
    {
        push_constant(code, &literal_constant(&first, *literal), &first);
        return Ok(first);
    }
    // Operands of different numeric kinds are converted to the wider one, the left one before the right is
    // pushed (`i < l` is `iload; i2l; lload; lcmp`; `Short` and `Byte` compare as `int`s). Derived from kotlinc
    // output, probes mix2 `b1`, `b2`, `d1`, mix4 `h9`.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:invoke
    let target = match (descriptor(&left.ty()), descriptor(&right.ty())) {
        (Ok(left), Ok(right)) => promoted_kind(&left, &right),
        _ => None,
    };
    let first = match target {
        Some(kind) if numeric_pushed(&first) => convert_to_kind(code, &first, kind),
        _ => first,
    };
    // A constant marks its line (`visitConst`), which is written again after an inline expansion
    // of the left operand forgot the current line (`x?.let(f) == true`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
    if let Expr::Const { line, .. } = right
        && *line != 0
        && code.line_reset_at == Some(code.line_count())
    {
        code.line_mark(*line);
    }
    let second = expression(code, facades, right)?;
    let second = unbox_erased_operand(code, right, second)?;
    let second = match target {
        Some(kind) if numeric_pushed(&second) => convert_to_kind(code, &second, kind),
        _ => second,
    };
    if first != second || !matches!(first.as_str(), "I" | "Z" | "C" | "J" | "F" | "D") {
        return Err("a comparison of other types is not lowered yet (row 15r44f)".to_owned());
    }
    Ok(first)
}

/// An operand of a comparison read from an erased generic (`p.first` of a `Pair<Int, String?>`,
/// whose value is an `Object`, or a boxed wrapper): unboxed to its primitive type, as kotlinc does
/// before the compare. kotlinc writes `getFirst; checkcast Number; intValue` for an `Int`, and
/// `checkcast Long; longValue` for a boxed `Long`. Derived from kotlinc output (`paireq15s4bt`); the
/// same unboxing as `int_operation`. The primitive `==` takes its operands at their primitive types
/// (`materializedAt`), so the erased read is unboxed before the compare.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/Equals.kt:invoke
fn unbox_erased_operand<'a>(
    code: &mut Code<'a>,
    expr: &Expr<'a>,
    operand: String,
) -> Result<String, String> {
    let Ok(wanted) = descriptor(&expr.ty()) else {
        return Ok(operand);
    };
    if !matches!(wanted.as_str(), "I" | "Z" | "C" | "J" | "F" | "D") {
        return Ok(operand);
    }
    if operand == OBJECT_DESCRIPTOR {
        crate::lambda::unbox_result(code, &wanted)
    } else if operand == crate::lambda::boxed(&wanted) {
        Ok(unbox_wrapper(code, &wanted))
    } else {
        Ok(operand)
    }
}

/// The compare instruction of two `long`, `float` or `double` operands, which leaves an `int` for
/// the jump: `lcmp`, or `fcmpl`/`fcmpg` and `dcmpl`/`dcmpg`. kotlinc takes the `g` form for `<`,
/// `<=`, `==` and `!=`, and the `l` form for `>` and `>=`, so that a NaN compares as false.
fn wide_compare(descriptor: &str, greater: bool) -> Option<i32> {
    match (descriptor, greater) {
        ("J", _) => Some(op::LCMP),
        ("F", false) => Some(op::FCMPG),
        ("F", true) => Some(op::FCMPL),
        ("D", false) => Some(op::DCMPG),
        ("D", true) => Some(op::DCMPL),
        _ => None,
    }
}

/// A statement of a block. Each one starts a line; temporaries of a statement are freed after it.
/// The statements of one block, in order: each one sees whether the statement before it in the same
/// block is a `Unit` expression.
pub fn block_statements<'a, 'b>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    list: impl IntoIterator<Item = &'b Statement<'a>>,
) -> Result<(), String>
where
    'a: 'b,
{
    code.after_unit = false;
    for statement_ in list {
        self::statement(code, facades, statement_)?;
    }
    Ok(())
}

pub fn statement<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statement: &Statement<'a>,
) -> Result<(), String> {
    let after_unit = std::mem::take(&mut code.after_unit);
    let result = statement_after(code, facades, statement, after_unit);
    code.after_unit = matches!(statement, Statement::Expr(expr) if is_unit(&expr.ty()));
    result
}

fn statement_after<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    statement: &Statement<'a>,
    after_unit: bool,
) -> Result<(), String> {
    match statement {
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise,
            line,
            ..
        }) => {
            code.line(*line);
            if_statement(code, facades, condition, then, otherwise.as_deref())
        }
        Statement::Expr(Expr::Block { statements, .. }) => {
            block_statements(code, facades, statements)?;
            Ok(())
        }
        Statement::Expr(Expr::Try {
            body,
            catches,
            finally,
            line,
            ..
        }) => try_expression(
            code,
            facades,
            TryParts {
                body,
                catches,
                finally: finally.as_deref(),
                result: "V",
                line: *line,
                copy_line: false,
            },
        )
        .map(|_| ()),
        // A local function is lowered with its file's methods, before the body that calls it.
        Statement::Function { .. } => Ok(()),
        // A `Unit` object that nothing uses is not evaluated: `{ Unit }`, `{ side(); Unit }` and a
        // `Unit` branch of an `if` statement write no instruction (derived from kotlinc output,
        // row 15r19q5).
        Statement::Expr(expr) if is_unit_object(expr) => Ok(()),
        Statement::Expr(expr) => {
            if !is_empty_vararg_call(expr) && !is_unbound_class_return(expr) {
                // A call after an iterator loop is marked again even on the loop's line (a `return` is not:
                // derived from kotlinc output, probes ln and forslot15s4l `fun a`).
                if code.loop_exit_at == Some(code.line_count())
                    && !matches!(expr, Expr::Return { .. })
                {
                    let mapped = code.map_line(expr.line());
                    code.line_forced(mapped);
                } else if after_unit {
                    code.statement_line(expr.line());
                } else {
                    code.line(expr.line());
                }
            }
            let saved = code.save_slots();
            // The value of a call that is a statement is discarded, which its expansion does not load.
            code.statement_call = matches!(expr, Expr::Call { .. });
            code.discarded_java_call = std::ptr::from_ref(expr) as usize;
            code.statement_increment = matches!(expr, Expr::IncDec { .. });
            // A safe inline call is nullable, so a wide value of its lambda is boxed (`body?.use { it.copyTo(o) }`).
            code.boxed_branch |=
                matches!(expr, Expr::Call { safe: true, function, .. } if function.flags.inline);
            code.elvis_statement = matches!(expr, Expr::Elvis { .. });
            let pushed = expression(code, facades, expr);
            code.statement_call = false;
            code.discarded_java_call = 0;
            code.statement_increment = false;
            code.boxed_branch = false;
            code.elvis_statement = false;
            let pushed = pushed?;
            let pushed = if matches!(expr, Expr::Call { function, .. } if !function.flags.inline) {
                // The discarded result of a function value's `invoke` is popped as its erased `Object`:
                // kotlinc does not unbox it (`f()` with `val f = { 5 }`, `g()` with `g: () -> Int`,
                // `h(1)`, `prop()`, `f.invoke()`; derived from kotlinc output, row 15r19q4).
                let unboxed = !pushed.starts_with(['L', '['])
                    && is_function_invoke(expr)
                    && code.drop_unbox();
                code.drop_discarded_result_cast();
                if unboxed {
                    "Ljava/lang/Object;".to_owned()
                } else {
                    pushed
                }
            } else {
                pushed
            };
            // A safe call whose `Unit` value is discarded pushes nothing on either path.
            let pushed = if matches!(expr, Expr::Call { safe: true, .. })
                && pushed == "Lkotlin/Unit;"
                && code.drop_safe_unit_value()
            {
                "V".to_owned()
            } else {
                pushed
            };
            // An inlined call that never returns (`error(..)`) leaves no value to drop.
            let inlined_nothing = is_nothing(&expr.ty())
                && matches!(expr, Expr::Call { function, .. } if function.flags.inline && function.flags.body_class.is_some());
            if !inlined_nothing {
                discard(code, &pushed);
            }
            // A call of a function that returns `Nothing` is followed by kotlinc's exception for a
            // value that cannot come back, which ends the path.
            // An inlined call (`error(..)`) ends with its own `athrow`.
            if matches!(expr, Expr::Call { function, .. } if !(function.flags.inline && function.flags.body_class.is_some()))
                && is_nothing(&expr.ty())
            {
                nothing_value_exception(code);
            }
            code.free_temporaries(saved);
            Ok(())
        }
        Statement::Local {
            id,
            value: Some(value),
            line: declaration_line,
        } => {
            // `val r: IntProgression = 0..n`: the declared type is wider than the initializer's `IntRange`, which
            // kotlinc iterates through (`DefaultProgressionHandler` takes the initializer's type). Not lowered yet.
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
            if let Some(declared) = code.types.get(id).and_then(|ty| descriptor(ty).ok())
                && let Some(initial) = descriptor(&value.ty()).ok()
                && WIDENED_PROGRESSIONS.contains(&(declared.as_str(), initial.as_str()))
            {
                code.widened_progressions.insert(*id);
            }
            if code.shared_locals.contains(id) {
                return shared_declaration(code, facades, *id, value, *declaration_line);
            }
            // A `T::class` value takes its line after the value is computed, at the store (see
            // `is_unbound_class_return`), not at the statement's start.
            if !is_unbound_class(value) {
                if after_unit {
                    code.statement_line(value.line());
                } else {
                    code.line(value.line());
                }
            }
            // A local without a declared function type takes the reference's own `KFunction` type.
            let inferred = matches!(code.types.get(id), Some(Type::Class { id, .. }) if id.package == "kotlin.reflect");
            let reference_local = match value {
                Expr::CallableReference { .. } => code.names.get(id).cloned(),
                _ => None,
            };
            code.reference_local = reference_local;
            code.marker_local = code.names.get(id).cloned();
            let reflect_value = inferred && matches!(value, Expr::CallableReference { .. });
            code.reference_reflect = reflect_value;
            // A `try` takes its temporary after the local's slot, as kotlinc allocates it. So does an
            // inline call, whose body's locals come after the local.
            // A `$default` call with a `vararg` (`split("/", limit = 2)`) keeps its array's slot below its
            // local: the array comes first, the local after it, and the array's slot is freed after the
            // store (`hole_local`), in an inlined lambda, whose locals kotlinc remaps. In a plain
            // function body the local's slot comes first. Derived from kotlinc output (`InspectionKt`,
            // `ParserKt.parseStatus`).
            let array_call = !(code.marker_scope.is_empty() && code.lambda_scope.is_empty())
                && matches!(value, Expr::Call { function, args, .. }
                if !function.flags.inline
                    && args.iter().any(|argument| matches!(argument, Argument::Vararg(..)))
                    && args.iter().any(|argument| matches!(argument, Argument::Default)));
            let array_start = code.save_slots();
            let reserved = match value {
                _ if array_call => None,
                Expr::Try { ty, .. } => Some(code.temporary(&descriptor(ty)?)),
                Expr::Call { function, ty, .. } if function.flags.inline => {
                    Some(code.temporary(&descriptor(ty)?))
                }
                // A call whose arguments are reordered into temporaries (`Block`) has them after
                // the local; in an inlined lambda, whose locals kotlinc remaps, after them.
                Expr::Block { ty, .. } => {
                    if code.marker_scope.is_empty() && code.lambda_scope.is_empty() {
                        Some(code.temporary(&descriptor(ty)?))
                    } else {
                        None
                    }
                }
                // Any other value's temporaries come after the local's slot, as kotlinc allocates it first.
                _ => match code.types.get(id).cloned() {
                    // A call of a lambda is expanded in place, and its body's locals come first.
                    Some(local_ty)
                        if !matches!(value, Expr::Const { .. })
                            && !matches!(value, Expr::Call { dispatch: Some(dispatch), function, .. }
                                if function.name == "invoke" && matches!(dispatch.as_ref(), Expr::GetLocal { .. })) =>
                    {
                        // A `Unit` local is stored as its object (`val v = Unit` is `Lkotlin/Unit;`), so it
                        // takes a slot, which its `V` descriptor would not (derived from kotlinc output,
                        // row 15r19q5).
                        let stored = if is_unit(&local_ty) {
                            UNIT_OBJECT.to_owned()
                        } else {
                            descriptor(&local_ty)?
                        };
                        Some(code.temporary(&stored))
                    }
                    _ => None,
                },
            };
            let mut pushed = match value {
                Expr::Try {
                    body,
                    catches,
                    finally,
                    ty,
                    line,
                    ..
                } => try_expression(
                    code,
                    facades,
                    TryParts {
                        body,
                        catches,
                        finally: finally.as_deref(),
                        result: &descriptor(ty)?,
                        line: *line,
                        copy_line: true,
                    },
                )?,
                _ => {
                    // An inline call stored in a local is a statement's expression, which kotlinc
                    // marks with its line again after the expansion's return (`library::expand`).
                    code.stored_expansion =
                        matches!(value, Expr::Call { function, .. } if function.flags.inline);
                    code.initializer_expansion = code.stored_expansion;
                    code.boxed_store = matches!(value, Expr::Call { function, .. }
                        if !function.flags.inline
                            && matches!(function.origin, Origin::Java)
                            && matches!(code.types.get(id), Some(Type::Flexible(lower, _))
                                if descriptor(lower).is_ok_and(|d| crate::lambda::boxed(&d) != d)));
                    let pushed = if array_call {
                        expression_value(code, facades, value)
                    } else {
                        expression(code, facades, value)
                    };
                    code.stored_expansion = false;
                    code.boxed_store = false;
                    code.initializer_expansion = false;
                    pushed?
                }
            };
            code.marker_local = None;
            if is_unbound_class(value) {
                code.line(value.line());
            }
            // A reordered argument's temporary of a non-null type checks a platform value (`named =
            // Duration.between(..)`), as kotlinc's temporary holds it with its not-null cast.
            // A JDK member's enhanced non-null result (`Optional.of`) stored in a local is checked as well, under
            // its text (derived from kotlinc output, `optsam15s4i6`); an ordinary platform value is not.
            let enhanced_value = matches!(
                value.ty(),
                Type::Class { nullable: false, ref meta, .. } if meta.is_enhanced()
            );
            if (enhanced_value
                || code
                    .names
                    .get(id)
                    .is_some_and(|name| name.starts_with("<tmp>")))
                && matches!(
                    code.types.get(id),
                    Some(Type::Class {
                        nullable: false,
                        ..
                    })
                )
                && (pushed.starts_with('L') || pushed.starts_with('['))
                && let Some(text) = platform_text(value)
            {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String(text)));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullExpressionValue".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
            if is_java_to_string(value) && pushed.starts_with('L') {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String("toString(...)".to_owned())));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullExpressionValue".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
            if is_control_flow(value) {
                code.line(value.line());
            }
            // A platform `Int!` value stored in a local of a primitive type is checked and unboxed first, as
            // kotlinc does (`val x: Int = ai(n)` is `dup; ldc; checkNotNullExpressionValue; checkcast Number;
            // intValue; istore`; derived from kotlinc output, row 15r35aq9).
            // An inferred local of a platform type (`val v = ai(n)`) keeps the wrapper: its type is `Flexible`.
            if let Some(declared) = code.types.get(id).cloned()
                && !matches!(declared, Type::Flexible(..))
                && let Ok(wanted) = descriptor(&declared)
                && !wanted.starts_with('L')
                && pushed == crate::lambda::boxed(&wanted)
                && matches!(value.ty(), Type::Flexible(..))
            {
                pushed = unbox_platform_operand(code, pushed, value, &wanted, true)?;
            }
            // A local of a supertype of the value's class is checked to that type, and has it.
            let descriptor = match code.types.get(id).cloned() {
                _ if reflect_value => pushed,
                // A primitive stored in a local of a reference type (`val n: Int? = 5`, `val a: Any = 3`,
                // `val n: Number = 3.7`) is boxed, and the local has the declared type. `remove_boxed_locals`
                // takes the box away where every use unboxes it, as kotlinc's boxing optimization does.
                // Derived from kotlinc output (`val n: Int? = 5` stores `istore`, `val a: Any = 3` boxes).
                Some(declared)
                    if matches!(
                        pushed.as_str(),
                        "I" | "Z" | "C" | "J" | "D" | "F" | "B" | "S"
                    ) && descriptor(&declared)?.starts_with('L') =>
                {
                    crate::lambda::box_value(code, &pushed);
                    descriptor(&declared)?
                }
                Some(declared)
                    if pushed.starts_with('L') && descriptor(&declared)?.starts_with('L') =>
                {
                    // The erased value of an inline call is cast on the line that follows the
                    // expansion, even when it repeats the last line, as kotlinc's last line is unknown
                    // after inlining (derived from kotlinc output: `val best = routes.minOf { it }`).
                    let wanted = descriptor(&declared)?;
                    if pushed != wanted
                        && matches!(value, Expr::Call { function, .. } if function.flags.inline)
                        && code.line_reset_at == Some(code.line_count())
                        && value.line() != 0
                    {
                        let mapped = code.map_line(value.line());
                        code.line_mark(mapped);
                        code.line_after_expansion = false;
                    }
                    checkcast_parameter(code, value, &pushed, &declared)?;
                    wanted
                }
                _ => pushed,
            };
            // The declaration's line is marked again at the store, which a value on other lines
            // (`val r =\n f()`, `val r = a\n.b()`) has left.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            // The initializer's line, marked just before it after an inline call, stays at the
            // same offset (kotlinc writes both entries).
            // After an expansion that reset kotlinc's last line (`val k = c.code`), the declaration's
            // line is written again at the store, as kotlinc's `markLineNumber` does.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            if *declaration_line != 0 && code.char_code_reset_at == Some(code.line_count()) {
                let mapped = code.map_line(*declaration_line);
                code.line_mark(mapped);
            } else if *declaration_line != 0 {
                code.line_keeping(*declaration_line);
            }
            name_inline_local(code, *id);
            // In an inlined lambda the local of a reordered call takes the slot after its
            // temporaries, and is listed as a reserved one is.
            let reserved = match (reserved, value) {
                (None, Expr::Block { .. }) => Some(code.temporary(&descriptor)),
                (reserved, _) => reserved,
            };
            match reserved {
                Some(slot) => {
                    code.store(&descriptor, slot);
                    let start = code.here();
                    code.declare_at(*id, &descriptor, slot, start);
                }
                None => {
                    let slot = code.skip_holes();
                    code.store(&descriptor, slot);
                    let start = code.here();
                    code.declare(*id, &descriptor, start, false);
                    if array_call {
                        code.hole_local(slot);
                        code.free_temporaries(array_start);
                    }
                }
            }
            Ok(())
        }
        Statement::While {
            loop_key,
            condition,
            body,
            line,
        } => {
            let head = code.line(*line);
            let end = code.new_label();
            code.set_loop(*loop_key, head, end);
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhileLoop
            code.in_loop_condition = matches!(condition, Expr::Call { .. });
            let jumped = jump(code, facades, condition, end, false);
            code.in_loop_condition = false;
            jumped?;
            if let Some(tail) = tail_if(body) {
                if loop_tail_if(code, facades, tail, head)? {
                    code.insn(Insn::Jump(op::GOTO, head));
                }
            } else {
                branch(code, facades, body)?;
                code.insn(Insn::Jump(op::GOTO, head));
            }
            code.mark(end);
            Ok(())
        }
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitDoWhileLoop
        // The body starts at the head, which the condition jumps back to when it holds. `continue`
        // goes to the condition, `break` past the loop. A body local that the condition reads ends with
        // the loop, the others end where the condition starts (see `close_scope_split`).
        Statement::DoWhile {
            loop_key,
            body,
            condition,
            line,
        } => {
            // The loop starts on its `do` line, written when it differs from the last line or an
            // inline call reset it (`s03`: `println(i)` is inline, so `do` on line 1 is written again).
            let head = code.here();
            code.line_mark(*line);
            let cont = code.new_label();
            let end = code.new_label();
            code.set_loop(*loop_key, cont, end);
            let scope = match body {
                Expr::Block { statements, .. } => {
                    let scope = code.open_scope();
                    block_statements(code, facades, statements)?;
                    Some(scope)
                }
                // A body that is one expression (`do i++ while (..)`) is a statement: its value is
                // not used, as in a block.
                other => {
                    self::statement(code, facades, &Statement::Expr(other.clone()))?;
                    None
                }
            };
            code.mark(cont);
            // The condition's line is written when it differs from the last line, as kotlinc's
            // `markLineNumber` does: `jump` writes it, and an entry that repeats the last line is dropped
            // (derived from kotlinc output: `do i++ while (i < 3)` on one line, sweep `s03`).
            // A local condition (`} while (flag)`) has no line of its own in `jump`: its mark is written here.
            if let Expr::GetLocal { line, .. } = condition
                && *line != 0
            {
                code.line_mark(*line);
            }
            let before = code.lines.len();
            let last = code.lines.last().map(|&(_, line)| line);
            let reset = code.line_reset_at == Some(code.line_count());
            let condition_start = code.insns.len();
            code.in_loop_condition = matches!(condition, Expr::Call { .. });
            let jumped = jump(code, facades, condition, head, true);
            code.in_loop_condition = false;
            jumped?;
            if code.lines.len() == before + 1
                && !reset
                && last.is_some_and(|last| last == code.lines[before].1)
            {
                code.lines.pop();
            }
            // The body's locals that the condition reads end with the loop; the others end where the
            // condition starts (kotlinc's `endUnreferencedDoWhileLocals`, derived from kotlinc output:
            // `val a = i + 1` in a body whose condition is `i < n` ends before the condition).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:endUnreferencedDoWhileLocals
            let read: Vec<i32> = code.insns[condition_start..]
                .iter()
                .filter_map(|insn| match insn {
                    Insn::Var(_, slot) => Some(*slot),
                    _ => None,
                })
                .collect();
            code.mark(end);
            if let Some(scope) = scope {
                code.close_scope_split(scope, cont, end, &read);
            }
            Ok(())
        }
        Statement::For {
            loop_key,
            variable,
            destructured,
            iterable,
            body,
            line,
            ..
        } => {
            let Some(progression) = progression(code, facades, iterable)? else {
                return element_loop(
                    code,
                    facades,
                    *loop_key,
                    *variable,
                    iterable,
                    destructured,
                    body,
                    *line,
                );
            };
            if !destructured.is_empty() {
                return Err(
                    "destructuring a progression in a for loop is not lowered yet (row 15u11b)"
                        .to_owned(),
                );
            }
            progression_loop(
                code,
                facades,
                *loop_key,
                *variable,
                &progression,
                body,
                *line,
            )
        }
        Statement::Destructuring {
            temporary,
            value,
            components,
        } => {
            // A destructured lambda parameter (line 0) has no line entry of its own.
            if value.line() != 0 {
                code.line(value.line());
            }
            // A value that is a local is read in place; any other is stored in a temporary first.
            match value {
                Expr::GetLocal { id, ty, .. }
                    if *id != STACKED
                        && code.slots.contains_key(id)
                        && !code.shared_locals.contains(id)
                        && code.slot_of(*id).1 == descriptor(ty)? =>
                {
                    let slot = code.slot_of(*id);
                    code.slots.insert(*temporary, slot);
                }
                _ => {
                    // The temporary is declared before its value is computed, so the value's own
                    // locals (an `if`'s branches) come after it; once the value is computed, its line
                    // and the declaration's are marked again (`line 75` at the store after an `else`
                    // branch on line 80; derived from kotlinc output, `DefaultCookieStorage.store`).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    let slot = code.temporary("Ljava/lang/Object;");
                    let descriptor = expression(code, facades, value)?;
                    if !descriptor.starts_with(['L', '[']) {
                        return Err("destructuring a primitive is not lowered yet".to_owned());
                    }
                    // The declaration's line is marked again at the temporary's store, as a
                    // local's is (`val (a, b) = m?.destructured ?: throw ..`, a value that ends on
                    // another line).
                    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
                    if value.line() != 0 {
                        code.line_keeping(value.line());
                    }
                    code.store(&descriptor, slot);
                    code.slots.insert(*temporary, (slot, descriptor));
                }
            }
            // The components of a destructured lambda parameter have no line entries: kotlinc
            // generates their variables (`IR_DESTRUCTURED_PARAMETER_VARIABLE`) in a scope without
            // line numbers, where the inliner skips the lines of an inlined `component1()` too.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
            let lines_before = (value.line() == 0).then_some(code.lines.len());
            // The parameter's class is the lambda's own: a nested one (`Map.Entry`) has its
            // `InnerClasses` entry, though only the inlined `component1()` reads it (derived from
            // kotlinc output).
            if value.line() == 0
                && let Ok(parameter) = descriptor(&value.ty())
                && let Some(internal) = parameter
                    .strip_prefix('L')
                    .and_then(|d| d.strip_suffix(';'))
                && internal.contains('$')
            {
                facades.note_source_reference(&code.owner, internal);
            }
            let entry = code.slot_of(*temporary);
            for (id, call) in components {
                // A component of a `Map.Entry` is inline (`map_entry_component`).
                if !map_entry_component(code, entry.clone(), call)? {
                    let pushed = expression(code, facades, call)?;
                    // A generic component (`K` of a `Map.Entry`) is cast to its type, as it is stored.
                    checkcast_parameter(code, call, &pushed, &call.ty())?;
                }
                let descriptor = descriptor(&call.ty())?;
                let slot = code.next_slot();
                code.store(&descriptor, slot);
                let start = code.here();
                code.declare(*id, &descriptor, start, false);
            }
            if let Some(before) = lines_before {
                code.lines.truncate(before);
            }
            Ok(())
        }
        _ => Err("this statement is not lowered yet".to_owned()),
    }
}

/// `x = value`: `iinc` when it adds or subtracts a small constant to `x` itself, as kotlinc does.
/// Reads a custom setter's backing field: `aload_0; getfield` for a member, `getstatic` for a top-level
/// property (kotlinc: `getfield; istore_2` for a `field` read into a temporary).
fn backing_field_load<'a>(code: &mut Code<'a>, field: &BackingField) -> Result<String, String> {
    if !field.is_static {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    code.insn(Insn::Field(
        if field.is_static {
            op::GETSTATIC
        } else {
            op::GETFIELD
        },
        field.owner.clone(),
        field.name.clone(),
        field.descriptor.clone(),
    ));
    Ok(field.descriptor.clone())
}

/// Stores into a custom setter's backing field: the receiver is pushed first, then the value
/// (`aload_0; iload_1; iconst_1; iadd; putfield`, derived from kotlinc output, fixture `setbody15r19j`).
fn backing_field_store<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    field: &BackingField,
    value: &Expr<'a>,
) -> Result<(), String> {
    if !field.is_static {
        code.insn(Insn::Var(op::ALOAD, 0));
    }
    let pushed = expression(code, facades, value)?;
    if pushed != field.descriptor && !(pushed.starts_with('L') && field.descriptor.starts_with('L'))
    {
        return Err(format!(
            "the value of the backing field {} does not have its type",
            field.name
        ));
    }
    code.insn(Insn::Field(
        if field.is_static {
            op::PUTSTATIC
        } else {
            op::PUTFIELD
        },
        field.owner.clone(),
        field.name.clone(),
        field.descriptor.clone(),
    ));
    Ok(())
}

/// The line of a block's closing brace, which a method's last line is on (kotlinc, fixture `setbody15r19j`).
pub fn block_end_line<'a>(code: &mut Code<'a>, body: &Expr<'a>) {
    if let Expr::Block { end_line, .. } = body {
        code.line(*end_line);
    }
}

/// The line that ends a custom setter. A setter written as `set(v) = expr` is a block of one line: the
/// return is on that line again, an entry of its own (kotlinc, fixture `setexpr15r19k`). A `{ }` block
/// on one line gets no entry of its own: the return shares the line (derived from kotlinc output,
/// fixture `accsemi15u29`, `set(v) { field = v }` after `get() = field;`).
pub fn setter_end_line<'a>(code: &mut Code<'a>, body: &Expr<'a>, expression: bool) {
    if let Expr::Block { line, end_line, .. } = body
        && line == end_line
        && expression
    {
        code.line_forced(*end_line);
    } else {
        block_end_line(code, body);
    }
}

/// The `setter_flags` of a property whose setter is not the default: `0x40`, with the setter's visibility bits
/// (`66` for a `private set`). A setter with a body is not the default whatever its visibility
/// (kotlinc `DescriptorSerializer.propertyProto`, derived from kotlinc output, fixtures `cvar15r19f`, `setbody15r19j`).
pub fn setter_flags(property: &kt_front::symbols::PropertySymbol<'_>) -> i32 {
    if has_custom_setter(property) {
        let visibility = setter_visibility(property).unwrap_or(property.visibility);
        return 0x40 | (crate::class::visibility_bits(visibility) << 1);
    }
    match setter_visibility(property) {
        Some(visibility) if visibility != property.visibility => {
            0x40 | (crate::class::visibility_bits(visibility) << 1)
        }
        _ => 0,
    }
}

/// The name of the setter's `value` parameter in the metadata, when the setter is not the default: `value`
/// for a `private set` of a wider property, and the name the setter gives its parameter for a setter with a body.
pub fn setter_parameter_name(property: &kt_front::symbols::PropertySymbol<'_>) -> Option<String> {
    if has_custom_setter(property) {
        let name = property
            .declaration
            .and_then(|declaration| declaration.setter.as_ref())
            .and_then(|setter| setter.parameter.as_ref())
            .map_or_else(|| "value".to_owned(), |parameter| parameter.name.clone());
        return Some(name);
    }
    setter_visibility(property)
        .filter(|visibility| *visibility != property.visibility)
        .map(|_| "value".to_owned())
}

/// Whether a property's getter is written with a body (`get() { .. }` or `get() = expr`), which the getter
/// method runs.
pub fn has_custom_getter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .and_then(|declaration| declaration.getter.as_ref())
        .is_some_and(|getter| getter.body.is_some())
}

/// Whether a property's setter is written with a body (`set(v) { .. }`), which the setter method runs.
pub fn has_custom_setter(property: &kt_front::symbols::PropertySymbol<'_>) -> bool {
    property
        .declaration
        .and_then(|declaration| declaration.setter.as_ref())
        .is_some_and(|setter| setter.body.is_some())
}

fn set_local<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    id: LocalId,
    value: &Expr<'a>,
) -> Result<(), String> {
    if let Some(field) = code.backing_field.clone()
        && field.local == id
    {
        return backing_field_store(code, facades, &field, value);
    }
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        return store_shared(code, facades, slot, &cell, value);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        return store_element(code, facades, &cell, value);
    }
    let Some((slot, descriptor)) = code.slots.get(&id).cloned() else {
        return Err("assigning a captured local is not lowered yet".to_owned());
    };
    if let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = value
        && let (Owner::Class(class), Expr::GetLocal { id: read, .. }) =
            (&function.owner, &**receiver)
        && *read == id
        && class.internal_name() == "kotlin/Int"
        && descriptor == "I"
        && let [
            Argument::Value(Expr::Const {
                value: kt_front::fir::Constant::Int(amount),
                ..
            }),
        ] = args.as_slice()
        && (function.name == "plus" || function.name == "minus")
        && !matches!(receiver.ty(), Type::Flexible(..))
    {
        let delta = if function.name == "plus" {
            *amount
        } else {
            -*amount
        };
        if (-128..=127).contains(&delta) {
            code.insn(Insn::Iinc(i32::from(slot), delta));
            return Ok(());
        }
    }
    // An inline call stored in a local is an expression of a statement, which kotlinc marks with its
    // line again after the expansion's return (`library::expand`).
    code.stored_expansion = matches!(value, Expr::Call { function, .. } if function.flags.inline);
    let pushed = expression(code, facades, value);
    code.stored_expansion = false;
    let mut pushed = pushed?;
    // A platform local (`var v = ai(n)`) holds its wrapper: a primitive assigned to it is boxed with
    // `valueOf`, as kotlinc has it (`bipush 7; Integer.valueOf; astore`; derived from kotlinc output, row 15r35aq9).
    if pushed != descriptor
        && !pushed.starts_with('L')
        && descriptor == crate::lambda::boxed(&pushed)
        && matches!(code.types.get(&id), Some(Type::Flexible(..)))
    {
        pushed = box_for(code, &pushed, &value.ty());
    }
    // A primitive assigned to a local of a reference type (`var n: Int? = 5; n = 7`, `var a: Any`) is
    // boxed first, as the declaration is (`Local` statement).
    // A `null` assigned to a boxed local is stored as it is (`aconst_null; astore`).
    if matches!(
        value,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    ) && descriptor.starts_with('L')
    {
        pushed = descriptor.clone();
    }
    if matches!(
        pushed.as_str(),
        "I" | "Z" | "C" | "J" | "D" | "F" | "B" | "S"
    ) && descriptor.starts_with('L')
    {
        crate::lambda::box_value(code, &pushed);
        pushed = descriptor.clone();
    }
    if pushed != descriptor {
        return Err(format!(
            "an assignment of {pushed} to {descriptor} is not lowered yet (row 15u4a)"
        ));
    }
    code.store(&descriptor, slot);
    Ok(())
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
    /// `s.indices.reversed()`, `b downTo a step 1`. The payload is the constant last (not `Int.MIN_VALUE`).
    Reversed(i32),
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
}

enum Bound<'e, 'a> {
    Expr(&'e Expr<'a>),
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

/// The element descriptor of a progression over `ty`, when it is `Int`, `Long` or `Char`.
fn progression_elem(ty: &Type) -> Option<&'static str> {
    match descriptor(ty).ok()?.as_str() {
        "I" => Some("I"),
        "J" => Some("J"),
        "C" => Some("C"),
        _ => None,
    }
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

/// The element descriptor and whether a progression value is a range (`IntRange`, `LongRange`, `CharRange`: step 1,
/// increasing, `true`) or an `IntProgression` with a step (`false`). `None` for the other progression types.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
fn progression_value(ty: &Type) -> Option<(&'static str, bool)> {
    match descriptor(ty).ok()?.as_str() {
        "Lkotlin/ranges/IntRange;" => Some(("I", true)),
        "Lkotlin/ranges/LongRange;" => Some(("J", true)),
        "Lkotlin/ranges/CharRange;" => Some(("C", true)),
        "Lkotlin/ranges/IntProgression;" => Some(("I", false)),
        _ => None,
    }
}

/// The reversal of `constant..counter` (`counter` down to the constant): kotlinc's `asReversed` header has
/// a constant last, so its `canOverflow` is false (`ProgressionHeaderInfo.canOverflow` with a const last and
/// step -1 is `last < Int.MIN_VALUE + 1`, which only `Int.MIN_VALUE` is). `None` when the constant is not one
/// that kotlinc lowers this way (a non-constant first, or `Int.MIN_VALUE`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
fn reversed_constant_last<'e, 'a>(
    facades: &Module<'a>,
    constant: &'e Expr<'a>,
    counter: &'e Expr<'a>,
) -> Option<Progression<'e, 'a>> {
    let last = constant_int_in(constant, Some(facades)).filter(|last| *last != i32::MIN)?;
    Some(Progression {
        kind: Kind::Reversed(last),
        elem: "I",
        first: Some(counter),
        last: Bound::Expr(constant),
        value: None,
    })
}

/// The progression that `iterable` is, when `for` lowers it to a counted loop. `Ok(None)` leaves the
/// iterable to `element_loop`; an error refuses a progression that is not lowered yet.
fn progression<'e, 'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    iterable: &'e Expr<'a>,
) -> Result<Option<Progression<'e, 'a>>, String> {
    match iterable {
        Expr::Call {
            function,
            dispatch,
            extension,
            args,
            ..
        } => {
            // `until(..).reversed()` has no header: an `until` has no inclusive last to reverse, so the
            // reversed progression is a value (kotlinc's DefaultProgressionHandler). Other reversals are refused.
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/HeaderInfo.kt:ProgressionHeaderInfo.asReversed
            if let Owner::Package {
                facade: Some(facade),
                ..
            } = &function.owner
                && facade.as_str() == "kotlin/ranges/RangesKt"
                && function.name == "reversed"
            {
                let Some(receiver) = extension.as_deref() else {
                    return Ok(None);
                };
                let not_lowered = || {
                    "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                        .to_owned()
                };
                return match progression(code, facades, receiver)? {
                    // `s.indices.reversed()`: `size - 1` down to `0`, last-inclusive with a constant last.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndicesHandlers.kt:IndicesHandler
                    Some(inner)
                        if inner.kind == Kind::Until
                            && inner.elem == "I"
                            && inner.first.is_none() =>
                    {
                        Ok(Some(Progression {
                            kind: Kind::Reversed(0),
                            elem: "I",
                            first: None,
                            last: inner.last,
                            value: None,
                        }))
                    }
                    Some(inner) if inner.kind == Kind::Until && inner.elem == "I" => {
                        Ok(Some(Progression {
                            kind: Kind::Value { range: false },
                            elem: "I",
                            first: None,
                            last: Bound::Expr(iterable),
                            value: Some(ValueSource::Reversed(receiver)),
                        }))
                    }
                    // `(a..b).reversed()`: `b` down to `a`, last-inclusive (`asReversed`).
                    Some(Progression {
                        kind: Kind::Up,
                        elem: "I",
                        first: Some(start),
                        last: Bound::Expr(end),
                        ..
                    }) => reversed_constant_last(facades, start, end)
                        .map(Some)
                        .ok_or_else(not_lowered),
                    _ => Err(not_lowered()),
                };
            }
            let [Argument::Value(last)] = args.as_slice() else {
                return Ok(None);
            };
            // `first..last` as a member of `Int`, `Long` or `Char` (`Int.rangeTo`).
            if let (Some(first), Owner::Class(class)) = (dispatch.as_deref(), &function.owner)
                && function.name == "rangeTo"
                && matches!(
                    class.internal_name().as_str(),
                    "kotlin/Int" | "kotlin/Long" | "kotlin/Char"
                )
                && let Some(elem) = progression_elem(&first.ty())
            {
                return Ok(Some(Progression {
                    kind: Kind::Up,
                    elem,
                    first: Some(first),
                    last: Bound::Expr(last),
                    value: None,
                }));
            }
            let facade = match &function.owner {
                Owner::Package {
                    facade: Some(facade),
                    ..
                } => facade.as_str(),
                _ => return Ok(None),
            };
            if facade != "kotlin/ranges/RangesKt"
                || !matches!(function.name.as_str(), "until" | "downTo" | "step")
            {
                return Ok(None);
            }
            let Some(receiver) = extension.as_deref().or(dispatch.as_deref()) else {
                return Ok(None);
            };
            match function.name.as_str() {
                "until" | "downTo" => {
                    let Some(elem) = progression_elem(&receiver.ty()) else {
                        return Ok(None);
                    };
                    let kind = if function.name == "until" {
                        Kind::Until
                    } else {
                        Kind::Down
                    };
                    Ok(Some(Progression {
                        kind,
                        elem,
                        first: Some(receiver),
                        last: Bound::Expr(last),
                        value: None,
                    }))
                }
                _ => {
                    // `(a..b) step c` on `Int`, and `(a downTo b) step c`, with a constant `c` (kotlinc's
                    // `getProgressionLastElement`). The nested progression is a `..` or `downTo` with a
                    // constant last for `downTo`; other progressions and steps are refused.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                    let inner = match progression(code, facades, receiver)? {
                        Some(inner)
                            if inner.elem == "I"
                                && match inner.kind {
                                    Kind::Up => inner.first.is_some(),
                                    Kind::Down => matches!(
                                        inner.last,
                                        Bound::Expr(end) if constant_int_in(end, Some(facades)).is_some()
                                    ),
                                    _ => false,
                                } =>
                        {
                            inner
                        }
                        // An `until` has no inclusive last for `step` to revert to (`0 until n step 2`).
                        Some(inner) if inner.kind == Kind::Until => {
                            return Err(
                                "`step` of an `until` progression is not lowered yet (row 15r45a4)"
                                    .to_owned(),
                            );
                        }
                        // A `downTo` with a non-constant last is evaluated into a temporary first.
                        Some(inner) if inner.kind == Kind::Down && inner.elem == "I" => {
                            return Err(
                                "`step` of a `downTo` with a non-constant last is not lowered yet (row 15r45a3)"
                                    .to_owned(),
                            );
                        }
                        _ => {
                            return Err(
                                "`step` of this progression is not lowered yet (row 15r45b)"
                                    .to_owned(),
                            );
                        }
                    };
                    let step = constant_int_in(last, Some(facades))
                        .filter(|step| (1..=127).contains(step));
                    let Some(step) = step else {
                        return Err(
                            "`step` with a non-constant step is not lowered yet (row 15r45b)"
                                .to_owned(),
                        );
                    };
                    // A step of 1 is the nested progression itself, when it is last-inclusive (`..`). A `downTo`
                    // reverted to its inclusive last is a reversed loop, which is not lowered yet (row 15r45a1a).
                    if step == 1 {
                        if inner.kind == Kind::Up {
                            return Ok(Some(inner));
                        }
                        // `n downTo 0 step 1`: the nested `downTo` reverted to its inclusive last (`0`), which is
                        // a constant, so the loop is the reversed one (`StepHandler` returns the nested header).
                        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/StepHandler.kt:StepHandler
                        if let (Kind::Down, Some(start), Bound::Expr(end)) =
                            (inner.kind, inner.first, &inner.last)
                            && let Some(reversed) = reversed_constant_last(facades, end, start)
                        {
                            return Ok(Some(reversed));
                        }
                        return Err(
                            "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                                .to_owned(),
                        );
                    }
                    let descending = inner.kind == Kind::Down;
                    let first_constant = inner
                        .first
                        .is_some_and(|first| constant_int_in(first, Some(facades)).is_some());
                    if !descending && !first_constant {
                        return Err(
                            "`step` with a non-constant first element is not lowered yet (row 15r45b)"
                                .to_owned(),
                        );
                    }
                    Ok(Some(Progression {
                        kind: Kind::Step(if descending { -step } else { step }),
                        elem: "I",
                        first: inner.first,
                        last: inner.last,
                        value: None,
                    }))
                }
            }
        }
        // `array.indices`, `list.indices` (`0 until size`) and `string.indices` (`0 until length`).
        Expr::GetProperty {
            property: kt_front::fir::PropertyTarget::Property(symbol),
            extension: Some(receiver),
            ..
        } if symbol.name == "indices"
            && matches!(symbol.origin, Origin::Builtin | Origin::Kotlin) =>
        {
            let receiver_class = symbol
                .receiver
                .as_ref()
                .and_then(erased_class)
                .map(|class| class.internal_name());
            let sized = match receiver_class.as_deref() {
                Some("kotlin/collections/Collection") => Sized::Collection,
                Some("kotlin/CharSequence")
                    if descriptor(&receiver.ty()).is_ok_and(|d| d == "Ljava/lang/String;") =>
                {
                    Sized::Chars
                }
                Some(name) if name.starts_with("kotlin/") && name.ends_with("Array") => {
                    Sized::Array
                }
                _ => return Ok(None),
            };
            Ok(Some(Progression {
                kind: Kind::Until,
                elem: "I",
                first: None,
                last: Bound::Size { receiver, sized },
                value: None,
            }))
        }
        // An `IntRange` local (`val r = 0..n`), read in place: its first and last are read from it.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
        // A progression local or parameter is read in place, `var` or `val`, whatever its element (kotlinc reads
        // `getFirst`, `getLast` before the body, so a `var` is not copied): `val r = 0..n step 3` (an
        // `IntProgression`), `var r = 0..n`, `fun f(r: LongRange)`. Measured with kotlinc (row 15r45a2).
        Expr::GetLocal { id, ty, .. }
            if code.slots.contains_key(id)
                && !code.shared_locals.contains(id)
                && progression_value(ty).is_some() =>
        {
            // `val r: IntProgression = 0..n` is read through its `IntRange` initializer, a `val` only (a `var` is not
            // measured). Other widened progressions are not lowered yet (row 15r45a2a).
            if code.widened_progressions.contains(id) {
                if code.var_locals.contains(id)
                    || descriptor(ty).is_ok_and(|d| d != "Lkotlin/ranges/IntProgression;")
                {
                    return Err(
                        "a for loop over a progression local declared wider than its initializer is not lowered yet (row 15r45a2a)"
                            .to_owned(),
                    );
                }
                return Ok(Some(Progression {
                    kind: Kind::Value { range: true },
                    elem: "I",
                    first: None,
                    last: Bound::Expr(iterable),
                    value: Some(ValueSource::Widened(*id)),
                }));
            }
            let Some((elem, range)) = progression_value(ty) else {
                return Ok(None);
            };
            Ok(Some(Progression {
                kind: Kind::Value { range },
                elem,
                first: None,
                last: Bound::Expr(iterable),
                value: Some(ValueSource::Local(*id)),
            }))
        }
        _ => Ok(None),
    }
}

/// How a loop's bound is read: a constant folded into the test, or a slot that holds it.
enum Operand {
    Const(i32),
    Slot(u16),
}

/// Pushes the size of an `indices` receiver: `arraylength` of an array, `CharSequence.length` of a `String`,
/// `Collection.size` of a collection.
fn push_size<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    sized: Sized,
) -> Result<(), String> {
    let pushed = expression(code, facades, receiver)?;
    if sized == Sized::Array {
        if !pushed.starts_with('[') {
            return Err("`indices` of this value is not lowered yet (row 15r45d)".to_owned());
        }
        code.op(op::ARRAYLENGTH);
    } else if sized == Sized::Chars {
        // `"ab".indices` reads `CharSequence.length` of the `String`, as kotlinc does.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndicesHandlers.kt:CharSequenceIndicesHandler
        code.insn(Insn::Type(
            op::CHECKCAST,
            "java/lang/CharSequence".to_owned(),
        ));
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/lang/CharSequence".to_owned(),
            "length".to_owned(),
            "()I".to_owned(),
            true,
        ));
    } else {
        // The size of a collection is read through `Collection`, as kotlinc's inlined `indices` does.
        code.insn(Insn::Type(op::CHECKCAST, "java/util/Collection".to_owned()));
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/util/Collection".to_owned(),
            "size".to_owned(),
            "()I".to_owned(),
            true,
        ));
    }
    Ok(())
}

/// The bound of a progression, evaluated after the counter is stored: a local's slot is read in place,
/// any other value goes to a temporary (`n * 2`, `g()`, `list.size`), and `indices` takes the size.
fn bound_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    last: &Bound<'_, 'a>,
    constant: Option<i32>,
    elem: &str,
) -> Result<Operand, String> {
    match last {
        Bound::Size { receiver, sized } => {
            push_size(code, facades, receiver, *sized)?;
            let slot = code.temporary("I");
            code.store("I", slot);
            Ok(Operand::Slot(slot))
        }
        Bound::Expr(expr) => {
            if let Some(constant) = constant {
                return Ok(Operand::Const(constant));
            }
            match expr {
                Expr::GetLocal { id, ty, .. }
                    if !code.shared_locals.contains(id)
                        && descriptor(ty).is_ok_and(|d| d == elem) =>
                {
                    Ok(Operand::Slot(code.slot_of(*id).0))
                }
                other => {
                    let pushed = expression(code, facades, other)?;
                    // `0L until n` with an `Int` bound: `Long.until(Int)` converts the bound (`i2l`).
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ForLoopsLowering.kt:ForLoopsLowering
                    match (pushed.as_str(), elem) {
                        (found, wanted) if found == wanted => {}
                        ("I", "J") => code.op(op::I2L),
                        _ => {
                            return Err(
                                "a for loop over a progression of another type is not lowered yet (row 15r45c)"
                                    .to_owned(),
                            );
                        }
                    }
                    let slot = code.temporary(elem);
                    code.store(elem, slot);
                    Ok(Operand::Slot(slot))
                }
            }
        }
    }
}

/// Jumps to `label` when `counter <icmp> bound` holds: `if_icmpXX` for `Int` and `Char`, `lcmp; ifXX` for `Long`.
fn compare_and_jump(code: &mut Code<'_>, elem: &str, icmp: i32, label: usize) {
    if elem == "J" {
        code.op(op::LCMP);
        let jump = match icmp {
            op::IF_ICMPGE => op::IFGE,
            op::IF_ICMPGT => op::IFGT,
            _ => op::IFEQ,
        };
        code.insn(Insn::Jump(jump, label));
    } else {
        code.insn(Insn::Jump(icmp, label));
    }
}

/// Adds `by` to the counter: `iinc` for `Int`, `iload; iconst_1; iadd; i2c; istore` for `Char`,
/// `lload; lconst_1; ladd; lstore` for `Long` (derived from kotlinc output).
fn step_counter(code: &mut Code<'_>, elem: &str, counter: u16, by: i32) {
    match elem {
        "C" => {
            code.load("I", counter);
            code.op(op::ICONST_1);
            code.op(op::IADD);
            code.op(op::I2C);
            code.store("I", counter);
        }
        "J" => {
            code.load("J", counter);
            code.op(op::LCONST_1);
            code.op(op::LADD);
            code.store("J", counter);
        }
        _ => code.insn(Insn::Iinc(i32::from(counter), by)),
    }
}

/// The line entry of a loop's increment. kotlinc writes it again, except after an assignment on the loop's
/// own line, which writes none if the line is the last one (derived from kotlinc output: `for (i in r) t += i`
/// and `for (j in r) total += j` write no increment entry, `for (i in r) { print(i) }` writes one).
fn increment_line(code: &mut Code<'_>, line: u32, body: &Expr<'_>) {
    if matches!(body, Expr::SetLocal { line: body_line, .. } if *body_line == line) {
        code.line_keeping(line);
    } else {
        code.line_again(line);
    }
}

/// A `for` over a progression value, as kotlinc's `DefaultProgressionHandler` lowers it: the first
/// element, the last element and the step are read from the value (`getFirst`, `getLast`, `getStep`),
/// and the loop variable is the counter. An `IntRange` has step 1 and increases, so its loop has no
/// step: a head test, and a test before the increment. Any other progression tests the sign of its
/// step at the head. Derived from kotlinc output (`val r = 0..n`, `(0 until n).reversed()`).
/// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/DefaultProgressionHandler.kt:DefaultProgressionHandler
#[allow(clippy::too_many_arguments)]
fn value_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    range: bool,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    code.line(line);
    let scope = code.open_scope();
    // The element is `Int` (`IntProgression` and `IntRange`), `Long` (`LongRange`) or `Char` (`CharRange`); only a
    // range has the `J` and `C` forms, and an `IntProgression` with a step is `Int` alone (`progression_value`).
    let elem = progression.elem;
    let (class, value_descriptor) = match (elem, range) {
        ("J", _) => ("kotlin/ranges/LongRange", "Lkotlin/ranges/LongRange;"),
        ("C", _) => ("kotlin/ranges/CharRange", "Lkotlin/ranges/CharRange;"),
        (_, true) => ("kotlin/ranges/IntRange", "Lkotlin/ranges/IntRange;"),
        _ => (
            "kotlin/ranges/IntProgression",
            "Lkotlin/ranges/IntProgression;",
        ),
    };
    // A local is read in place. `reversed()` of an `until` is stored in a temporary first, as kotlinc
    // does; its `until` is cast to `IntProgression` for `reversed`.
    let value = match progression.value {
        Some(ValueSource::Local(id)) => code.slot_of(id).0,
        Some(ValueSource::Widened(id)) => {
            let slot = code.temporary(value_descriptor);
            let local = code.slot_of(id).0;
            code.load("Lkotlin/ranges/IntProgression;", local);
            code.insn(Insn::Type(op::CHECKCAST, class.to_owned()));
            code.store(value_descriptor, slot);
            slot
        }
        Some(ValueSource::Reversed(until)) => {
            let slot = code.temporary(value_descriptor);
            if expression(code, facades, until)? != "Lkotlin/ranges/IntRange;" {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c)"
                        .to_owned(),
                );
            }
            code.insn(Insn::Type(
                op::CHECKCAST,
                "kotlin/ranges/IntProgression".to_owned(),
            ));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt".to_owned(),
                "reversed".to_owned(),
                "(Lkotlin/ranges/IntProgression;)Lkotlin/ranges/IntProgression;".to_owned(),
                false,
            ));
            code.store(value_descriptor, slot);
            slot
        }
        None => return Err("a for loop over this progression is not lowered yet".to_owned()),
    };
    // The counter is the first element, stored in the variable's slot.
    let read = |code: &mut Code<'a>, name: &str, descriptor: &str| {
        code.load(value_descriptor, value);
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.to_owned(),
            name.to_owned(),
            format!("(){descriptor}"),
            false,
        ));
    };
    let counter = code.next_slot();
    read(code, "getFirst", elem);
    code.store(elem, counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, elem, after_init, false);
    let last = code.temporary(elem);
    read(code, "getLast", elem);
    code.store(elem, last);
    let finish = code.new_label();
    let increment = code.new_label();
    let body_start = code.new_label();
    if range {
        // The head test, then the body, then the test before the increment (`if_icmpeq`).
        code.load(elem, counter);
        code.load(elem, last);
        compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        code.mark(body_start);
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        increment_line(code, line, body);
        code.load(elem, counter);
        code.load(elem, last);
        compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
        step_counter(code, elem, counter, 1);
        code.insn(Insn::Jump(op::GOTO, body_start));
    } else {
        let step = code.temporary("I");
        read(code, "getStep", "I");
        code.store("I", step);
        // `if (step > 0) { if (first <= last) body }`, then `if (step >= 0 || last > first) exit`.
        let not_ascending = code.new_label();
        code.load("I", step);
        code.insn(Insn::Jump(op::IFLE, not_ascending));
        code.load("I", counter);
        code.load("I", last);
        code.insn(Insn::Jump(op::IF_ICMPLE, body_start));
        code.mark(not_ascending);
        code.load("I", step);
        code.insn(Insn::Jump(op::IFGE, finish));
        code.load("I", last);
        code.load("I", counter);
        code.insn(Insn::Jump(op::IF_ICMPGT, finish));
        code.mark(body_start);
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        increment_line(code, line, body);
        code.load("I", counter);
        code.load("I", last);
        code.insn(Insn::Jump(op::IF_ICMPEQ, finish));
        code.load("I", counter);
        code.load("I", step);
        code.op(op::IADD);
        code.store("I", counter);
        code.insn(Insn::Jump(op::GOTO, body_start));
    }
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A reversed progression with a constant last that cannot overflow (`Kind::Reversed`): the counter starts at
/// the first element (`size - 1` for `indices`), a guard tests `last > counter` at the head, and the loop variable
/// is copied from the counter before the counter is stepped (`-1`) and the body runs. The tail tests
/// `last <= counter` after the body. Derived from kotlinc output (`(0..n).reversed()`, `s.indices.reversed()`,
/// `n downTo 0 step 1`: `iconst_0; iload_1; if_icmpgt` as the guard, `iload_1; istore_2; iinc 1, -1` before the body,
/// `iconst_0; iload_1; if_icmple` as the tail).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ProgressionLoopHeader.kt:ProgressionLoopHeader.buildLoop
#[allow(clippy::too_many_arguments)]
fn reversed_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    last: i32,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    code.line(line);
    let scope = code.open_scope();
    // The counter is a temporary (no table entry): the first element, `size - 1` for `indices`.
    let counter = code.temporary("I");
    match progression.first {
        Some(first) => {
            if expression(code, facades, first)? != "I" {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c)"
                        .to_owned(),
                );
            }
        }
        None => {
            let Bound::Size { receiver, sized } = &progression.last else {
                return Err(
                    "a for loop over this reversed progression is not lowered yet (row 15r45a1a)"
                        .to_owned(),
                );
            };
            push_size(code, facades, receiver, *sized)?;
            code.push_int(-1);
            code.op(op::IADD);
        }
    }
    code.store("I", counter);
    let finish = code.new_label();
    let increment = code.new_label();
    let body_start = code.new_label();
    // `if (last > counter) exit`, the guard of the `if`-guarded do-while. A constant first and last fold it
    // away when the loop is not empty (`(0..5).reversed()`: no guard); an empty constant loop is not measured.
    // Derived from kotlinc output (`reversedBothConstant`).
    let first_constant = progression
        .first
        .and_then(|first| constant_int_in(first, Some(facades)));
    match first_constant {
        Some(first) if first >= last => {}
        Some(_) => {
            return Err(
                "a for loop over an empty reversed constant progression is not lowered yet (row 15r45a1b)"
                    .to_owned(),
            );
        }
        None => {
            code.push_int(last);
            code.load("I", counter);
            code.insn(Insn::Jump(op::IF_ICMPGT, finish));
        }
    }
    code.mark(body_start);
    // `variable = counter; counter -= 1`, then the body.
    let slot = code.next_slot();
    code.load("I", counter);
    code.store("I", slot);
    let start = code.here();
    name_inline_local(code, variable);
    code.declare(variable, "I", start, false);
    step_counter(code, "I", counter, -1);
    code.set_loop(loop_key, increment, finish);
    branch(code, facades, body)?;
    code.mark(increment);
    increment_line(code, line, body);
    // `if (last <= counter) goto body_start`, the tail test after the step.
    code.push_int(last);
    code.load("I", counter);
    code.insn(Insn::Jump(op::IF_ICMPLE, body_start));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A progression's counted loop, as kotlinc compiles it. The loop variable is the counter. A bound that
/// is a constant is tested at the head (`k < last + 1`, `k < 10`); otherwise the test is at the head and
/// again before the increment, so the loop does not overflow at the end of the range.
#[allow(clippy::too_many_arguments)]
fn progression_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    progression: &Progression<'_, 'a>,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    if let Kind::Value { range } = progression.kind {
        return value_loop(
            code,
            facades,
            loop_key,
            variable,
            progression,
            range,
            body,
            line,
        );
    }
    if let Kind::Reversed(last) = progression.kind {
        return reversed_loop(
            code,
            facades,
            loop_key,
            variable,
            progression,
            last,
            body,
            line,
        );
    }
    code.line(line);
    let scope = code.open_scope();
    let elem = progression.elem;
    let kind = progression.kind;
    // A `Long` progression takes an `Int` bound (converted with `i2l` where the bound is computed).
    if let Bound::Expr(last) = &progression.last
        && descriptor(&last.ty())? != elem
        && !(elem == "J" && descriptor(&last.ty())? == "I")
    {
        return Err(
            "a for loop over a progression of another type is not lowered yet (row 15r45c)"
                .to_owned(),
        );
    }
    // The constant bound: a `Char` literal, or an `Int` constant (`0 until 10`, `0..9`).
    let constant = match &progression.last {
        Bound::Expr(last) => match (elem, last) {
            (
                "C",
                Expr::Const {
                    value: kt_front::fir::Constant::Char(c),
                    ..
                },
            ) => Some(i32::from(*c)),
            ("I", _) => constant_int_in(last, Some(facades)),
            _ => None,
        },
        Bound::Size { .. } => None,
    };
    // Shapes measured from kotlinc only: refused otherwise (rows 15r45b, 15r45c).
    let unmeasured = match (elem, kind) {
        ("C", Kind::Up | Kind::Until) => constant.is_none(),
        ("C", _) => true,
        ("J", Kind::Down | Kind::Step(_)) => true,
        ("J", _) => {
            matches!(&progression.last, Bound::Expr(last) if matches!(last, Expr::Const { .. }))
        }
        _ => false,
    };
    if unmeasured {
        return Err(
            "a for loop over this Char or Long progression is not lowered yet (row 15r45c)"
                .to_owned(),
        );
    }
    // The counter is the first element (`0` for `indices`), stored in the variable's slot.
    match progression.first {
        Some(first) => {
            if expression(code, facades, first)? != elem {
                return Err(
                    "a for loop over a progression of another type is not lowered yet (row 15r45c)"
                        .to_owned(),
                );
            }
        }
        None => code.push_int(0),
    }
    let counter = code.next_slot();
    code.store(elem, counter);
    let after_init = code.here();
    name_inline_local(code, variable);
    code.declare(variable, elem, after_init, false);
    let finish = code.new_label();
    let increment = code.new_label();
    // `until`, `Size`, and `..` or `downTo` with a constant bound test at the head only.
    let head_test = match kind {
        Kind::Until => true,
        Kind::Up | Kind::Down => constant.is_some(),
        Kind::Step(_) | Kind::Value { .. } | Kind::Reversed(_) => false,
    };
    if head_test {
        let operand = bound_operand(code, facades, &progression.last, constant, elem)?;
        code.set_loop(loop_key, increment, finish);
        let head = code.here();
        match (kind, operand) {
            (Kind::Down, Operand::Const(last)) => {
                // `last - 1 < k`, as kotlinc tests a constant bound of `downTo`.
                code.push_int(last - 1);
                code.load(elem, counter);
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
            (_, Operand::Const(last)) => {
                let bound = if kind == Kind::Up { last + 1 } else { last };
                code.load(elem, counter);
                code.push_int(bound);
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
            (_, Operand::Slot(bound)) => {
                code.load(elem, counter);
                code.load(elem, bound);
                compare_and_jump(code, elem, op::IF_ICMPGE, finish);
            }
        }
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_again(line);
        step_counter(code, elem, counter, if kind == Kind::Down { -1 } else { 1 });
        code.insn(Insn::Jump(op::GOTO, head));
    } else {
        // The bound is tested at the head and again before the increment. A step's bound is kotlinc's
        // `getProgressionLastElement(first, last, step)`, a temporary.
        let (bound, by) = match kind {
            Kind::Step(step) => {
                let (Some(first), Bound::Expr(last)) = (progression.first, &progression.last)
                else {
                    return Err(
                        "`step` of this progression is not lowered yet (row 15r45b)".to_owned()
                    );
                };
                expression(code, facades, first)?;
                if expression(code, facades, last)? != "I" {
                    return Err("a for loop over a progression of another type is not lowered yet (row 15r45c)".to_owned());
                }
                code.push_int(step);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/internal/ProgressionUtilKt".to_owned(),
                    "getProgressionLastElement".to_owned(),
                    "(III)I".to_owned(),
                    false,
                ));
                let slot = code.temporary("I");
                code.store("I", slot);
                (slot, step)
            }
            _ => {
                let Operand::Slot(slot) =
                    bound_operand(code, facades, &progression.last, None, elem)?
                else {
                    return Err("a for loop over a progression of another type is not lowered yet (row 15r45c)".to_owned());
                };
                (slot, if kind == Kind::Down { -1 } else { 1 })
            }
        };
        // `downTo` tests `bound > k` at the head; the others `k > bound`.
        if kind == Kind::Down || matches!(kind, Kind::Step(by) if by < 0) {
            code.load(elem, bound);
            code.load(elem, counter);
        } else {
            code.load(elem, counter);
            code.load(elem, bound);
        }
        compare_and_jump(code, elem, op::IF_ICMPGT, finish);
        let body_start = code.here();
        code.set_loop(loop_key, increment, finish);
        branch(code, facades, body)?;
        code.mark(increment);
        code.line_again(line);
        code.load(elem, counter);
        code.load(elem, bound);
        compare_and_jump(code, elem, op::IF_ICMPEQ, finish);
        step_counter(code, elem, counter, by);
        code.insn(Insn::Jump(op::GOTO, body_start));
    }
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// The cast of an element that `next()` returns, to the loop variable's type: a primitive is unboxed
/// from its wrapper's supertype `Number` (or `Character`, `Boolean`), a reference is checked.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
fn element_cast(code: &mut Code<'_>, element_descriptor: &str) -> Result<(), String> {
    match element_descriptor {
        "Ljava/lang/Object;" => {}
        "I" | "J" | "D" | "F" | "S" | "B" => {
            let (method, unboxed) = match element_descriptor {
                "I" => ("intValue", "I"),
                "J" => ("longValue", "J"),
                "F" => ("floatValue", "F"),
                "S" => ("shortValue", "S"),
                "B" => ("byteValue", "B"),
                _ => ("doubleValue", "D"),
            };
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Number".to_owned(),
                method.to_owned(),
                format!("(){unboxed}"),
                false,
            ));
        }
        "C" => {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Character".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Character".to_owned(),
                "charValue".to_owned(),
                "()C".to_owned(),
                false,
            ));
        }
        "Z" => {
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Boolean".to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                "java/lang/Boolean".to_owned(),
                "booleanValue".to_owned(),
                "()Z".to_owned(),
                false,
            ));
        }
        other if other.starts_with('L') => {
            code.insn(Insn::Type(
                op::CHECKCAST,
                other[1..other.len() - 1].to_owned(),
            ));
        }
        other => {
            return Err(format!(
                "a for loop over an element of {other} is not lowered yet (row 15r45d)"
            ));
        }
    }
    Ok(())
}

/// The receiver of `withIndex()` in a `for ((i, v) in list.withIndex())` that kotlinc lowers to an index
/// loop: a `List` receiver and destructured components, both named or `_` (`WithIndexHandler`,
/// `WithIndexLoopHeader`). `iterable` is the call; `destructured` its components.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/WithIndexHandler.kt:WithIndexHandler
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/ForLoopsLowering.kt:visitBlock
fn with_index_receiver<'a, 'b>(
    iterable: &'b Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
) -> Option<&'b Expr<'a>> {
    let Expr::Call {
        function,
        extension: Some(receiver),
        args,
        ..
    } = iterable
    else {
        return None;
    };
    let from_collections = matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.collections");
    if function.name != "withIndex"
        || !from_collections
        || !args.is_empty()
        || destructured.is_empty()
        || descriptor(&receiver.ty()).ok()? != "Ljava/util/List;"
    {
        return None;
    }
    Some(receiver)
}

/// `for ((i, v) in list.withIndex())` over a `List`, as kotlinc lowers it: the underlying iterator is
/// cast to `Iterable`, the index is a counter, `i` is a copy of it before the counter is incremented,
/// and `v` is the element. The variables end with the loop.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/WithIndexLoopHeader.kt:initializeIteration
// Derived from kotlinc output for the component variables' scope and slots (`indexed` in fixture fordestr15u11).
fn with_index_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    receiver: &Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // Both components are needed: `component1` is the index, `component2` the element.
    let mut index_component = None;
    let mut element_component = None;
    for (id, call) in destructured {
        let Expr::Call { function, .. } = call else {
            return Err(
                "this destructuring of a withIndex loop is not lowered yet (row 15u11a)".to_owned(),
            );
        };
        match function.name.as_str() {
            "component1" => index_component = Some((*id, call)),
            "component2" => element_component = Some((*id, call)),
            _ => {
                return Err(
                    "this destructuring of a withIndex loop is not lowered yet (row 15u11a)"
                        .to_owned(),
                );
            }
        }
    }
    let (Some((index_id, index_call)), Some((element_id, element_call))) =
        (index_component, element_component)
    else {
        return Err(
            "a withIndex loop with a `_` component is not lowered yet (row 15u11a)".to_owned(),
        );
    };
    code.line(line);
    let scope = code.open_scope();
    let iterator = code.temporary("Ljava/util/Iterator;");
    if expression(code, facades, receiver)? != "Ljava/util/List;" {
        return Err(
            "a withIndex loop over an iterable of another type is not lowered yet".to_owned(),
        );
    }
    code.insn(Insn::Type(op::CHECKCAST, "java/lang/Iterable".to_owned()));
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/lang/Iterable".to_owned(),
        "iterator".to_owned(),
        "()Ljava/util/Iterator;".to_owned(),
        true,
    ));
    code.store("Ljava/util/Iterator;", iterator);
    code.free_temporaries(iterator + 1);
    let index = code.temporary("I");
    code.push_int(0);
    code.store("I", index);
    let finish = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, head, finish);
    code.load("Ljava/util/Iterator;", iterator);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "hasNext".to_owned(),
        "()Z".to_owned(),
        true,
    ));
    code.insn(Insn::Jump(op::IFEQ, finish));
    // `val i = index` (when `i` is named), then `index++`.
    code.load("I", index);
    let index_descriptor = descriptor(&index_call.ty())?;
    let slot = code.next_slot();
    code.store(&index_descriptor, slot);
    let start = code.here();
    code.declare(index_id, &index_descriptor, start, false);
    code.load("I", index);
    code.push_int(1);
    code.op(op::IADD);
    code.store("I", index);
    // `val v = iterator.next()`, cast to the element's type.
    code.load("Ljava/util/Iterator;", iterator);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "next".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    let element_descriptor = descriptor(&element_call.ty())?;
    element_cast(code, &element_descriptor)?;
    let slot = code.next_slot();
    code.store(&element_descriptor, slot);
    let start = code.here();
    code.declare(element_id, &element_descriptor, start, false);
    branch(code, facades, body)?;
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A component of a `Map.Entry` value in a destructuring (`component1()`, `component2()`), which is inline:
/// kotlinc calls `getKey` or `getValue` on the entry, marks the call's line after the expansion, and casts
/// the value to the component's type (`checkcast Number; intValue`, `checkcast String`). Returns false
/// for another value, which `expression` lowers. Derived from kotlinc output (`entries` in fixture
/// fordestr15u11, and sweep `s15u11b`: the expansion's mark is before the cast, which `expression` would
/// write after it). A component of a lambda parameter has no line, and is not handled here.
// Kotlin: libraries/stdlib/src/kotlin/collections/Maps.kt:component1
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
pub(crate) fn map_entry_component<'a>(
    code: &mut Code<'a>,
    entry: (u16, String),
    call: &Expr<'a>,
) -> Result<bool, String> {
    let (slot, entry_descriptor) = entry;
    let Expr::Call { function, .. } = call else {
        return Ok(false);
    };
    let method = match function.name.as_str() {
        "component1" => "getKey",
        "component2" => "getValue",
        _ => return Ok(false),
    };
    if entry_descriptor != "Ljava/util/Map$Entry;" || call.line() == 0 {
        return Ok(false);
    }
    code.load("Ljava/util/Map$Entry;", slot);
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Map$Entry".to_owned(),
        method.to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    code.line_again(call.line());
    element_cast(code, &descriptor(&call.ty())?)?;
    Ok(true)
}

/// The variable of a destructured `for` element: the element is stored in its temporary, which has no
/// local variable table entry, and each named component is a local stored after it.
/// Derived from kotlinc output (`entries`, `points` and `pairs` in fixture fordestr15u11).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
fn destructure_element<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    variable: LocalId,
    element_descriptor: &str,
    destructured: &[(LocalId, Expr<'a>)],
) -> Result<(), String> {
    // The element's temporary takes a slot that the components follow.
    let slot = code.temporary(element_descriptor);
    code.store(element_descriptor, slot);
    code.slots
        .insert(variable, (slot, element_descriptor.to_owned()));
    for (id, call) in destructured {
        if !matches!(call, Expr::Call { .. }) {
            return Err(
                "this destructuring of a for loop is not lowered yet (row 15u11c)".to_owned(),
            );
        }
        if !map_entry_component(code, (slot, element_descriptor.to_owned()), call)? {
            let pushed = expression(code, facades, call)?;
            checkcast_parameter(code, call, &pushed, &call.ty())?;
        }
        let descriptor = descriptor(&call.ty())?;
        let slot = code.next_slot();
        code.store(&descriptor, slot);
        let start = code.here();
        code.declare(*id, &descriptor, start, false);
    }
    Ok(())
}

/// A `for` over an `Iterable`, which calls its iterator, or over an array of references, which indexes
/// it, as kotlinc compiles them. The loop variable is the element, cast to its class.
#[allow(clippy::too_many_arguments)]
fn element_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    iterable: &Expr<'a>,
    destructured: &[(LocalId, Expr<'a>)],
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    // A `String`, `CharSequence` or `StringBuilder` iterable is indexed, not iterated.
    if let Some(kind) = char_sequence_kind(iterable) {
        if !destructured.is_empty() {
            return Err(
                "destructuring a for loop over a CharSequence is not lowered yet (row 15r45d)"
                    .to_owned(),
            );
        }
        return char_sequence_loop(
            code, facades, loop_key, variable, iterable, kind, body, line,
        );
    }
    // `for ((i, v) in list.withIndex())` over a `List` is kotlinc's index loop (`WithIndexLoopHeader`).
    if let Some(receiver) = with_index_receiver(iterable, destructured) {
        return with_index_loop(code, facades, loop_key, receiver, destructured, body, line);
    }
    if !destructured.is_empty() {
        let array = descriptor(&iterable.ty()).is_ok_and(|d| {
            primitive_array_element(&d).is_some() || d.starts_with("[L") || d.starts_with("[[")
        }) || matches!(&iterable.ty(), Type::Class { id, .. } if id.internal_name() == "kotlin/Array");
        if array {
            return Err(
                "destructuring a for loop over an array is not lowered yet (row 15u11b)".to_owned(),
            );
        }
    }
    code.line(line);
    let scope = code.open_scope();
    let ty = iterable.ty();
    // A primitive array (`IntArray`, and a `vararg xs: Int`, which is an `int[]`) is indexed too.
    let primitive = descriptor(&ty)
        .ok()
        .and_then(|array| primitive_array_element(&array));
    let is_array = primitive.is_some()
        || matches!(&ty, Type::Class { id, .. } if id.internal_name() == "kotlin/Array");
    let element = match (&primitive, &ty) {
        (Some((_, element)), _) => element.clone(),
        (None, Type::Class { args, .. }) => match args.first() {
            Some(TypeArg::Type(Variance::In, _)) | None => {
                Type::simple(kt_front::names::ClassId::new("kotlin", "Any"))
            }
            Some(TypeArg::Type(_, element)) => element.clone(),
            Some(TypeArg::Star) => {
                return Err("a for loop over a star-projected type is not lowered yet".to_owned());
            }
        },
        _ => return Err("a for loop over this iterable is not lowered yet".to_owned()),
    };
    // A `Map` is iterated by its entries: `Map.iterator()` is an inline extension, so kotlinc calls
    // `entrySet().iterator()` and the element is a `Map.Entry` (derived from kotlinc output, `entries`
    // in fixture fordestr15u11).
    // Kotlin: libraries/stdlib/src/kotlin/collections/Maps.kt:iterator
    let map = descriptor(&ty).is_ok_and(|d| d == "Ljava/util/Map;");
    let element_descriptor = if map {
        "Ljava/util/Map$Entry;".to_owned()
    } else {
        descriptor(&element)?
    };
    // Another map class (`HashMap`) has no `iterator` of its own in its class: its `Map.iterator()`
    // extension is inline, which is not lowered yet (row 15u11e).
    if !map && descriptor(&ty).is_ok_and(|d| d.ends_with("Map;")) {
        return Err("a for loop over this map class is not lowered yet (row 15u11e)".to_owned());
    }
    let finish = code.new_label();
    if is_array {
        let array_descriptor = descriptor(&ty)?;
        if primitive.is_none()
            && !array_descriptor.starts_with("[L")
            && !array_descriptor.starts_with("[[")
        {
            return Err("a for loop over this array is not lowered yet".to_owned());
        }
        // The array is read in place when it is a `val` local or a parameter; a `var`, a smart cast
        // or any other value goes to a temporary, taken before the value is computed (kotlinc's
        // `indexedObject`, derived from kotlinc output).
        let array = match iterable {
            Expr::GetLocal { id, .. }
                if code.slots.contains_key(id)
                    && !code.shared_locals.contains(id)
                    && !code.var_locals.contains(id) =>
            {
                code.slot_of(*id).0
            }
            other => {
                let array = code.temporary(&array_descriptor);
                if expression(code, facades, other)? != array_descriptor {
                    return Err(
                        "a for loop over an array of another type is not lowered yet".to_owned(),
                    );
                }
                code.store(&array_descriptor, array);
                code.free_temporaries(array + 1);
                array
            }
        };
        let index = code.temporary("I");
        code.push_int(0);
        code.store("I", index);
        code.load(&array_descriptor, array);
        code.op(op::ARRAYLENGTH);
        let length = code.temporary("I");
        code.store("I", length);
        let increment = code.new_label();
        let head = code.here();
        code.set_loop(loop_key, increment, finish);
        code.load("I", index);
        code.load("I", length);
        code.insn(Insn::Jump(op::IF_ICMPGE, finish));
        code.load(&array_descriptor, array);
        code.load("I", index);
        code.op(array_load_opcode(&element_descriptor));
        let inner = code.open_scope();
        let slot = code.next_slot();
        code.store(&element_descriptor, slot);
        let start = code.here();
        name_inline_local(code, variable);
        code.declare(variable, &element_descriptor, start, false);
        branch(code, facades, body)?;
        let end = code.new_label();
        code.mark(end);
        code.close_scope(inner, end);
        code.mark(increment);
        code.line_at(increment, line);
        code.insn(Insn::Iinc(i32::from(index), 1));
        code.insn(Insn::Jump(op::GOTO, head));
    } else {
        let class = erased_class(&ty)
            .ok_or_else(|| "a for loop over this iterable is not lowered yet".to_owned())?;
        let iterable_descriptor = descriptor(&ty)?;
        // A progression value (`val r = 0..n`, `reversed()`) is iterated by kotlinc's `nextInt()`,
        // not by its `Iterator`, and its element type is not in the type arguments: refused.
        if let Some(name) = matches!(
            class.internal_name().as_str(),
            "kotlin/ranges/IntRange"
                | "kotlin/ranges/LongRange"
                | "kotlin/ranges/CharRange"
                | "kotlin/ranges/IntProgression"
                | "kotlin/ranges/LongProgression"
                | "kotlin/ranges/CharProgression"
        )
        .then(|| class.internal_name())
        {
            return Err(format!(
                "a for loop over a {name} value is not lowered yet (row 15r45a2)"
            ));
        }
        // The loop's iterator is a variable of the lowered loop (`val tmp0_iterator =
        // iterable.iterator()`), whose slot is taken before its initializer is generated: the
        // iterable's temporaries (the `vararg` array of `listOf("a", "b")`) come after it.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        let iterator = code.temporary("Ljava/util/Iterator;");
        if expression(code, facades, iterable)? != iterable_descriptor {
            return Err(
                "a for loop over an iterable of another type is not lowered yet".to_owned(),
            );
        }
        code.free_temporaries(iterator + 1);
        if map {
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/util/Map".to_owned(),
                "entrySet".to_owned(),
                "()Ljava/util/Set;".to_owned(),
                true,
            ));
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/util/Set".to_owned(),
                "iterator".to_owned(),
                "()Ljava/util/Iterator;".to_owned(),
                true,
            ));
            // The inline expansion ends on the `for` line again (kotlinc's `markLineNumber`).
            code.line_again(line);
        } else {
            let (opcode, owner, interface) = if owner_is_interface(facades, &class) {
                (op::INVOKEINTERFACE, jvm_name(&class.internal_name()), true)
            } else {
                (op::INVOKEVIRTUAL, jvm_name(&class.internal_name()), false)
            };
            code.insn(Insn::Method(
                opcode,
                owner,
                "iterator".to_owned(),
                "()Ljava/util/Iterator;".to_owned(),
                interface,
            ));
        }
        code.store("Ljava/util/Iterator;", iterator);
        let head = code.here();
        code.set_loop(loop_key, head, finish);
        code.load("Ljava/util/Iterator;", iterator);
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/util/Iterator".to_owned(),
            "hasNext".to_owned(),
            "()Z".to_owned(),
            true,
        ));
        code.insn(Insn::Jump(op::IFEQ, finish));
        code.load("Ljava/util/Iterator;", iterator);
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/util/Iterator".to_owned(),
            "next".to_owned(),
            "()Ljava/lang/Object;".to_owned(),
            true,
        ));
        // A primitive element is unboxed from its wrapper's supertype `Number` (or `Character`,
        // `Boolean`), as kotlinc does (`checkcast Number; intValue`).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        // A value class element (`UInt`) is unboxed by its `unbox-impl`, not as a `Number`, which it is not
        // (derived from kotlinc output, fixture uprint15u13f1: `for (v in xs.map { it.toUInt() })`).
        if is_primitive_value_class(&element) {
            let Type::Class { id, .. } = &element else {
                unreachable!("a value class element is a class type");
            };
            code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                id.internal_name(),
                "unbox-impl".to_owned(),
                format!("(){element_descriptor}"),
                false,
            ));
        } else {
            element_cast(code, &element_descriptor)?;
        }
        let inner = code.open_scope();
        if destructured.is_empty() {
            let slot = code.next_slot();
            code.store(&element_descriptor, slot);
            let start = code.here();
            name_inline_local(code, variable);
            code.declare(variable, &element_descriptor, start, false);
        } else {
            destructure_element(code, facades, variable, &element_descriptor, destructured)?;
        }
        let back = match tail_if(body) {
            Some(tail) => loop_tail_if(code, facades, tail, head)?,
            None => {
                branch(code, facades, body)?;
                true
            }
        };
        let end = code.new_label();
        code.mark(end);
        code.close_scope(inner, end);
        if back {
            code.insn(Insn::Jump(op::GOTO, head));
        }
    }
    code.mark(finish);
    // The exit of an iterator loop: the statement after it on the same line is marked again (derived from kotlinc
    // output, probes ln: `for (x in xs) print(x); println("")` on one line has `line 1: 45` at the exit, where a
    // range loop has none).
    code.loop_exit_at = Some(code.line_count());
    code.close_scope(scope, finish);
    Ok(())
}

/// The element of a primitive array, from its descriptor: `[I` is an `IntArray` (and a `vararg xs: Int`).
fn primitive_array_element(array: &str) -> Option<(&'static str, Type)> {
    let (elem, name) = match array {
        "[I" => ("I", "Int"),
        "[J" => ("J", "Long"),
        "[C" => ("C", "Char"),
        "[D" => ("D", "Double"),
        "[F" => ("F", "Float"),
        "[S" => ("S", "Short"),
        "[B" => ("B", "Byte"),
        "[Z" => ("Z", "Boolean"),
        _ => return None,
    };
    Some((
        elem,
        Type::simple(kt_front::names::ClassId::new("kotlin", name)),
    ))
}

/// The `xALOAD` of an array element of this descriptor (`BALOAD` for a `boolean` or `byte`).
fn array_load_opcode(element: &str) -> i32 {
    match element {
        "I" => op::IALOAD,
        "J" => op::LALOAD,
        "F" => op::FALOAD,
        "D" => op::DALOAD,
        "C" => op::CALOAD,
        "S" => op::SALOAD,
        "B" | "Z" => op::BALOAD,
        _ => op::AALOAD,
    }
}

/// The character sequence a `for` loop indexes: a `String` caches its length, a `CharSequence` reads
/// `length()` at each test, and a `StringBuilder` is read as a `CharSequence` (a `checkcast` at each use).
#[derive(Clone, Copy, PartialEq)]
enum CharSeq {
    String,
    Sequence,
    Builder,
}

/// The kind of a `for` iterable that is a character sequence, from its static type.
fn char_sequence_kind(iterable: &Expr<'_>) -> Option<CharSeq> {
    match erased_class(&iterable.ty())?.internal_name().as_str() {
        "kotlin/String" => Some(CharSeq::String),
        "kotlin/CharSequence" => Some(CharSeq::Sequence),
        "java/lang/StringBuilder" => Some(CharSeq::Builder),
        _ => None,
    }
}

/// Pushes the receiver of a character loop: the slot it was stored in, or its value again (a constant
/// `ldc`), with the `checkcast` of a `StringBuilder` read as a `CharSequence`.
fn push_chars<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    iterable: &Expr<'a>,
    object: Option<u16>,
    descriptor: &str,
    kind: CharSeq,
) -> Result<(), String> {
    match object {
        Some(slot) => code.load(descriptor, slot),
        None => {
            expression(code, facades, iterable)?;
        }
    }
    if kind == CharSeq::Builder {
        code.insn(Insn::Type(
            op::CHECKCAST,
            "java/lang/CharSequence".to_owned(),
        ));
    }
    Ok(())
}

/// A `for` over a `String`, `CharSequence` or `StringBuilder`: an indexed loop, as kotlinc's
/// `CharSequenceIterationHandler` and `StringIterationHandler` lower it. The receiver is a temporary
/// unless it is a `val` local, a parameter or a constant (`IndexedGetIterationHandler.build`,
/// `Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/loops/handlers/IndexedGetIterationHandlers.kt:IndexedGetIterationHandler.build`).
/// The `String` length is cached in a temporary (`canCacheLast`), the others read `length()` at each test.
/// The receiver's slot, the index and the length come in that order, the element after them.
/// The in-place and constant cases are derived from kotlinc output (`for (c in s)` on a parameter,
/// `for (c in "ab")`, `for (c in s)` on a `var` or a smart cast: `astore` to a temporary).
#[allow(clippy::too_many_arguments)]
fn char_sequence_loop<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    loop_key: u32,
    variable: LocalId,
    iterable: &Expr<'a>,
    kind: CharSeq,
    body: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    code.line(line);
    let scope = code.open_scope();
    let object_descriptor = descriptor(&iterable.ty())?;
    let finish = code.new_label();
    let object = match iterable {
        Expr::GetLocal { id, .. }
            if code.slots.contains_key(id)
                && !code.shared_locals.contains(id)
                && !code.var_locals.contains(id)
                && code.slot_of(*id).1 == object_descriptor =>
        {
            Some(code.slot_of(*id).0)
        }
        Expr::Const { .. } => None,
        other => {
            let slot = code.temporary(&object_descriptor);
            if expression(code, facades, other)? != object_descriptor {
                return Err(
                    "a for loop over a character sequence of another type is not lowered yet"
                        .to_owned(),
                );
            }
            code.store(&object_descriptor, slot);
            code.free_temporaries(slot + 1);
            Some(slot)
        }
    };
    let index = code.temporary("I");
    code.push_int(0);
    code.store("I", index);
    let length = if kind == CharSeq::String {
        let slot = code.temporary("I");
        push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/String".to_owned(),
            "length".to_owned(),
            "()I".to_owned(),
            false,
        ));
        code.store("I", slot);
        Some(slot)
    } else {
        None
    };
    let increment = code.new_label();
    let head = code.here();
    code.set_loop(loop_key, increment, finish);
    code.load("I", index);
    match length {
        Some(slot) => code.load("I", slot),
        None => {
            push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "java/lang/CharSequence".to_owned(),
                "length".to_owned(),
                "()I".to_owned(),
                true,
            ));
        }
    }
    code.insn(Insn::Jump(op::IF_ICMPGE, finish));
    push_chars(code, facades, iterable, object, &object_descriptor, kind)?;
    code.load("I", index);
    if kind == CharSeq::String {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/String".to_owned(),
            "charAt".to_owned(),
            "(I)C".to_owned(),
            false,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            "java/lang/CharSequence".to_owned(),
            "charAt".to_owned(),
            "(I)C".to_owned(),
            true,
        ));
    }
    let inner = code.open_scope();
    let slot = code.next_slot();
    code.store("C", slot);
    let start = code.here();
    name_inline_local(code, variable);
    code.declare(variable, "C", start, false);
    // A body that ends with an `if` jumps past its then-branch to the increment, as kotlinc's does.
    match tail_if(body) {
        Some(tail) => {
            loop_tail_if(code, facades, tail, increment)?;
        }
        None => branch(code, facades, body)?,
    }
    let end = code.new_label();
    code.mark(end);
    code.close_scope(inner, end);
    code.mark(increment);
    code.line_at(increment, line);
    code.insn(Insn::Iinc(i32::from(index), 1));
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.close_scope(scope, finish);
    Ok(())
}

/// A local of an inline function's body is named with its `$iv` per depth, as kotlinc names it.
fn name_inline_local(code: &mut Code<'_>, id: LocalId) {
    if !code.frames.is_empty() && code.marker_scope.is_empty() {
        let ivs = "$iv".repeat(code.frames.len());
        if let Some(name) = code.names.get_mut(&id)
            && name != "_"
            && !name.starts_with('<')
        {
            name.push_str(&ivs);
        }
    }
}

/// The parts of a loop body that ends with an `if` without `else`: the statements before it, and the
/// `if`'s condition, its then-branch and its line.
type TailIf<'r, 'a> = (&'r [Statement<'a>], &'r Expr<'a>, &'r Expr<'a>, u32);

fn tail_if<'r, 'a>(body: &'r Expr<'a>) -> Option<TailIf<'r, 'a>> {
    let Expr::Block { statements, .. } = body else {
        return None;
    };
    let (
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise: None,
            line,
            ..
        }),
        rest,
    ) = statements.split_last()?
    else {
        return None;
    };
    Some((rest, condition, then, *line))
}

/// A loop body that ends with an `if` without `else`, as kotlinc lowers it: the `if`'s false branch jumps to
/// the loop's `head` itself. Returns whether the then-branch falls through, so that the loop goes back to
/// `head` after it (the caller writes that `goto`, after the loop's variables end).
fn loop_tail_if<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    (rest, condition, then, line): TailIf<'_, 'a>,
    head: usize,
) -> Result<bool, String> {
    let scope = code.open_scope();
    block_statements(code, facades, rest)?;
    code.line(line);
    jump(code, facades, condition, head, false)?;
    branch(code, facades, then)?;
    let end = code.here();
    code.close_scope(scope, end);
    Ok(!ends_with_return(then))
}

/// Whether a class is a function type of reflection, `KFunction` with its arity (`KFunction1`).
pub fn is_reflect_function(id: &kt_front::names::ClassId) -> bool {
    id.package == "kotlin.reflect"
        && id
            .relative
            .strip_prefix("KFunction")
            .is_some_and(|arity| !arity.is_empty() && arity.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a type has type arguments that a `Signature` writes: a class with type arguments, or an
/// array whose element does (an array of a plain class has none).
pub fn has_type_arguments(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => {
            args.first().is_some_and(|argument| match argument {
                TypeArg::Type(Variance::In, _) => false,
                TypeArg::Type(_, element) => has_type_arguments(element),
                _ => false,
            })
        }
        Type::Class { args, .. } => !args.is_empty(),
        // A platform type is written as its lower bound (`MutableIterator<Event>`).
        Type::Flexible(lower, _) => has_type_arguments(lower),
        _ => false,
    }
}

/// The metadata reference to a type parameter: a parameter of the class (in `class_scope`) by its
/// index, or any other parameter of the scope by its name.
pub fn type_parameter_reference(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Option<kt_metadata::TypeParamRef> {
    let Type::Param { id, .. } = ty else {
        return None;
    };
    if let Some(index) = class_scope.iter().position(|(param, _)| param == id) {
        return Some(kt_metadata::TypeParamRef::Class(index as i32));
    }
    scoped_type_parameter(ty, scope).map(kt_metadata::TypeParamRef::Name)
}

/// The name of a type parameter in the scope, as the `Signature` of a use of it writes it.
pub fn scoped_type_parameter(ty: &Type, scope: &[(TypeParamId, String)]) -> Option<String> {
    match ty {
        Type::Param { id, .. } => scope
            .iter()
            .find(|(param, _)| param == id)
            .map(|(_, name)| name.clone()),
        _ => None,
    }
}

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

impl MappingMode {
    fn skip_declaration_site_wildcards(self) -> bool {
        self == MappingMode::Return
    }

    fn skip_declaration_site_wildcards_if_possible(self) -> bool {
        matches!(
            self,
            MappingMode::Parameter | MappingMode::Return | MappingMode::Contravariant
        )
    }

    // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:toGenericArgumentMode
    fn argument_mode(self, effective: Variance) -> MappingMode {
        match (self, effective) {
            (MappingMode::Parameter, Variance::Invariant) => MappingMode::Return,
            (MappingMode::Return, Variance::In) => MappingMode::Contravariant,
            (mode, _) => mode,
        }
    }
}

/// The variance of a use of a type parameter: the projection, or else the declared variance; a
/// projection against the declared variance is a star (`out`).
// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/typeUtil.kt:getEffectiveVariance
fn effective_variance(declared: Variance, projection: Variance) -> Variance {
    if declared == Variance::Invariant {
        return projection;
    }
    if projection == Variance::Invariant || projection == declared {
        return declared;
    }
    Variance::Out
}

/// Whether a type is a final class (not an enum class) whose arguments cannot be more precise
/// either, so that `out` it is the type itself.
// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/TypeSystemCommonBackendContext.kt:canHaveSubtypesIgnoringNullability
fn can_have_subtypes(ty: &Type, module: &Module<'_>) -> bool {
    match ty {
        Type::Flexible(lower, _) => can_have_subtypes(lower, module),
        Type::Class { id, args, .. } => {
            let class = module.class_variance(id);
            let final_class = class.final_class || id.internal_name() == "kotlin/Array";
            if !final_class {
                return true;
            }
            for (index, argument) in args.iter().enumerate() {
                let TypeArg::Type(projection, argument) = argument else {
                    return true;
                };
                let declared = class
                    .parameters
                    .get(index)
                    .copied()
                    .unwrap_or(Variance::Invariant);
                match effective_variance(declared, *projection) {
                    Variance::Out if can_have_subtypes(argument, module) => return true,
                    Variance::In if !is_any_type(argument) => return true,
                    _ => {}
                }
            }
            false
        }
        _ => true,
    }
}

// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/TypeSystemCommonBackendContext.kt:isMostPreciseContravariantArgument
fn is_any_type(ty: &Type) -> bool {
    match ty {
        Type::Flexible(lower, _) => is_any_type(lower),
        Type::Class { id, .. } => id.internal_name() == "kotlin/Any",
        _ => false,
    }
}

/// The wildcard of a type argument: `-` (`? super`), `+` (`? extends`) or none.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:getVarianceForWildcard
fn wildcard_variance(
    declared: Variance,
    projection: Variance,
    argument: &Type,
    mode: MappingMode,
    module: &Module<'_>,
) -> Variance {
    if declared == Variance::Invariant {
        return projection;
    }
    if mode.skip_declaration_site_wildcards() {
        return Variance::Invariant;
    }
    if projection == Variance::Invariant || projection == declared {
        if mode.skip_declaration_site_wildcards_if_possible() {
            if declared == Variance::Out && !can_have_subtypes(argument, module) {
                return Variance::Invariant;
            }
            if declared == Variance::In && is_any_type(argument) {
                return Variance::Invariant;
            }
        }
        return declared;
    }
    Variance::Out
}

/// The generic form of a class type, as a `Signature` attribute writes it: its descriptor with the
/// type arguments in angle brackets, such as `Ljava/util/List<Ljava/lang/String;>;`, without
/// wildcards.
pub fn generic_descriptor(ty: &Type, scope: &[(TypeParamId, String)]) -> Result<String, String> {
    generic_text(ty, None, scope, MappingMode::Plain)
}

/// The generic form of a field's or a result's type, as kotlinc's `getOptimalModeForReturnType`
/// maps it: the declaration-site variance of the type arguments is not written (a use-site
/// projection of an invariant parameter is), except under a contravariant argument, where every
/// argument has its wildcard unless it cannot be more precise (`Function1<Function1<? super
/// Request, ? extends R>, Function1<Request, R>>`).
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingModeExtensions.kt:getOptimalModeForReturnType
pub fn return_generic_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Return)
}

/// The generic form of a parameter's type, as kotlinc's `getOptimalModeForValueParameter` maps
/// it: a wildcard for each type argument whose declared variance the use does not repeat, unless
/// the argument cannot be more precise (a final class, `Any` for `in`); an invariant argument's own
/// arguments are mapped as a return type's.
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingModeExtensions.kt:getOptimalModeForValueParameter
pub fn parameter_generic_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Parameter)
}

/// The generic form of a type in `TypeMappingMode.GENERIC_ARGUMENT` (an upper bound of a type
/// parameter): every declaration-site wildcard is written.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/state/KotlinTypeMapper.kt:writeFormalTypeParameter
pub fn generic_argument_descriptor(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: &Module<'_>,
) -> Result<String, String> {
    generic_text(ty, Some(module), scope, MappingMode::Generic)
}

// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericArguments
// Kotlin: compiler/backend.common.jvm/src/org/jetbrains/kotlin/types/AbstractTypeMapper.kt:mapArrayType
fn generic_text(
    ty: &Type,
    module: Option<&Module<'_>>,
    scope: &[(TypeParamId, String)],
    mode: MappingMode,
) -> Result<String, String> {
    if let Some(name) = scoped_type_parameter(ty, scope) {
        return Ok(format!("T{name};"));
    }
    match ty {
        Type::Flexible(lower, _) => generic_text(lower, module, scope, mode),
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => {
            match args.first() {
                Some(TypeArg::Type(Variance::In, _)) => Ok(format!("[{OBJECT_DESCRIPTOR}")),
                Some(TypeArg::Type(variance, element)) => Ok(format!(
                    "[{}",
                    generic_argument(element, module, scope, mode.argument_mode(*variance))?
                )),
                _ => Ok(format!("[{OBJECT_DESCRIPTOR}")),
            }
        }
        Type::Class { id, args, .. } if !args.is_empty() => {
            // A function type of reflection is `KFunction` of its result, as kotlinc writes it.
            let reflect = is_reflect_function(id);
            let name = if reflect {
                "kotlin/reflect/KFunction".to_owned()
            } else {
                class_internal_name(ty)?
            };
            let declared = module.map(|module| module.class_variance(id).parameters);
            let mut text = format!("L{name}<");
            for (index, argument) in args.iter().enumerate() {
                if reflect && index + 1 != args.len() {
                    continue;
                }
                let variance = match &declared {
                    _ if reflect => Variance::Out,
                    Some(declared) => declared.get(index).copied().unwrap_or(Variance::Invariant),
                    None => Variance::Invariant,
                };
                match argument {
                    // `In<Nothing>` is `In<*>`.
                    TypeArg::Type(_, argument)
                        if module.is_some() && variance == Variance::In && is_nothing(argument) =>
                    {
                        text.push('*')
                    }
                    TypeArg::Type(projection, argument) => {
                        if let Some(module) = module.filter(|_| mode != MappingMode::Plain) {
                            text.push_str(
                                match wildcard_variance(
                                    variance,
                                    *projection,
                                    argument,
                                    mode,
                                    module,
                                ) {
                                    Variance::In => "-",
                                    Variance::Out => "+",
                                    Variance::Invariant => "",
                                },
                            );
                        }
                        let argument_mode =
                            mode.argument_mode(effective_variance(variance, *projection));
                        text.push_str(&generic_argument(argument, module, scope, argument_mode)?)
                    }
                    TypeArg::Star => text.push('*'),
                }
            }
            text.push_str(">;");
            Ok(text)
        }
        // `Nothing` in a generic position is `Void`, as kotlinc writes it.
        other if is_nothing(other) => Ok("Ljava/lang/Void;".to_owned()),
        other => descriptor(other),
    }
}

fn generic_argument(
    ty: &Type,
    module: Option<&Module<'_>>,
    scope: &[(TypeParamId, String)],
    mode: MappingMode,
) -> Result<String, String> {
    match ty {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => Ok(UNIT_OBJECT.to_owned()),
        // A value class is a type argument as its class, which is boxed, not as its underlying type.
        Type::Class { id, .. } if value_class_underlying(id).is_some() => {
            Ok(format!("L{};", jvm_name(&id.internal_name())))
        }
        other => {
            let descriptor = generic_text(other, module, scope, mode)?;
            Ok(crate::lambda::boxed(&descriptor))
        }
    }
}

/// A type in a `Signature` attribute, where a type parameter in the scope is its `T<name>;` reference.
pub fn generic_type_signature(
    ty: &Type,
    scope: &[(TypeParamId, String)],
) -> Result<String, String> {
    generic_text(ty, None, scope, MappingMode::Plain)
}

/// A supertype in a `Signature` attribute: its generic form in `TypeMappingMode.SUPER_TYPE`, with
/// invariant type arguments at top level (and declaration-site wildcards on nested type arguments,
/// `GENERIC_ARGUMENT`, when `module` is given), which are boxed.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/kotlin/TypeMappingMode.kt:SUPER_TYPE
pub fn supertype_generic(
    ty: &Type,
    scope: &[(TypeParamId, String)],
    module: Option<&Module<'_>>,
) -> Result<String, String> {
    match ty {
        Type::Class { id, args, .. } if !args.is_empty() => {
            let mode = if module.is_some() {
                MappingMode::Generic
            } else {
                MappingMode::Plain
            };
            let mut text = format!("L{}<", jvm_name(&id.internal_name()));
            for argument in args {
                match argument {
                    TypeArg::Type(Variance::Invariant, argument) => {
                        text.push_str(&generic_argument(argument, module, scope, mode)?)
                    }
                    other => return Err(format!("type argument {other:?} is not lowered yet")),
                }
            }
            text.push_str(">;");
            Ok(text)
        }
        // `Nothing` in a generic position is `Void`, as kotlinc writes it.
        other if is_nothing(other) => Ok("Ljava/lang/Void;".to_owned()),
        other => descriptor(other),
    }
}

/// The `abbreviated_type` metadata reference of a type expanded from a typealias, when it has one.
pub fn type_alias_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Option<kt_metadata::AliasRef>, String> {
    let Some(abbrev) = ty.abbreviated() else {
        return Ok(None);
    };
    Ok(Some(kt_metadata::AliasRef {
        class_name: abbrev.id.internal_name(),
        nullable: abbrev.nullable,
        arguments: type_args_refs(class_scope, scope, &abbrev.args)?,
    }))
}

/// A full `TypeSignature` metadata reference (used for upper bounds and `vararg` elements).
pub fn type_signature_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<kt_metadata::TypeSignature, String> {
    match type_parameter_reference(class_scope, scope, ty) {
        Some(reference) => Ok(kt_metadata::TypeSignature {
            class_name: String::new(),
            nullable: is_marked_nullable(ty),
            arguments: Vec::new(),
            type_parameter: Some(reference),
            alias: None,
            extension: false,
            flexible: None,
        }),
        None => Ok(kt_metadata::TypeSignature {
            class_name: metadata_class(ty)?,
            nullable: is_marked_nullable(ty),
            arguments: type_argument_refs(class_scope, scope, ty)?,
            type_parameter: None,
            alias: type_alias_ref(class_scope, scope, ty)?,
            extension: ty.is_extension_function(),
            flexible: flexible_type_ref(class_scope, scope, ty)?,
        }),
    }
}

/// The type arguments of a class type as the metadata records them: a class by its name, or a type
/// parameter by its reference.
pub fn type_argument_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    let Type::Class { args, .. } = ty else {
        return Ok(Vec::new());
    };
    type_args_refs(class_scope, scope, args)
}

/// A platform type of a declaration (`ThreadLocal<MessageDigest!>!`) as the metadata writes it whole,
/// or `None` for any other type.
pub fn flexible_type_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    ty: &Type,
) -> Result<Option<kt_metadata::TypeArgRef>, String> {
    match ty {
        Type::Flexible(..) => plain_type_arg_ref(class_scope, scope, ty).map(Some),
        _ => Ok(None),
    }
}

/// The metadata reference of one type argument's type, without its projection. A platform type
/// (`Event!`) keeps both bounds (`TypeArgRef::Flexible`).
fn plain_type_arg_ref(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    argument: &Type,
) -> Result<kt_metadata::TypeArgRef, String> {
    if let Type::Flexible(lower, upper) = argument {
        return Ok(kt_metadata::TypeArgRef::Flexible {
            lower: Box::new(plain_type_arg_ref(class_scope, scope, lower)?),
            upper: Box::new(plain_type_arg_ref(class_scope, scope, upper)?),
        });
    }
    let nullable = is_marked_nullable(argument);
    let parameter_name = argument.parameter_name().map(str::to_owned);
    let plain = match type_parameter_reference(class_scope, scope, argument) {
        Some(reference) => kt_metadata::TypeArgRef::Param {
            reference,
            nullable,
            parameter_name,
            definitely_not_null: argument.is_definitely_not_null(),
        },
        None => {
            let alias = type_alias_ref(class_scope, scope, argument)?.map(Box::new);
            match argument {
                Type::Class { args, .. } if !args.is_empty() => kt_metadata::TypeArgRef::Generic {
                    class: metadata_class(argument)?,
                    nullable,
                    arguments: type_argument_refs(class_scope, scope, argument)?,
                    alias,
                    parameter_name,
                    extension: argument.is_extension_function(),
                },
                _ => kt_metadata::TypeArgRef::Class {
                    name: metadata_class(argument)?,
                    nullable,
                    alias,
                    parameter_name,
                },
            }
        }
    };
    Ok(plain)
}

/// The metadata references of a list of type arguments, such as those a typealias use gives.
pub fn type_args_refs(
    class_scope: &[(TypeParamId, String)],
    scope: &[(TypeParamId, String)],
    args: &[TypeArg],
) -> Result<Vec<kt_metadata::TypeArgRef>, String> {
    args.iter()
        .map(|argument| match argument {
            TypeArg::Type(use_site, argument) => {
                // A platform type whose lower bound is enhanced (a Java `toString()`) is written as
                // that enhanced type, not as the platform type (derived from kotlinc output).
                let enhanced = match argument {
                    Type::Flexible(lower, _) => lower.is_enhanced(),
                    other => other.is_enhanced(),
                };
                let mut plain = match argument {
                    Type::Flexible(lower, _) if enhanced => {
                        plain_type_arg_ref(class_scope, scope, lower)?
                    }
                    _ => plain_type_arg_ref(class_scope, scope, argument)?,
                };
                if enhanced {
                    plain = kt_metadata::TypeArgRef::Enhanced {
                        argument: Box::new(plain),
                    };
                }
                Ok(match use_site {
                    Variance::Invariant => plain,
                    Variance::In => kt_metadata::TypeArgRef::Projected {
                        projection: kt_metadata::PROJECTION_IN,
                        argument: Box::new(plain),
                    },
                    Variance::Out => kt_metadata::TypeArgRef::Projected {
                        projection: kt_metadata::PROJECTION_OUT,
                        argument: Box::new(plain),
                    },
                })
            }
            TypeArg::Star => Ok(kt_metadata::TypeArgRef::Star),
        })
        .collect()
}

/// The JVM class of a Kotlin built-in class: the collection interfaces are the `java.util` ones.
/// The metadata keeps the Kotlin name.
pub fn jvm_name(internal: &str) -> String {
    if let Some(name) = internal.strip_prefix("kotlin/")
        && matches!(
            name,
            "String"
                | "CharSequence"
                | "Comparable"
                | "Number"
                | "Throwable"
                | "Enum"
                | "Cloneable"
        )
    {
        return format!("java/lang/{name}");
    }
    if let Some(arity) = internal.strip_prefix("kotlin/Function")
        && arity.parse::<u32>().is_ok()
    {
        return format!("kotlin/jvm/functions/Function{arity}");
    }
    match internal {
        "kotlin/Any" => "java/lang/Object",
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JavaToKotlinClassMap.kt:init
        "kotlin/concurrent/atomics/AtomicInt" => "java/util/concurrent/atomic/AtomicInteger",
        "kotlin/concurrent/atomics/AtomicLong" => "java/util/concurrent/atomic/AtomicLong",
        "kotlin/concurrent/atomics/AtomicBoolean" => "java/util/concurrent/atomic/AtomicBoolean",
        "kotlin/concurrent/atomics/AtomicReference" => {
            "java/util/concurrent/atomic/AtomicReference"
        }
        "kotlin/concurrent/atomics/AtomicIntArray" => {
            "java/util/concurrent/atomic/AtomicIntegerArray"
        }
        "kotlin/concurrent/atomics/AtomicLongArray" => {
            "java/util/concurrent/atomic/AtomicLongArray"
        }
        "kotlin/concurrent/atomics/AtomicArray" => {
            "java/util/concurrent/atomic/AtomicReferenceArray"
        }
        "kotlin/collections/List" | "kotlin/collections/MutableList" => "java/util/List",
        "kotlin/collections/Collection" | "kotlin/collections/MutableCollection" => {
            "java/util/Collection"
        }
        "kotlin/collections/Set" | "kotlin/collections/MutableSet" => "java/util/Set",
        "kotlin/collections/Map" | "kotlin/collections/MutableMap" => "java/util/Map",
        "kotlin/collections/Map$Entry" | "kotlin/collections/MutableMap$MutableEntry" => {
            "java/util/Map$Entry"
        }
        "kotlin/collections/Iterable" | "kotlin/collections/MutableIterable" => {
            "java/lang/Iterable"
        }
        "kotlin/collections/Iterator" | "kotlin/collections/MutableIterator" => {
            "java/util/Iterator"
        }
        "kotlin/collections/ListIterator" | "kotlin/collections/MutableListIterator" => {
            "java/util/ListIterator"
        }
        other => other,
    }
    .to_owned()
}

/// The operands of a chain of `String.plus` calls, in order: a nested `plus` is one builder, as
/// kotlinc concatenates a chain of strings.
fn string_operands<'b, 'a>(expr: &'b Expr<'a>, out: &mut Vec<&'b Expr<'a>>) {
    if let Expr::Call {
        function,
        dispatch: Some(left),
        extension: None,
        args,
        safe: false,
        ..
    } = expr
        && let Owner::Class(class) = &function.owner
        && class.internal_name() == "kotlin/String"
        && function.name == "plus"
        && let [Argument::Value(right)] = args.as_slice()
    {
        string_operands(left, out);
        string_operands(right, out);
    } else if let Expr::Template { parts, .. } = expr {
        for part in parts {
            string_operands(part, out);
        }
    } else if let Some(receiver) = to_string_receiver(expr) {
        // A `toString()` in a concatenation is its receiver, which the builder appends.
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/FlattenStringConcatenationLowering.kt:collectStringConcatenationArguments
        string_operands(receiver, out);
    } else {
        out.push(expr);
    }
}

/// The receiver of a call of `Any.toString()` (or an override of it, not through `super`) or of
/// the `Any?.toString()` extension.
fn to_string_receiver<'b, 'a>(expr: &'b Expr<'a>) -> Option<&'b Expr<'a>> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        safe: false,
        ..
    } = expr
    else {
        return None;
    };
    if function.name != "toString" || !args.is_empty() || !function.params.is_empty() {
        return None;
    }
    // A `toString()` declared by a Java class is not `Any.toString` nor an override with overridden
    // symbols in the IR, so it stays a call (`formatter.toString() + s`).
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/FlattenStringConcatenationLowering.kt:isToString
    if matches!(function.origin, kt_front::symbols::Origin::Java)
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() != "java/lang/Object")
    {
        return None;
    }
    // The `toString()` of an unsigned value is the class's own call, not `Any.toString`: kotlinc keeps it
    // (`u.toString() + "x"` is `Integer.toUnsignedString(I)`, appended as a `String`; derived from kotlinc output,
    // fixture uprint15u13f1 and sweep s15u13f1a).
    if dispatch.as_deref().is_some_and(|receiver| {
        matches!(
            receiver.ty(),
            Type::Class { id, nullable: false, .. }
                if matches!(id.internal_name().as_str(), "kotlin/UInt" | "kotlin/ULong")
        )
    }) {
        return None;
    }
    match (dispatch.as_deref(), extension.as_deref(), &function.owner) {
        (Some(Expr::Super { .. }), _, _) => None,
        (Some(receiver), None, Owner::Class(_)) => Some(receiver),
        (None, Some(receiver), Owner::Package { package, .. }) if package == "kotlin" => {
            Some(receiver)
        }
        _ => None,
    }
}

/// Loads the extension receiver with this key: the receiver of the method or of the lambda that
/// captured it, or a field of an anonymous object's member.
pub fn load_receiver<'a>(code: &mut Code<'a>, key: u32, ty: &Type) -> Result<String, String> {
    let descriptor = descriptor(ty)?;
    if let Some((slot, slot_descriptor)) = code.inline_receivers.get(&key).cloned() {
        code.load(&slot_descriptor, slot);
        return Ok(slot_descriptor);
    }
    if let Some((slot, slot_descriptor)) = code.receiver_hoists.get(&key).cloned() {
        code.load(&slot_descriptor, slot);
        return Ok(slot_descriptor);
    }
    // The receiver of the innermost receiver lambda is `this` only for its own key; another receiver
    // (the enclosing function's, `payload` in `run { use { } }`) is one of the outer receivers.
    let matches_key = |found: Option<u32>| found.is_none_or(|found| found == key);
    let slot = if matches_key(code.receiver_key) {
        code.receiver
    } else {
        code.outer_receivers
            .iter()
            .rev()
            .find(|(slot, found)| slot.is_some() && matches_key(*found))
            .and_then(|(slot, _)| *slot)
    };
    if let Some(slot) = slot {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    let (field, field_descriptor) = code
        .receiver_fields
        .get(&key)
        .cloned()
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "`this` of an extension receiver outside its function".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(
        op::GETFIELD,
        this_class,
        field,
        field_descriptor.clone(),
    ));
    Ok(field_descriptor)
}

/// The name of the field or parameter that holds the captured extension receiver with this key.
pub fn receiver_capture_name<'a>(code: &Code<'a>, key: u32) -> Result<String, String> {
    if let Some((field, _)) = code.receiver_fields.get(&key) {
        return Ok(field.clone());
    }
    if code.inline_receivers.contains_key(&key) {
        return Ok(format!("$this_{}", code.callee));
    }
    if let Some(name) = &code.receiver_name {
        return Ok(format!("$this_{name}"));
    }
    // The receiver of an inlined lambda with a receiver is the `this` slot of the expansion.
    if code.receiver.is_some() {
        return Ok(format!("$this_{}", code.callee));
    }
    Err("a receiver is captured outside its function".to_owned())
}

/// Loads the `this` of the code's own class, which is what a captured `this` holds.
pub fn load_current_this<'a>(code: &mut Code<'a>) -> Result<String, String> {
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "`this` is not available in a static method".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "`this` is not available here yet".to_owned())?;
    let descriptor = format!("L{this_class};");
    code.load(&descriptor, slot);
    Ok(descriptor)
}

/// Loads the `this` of the class `class`: the receiver of the method, or of the object whose
/// `this$0` field holds the enclosing class's `this` (a member of an anonymous object).
pub fn load_this<'a>(code: &mut Code<'a>, class: &ClassId) -> Result<String, String> {
    let name = class.internal_name();
    let descriptor = format!("L{name};");
    if let Some((slot, receiver)) = code.inline_this.clone()
        && receiver == descriptor
    {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    let slot = code.this_slot;
    // In an inlined lambda's body an object's `this` is its singleton too: the lambda is not a
    // member of the object.
    // Kotlin: compiler/fir/fir2ir/src/org/jetbrains/kotlin/fir/backend/Fir2IrVisitor.kt:shouldGenerateReceiverAsSingletonReference
    let in_lambda = !code.marker_scope.is_empty() && object_singleton(&name).is_some();
    if code.this_class.as_deref() == Some(name.as_str())
        && !in_lambda
        && let Some(slot) = slot
    {
        code.load(&descriptor, slot);
        return Ok(descriptor);
    }
    // An object's (or a companion's) `this` outside its own methods is its singleton, as kotlinc
    // reads it.
    if let Some((owner, field)) = object_singleton(&name) {
        code.insn(Insn::Field(op::GETSTATIC, owner, field, descriptor.clone()));
        return Ok(descriptor);
    }
    match (code.outer_field.clone(), slot, code.this_class.clone()) {
        (Some((outer, field, outer_descriptor)), Some(slot), Some(this_class)) if outer == name => {
            code.load(&format!("L{this_class};"), slot);
            code.insn(Insn::Field(
                op::GETFIELD,
                this_class,
                field,
                outer_descriptor.clone(),
            ));
            Ok(outer_descriptor)
        }
        _ => Err(format!("`this` of {name} is not available here yet")),
    }
}

/// The descriptor of a local that has been declared, in its slot or its field.
pub fn local_descriptor<'a>(code: &Code<'a>, id: LocalId) -> Result<String, String> {
    if let Some((_, descriptor)) = code.slots.get(&id) {
        return Ok(descriptor.clone());
    }
    code.captured_fields
        .get(&id)
        .map(|(_, descriptor)| descriptor.clone())
        .ok_or_else(|| "a local variable is not lowered yet".to_owned())
}

/// The operand of a smart cast whose own type is a `Throwable` (a caught `Exception` tested with
/// `is`), which a thrown value needs no cast of.
fn throwable_smart_cast<'b, 'a>(
    facades: &Module<'a>,
    branch: &'b Expr<'a>,
) -> Option<&'b Expr<'a>> {
    let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = branch
    else {
        return None;
    };
    let mut queue = vec![operand.ty()];
    let mut seen = HashSet::new();
    while let Some(ty) = queue.pop() {
        let Ok(found) = descriptor(&ty) else {
            continue;
        };
        if matches!(
            found.as_str(),
            "Ljava/lang/Throwable;"
                | "Ljava/lang/Exception;"
                | "Ljava/lang/RuntimeException;"
                | "Ljava/lang/Error;"
        ) {
            return Some(operand);
        }
        let Type::Class { id, .. } = &ty else {
            continue;
        };
        let internal = id.internal_name();
        if seen.insert(internal.clone())
            && let Some(supertypes) = facades.direct_supertypes(&internal)
        {
            queue.extend(supertypes.iter().cloned());
        }
    }
    None
}

/// The lines of the links of a safe-call chain under its last link, from the receiver inwards: the
/// line of each safe access (`?.f()`, `?.p`).
fn chain_link_lines(receiver: &Expr<'_>) -> Vec<u32> {
    let mut lines = Vec::new();
    let mut link = receiver;
    loop {
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        match link {
            Expr::Call {
                safe: true,
                dispatch,
                extension,
                line,
                ..
            } => {
                lines.push(*line);
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => break,
                }
            }
            Expr::GetProperty {
                safe: true,
                dispatch,
                extension,
                line,
                ..
            } => {
                lines.push(*line);
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => break,
                }
            }
            _ => break,
        }
    }
    lines
}

fn unwrap_smart_cast<'a, 'b>(mut expr: &'b Expr<'a>) -> &'b Expr<'a> {
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = expr
    {
        expr = operand;
    }
    expr
}

/// Whether a safe-call chain starts with an inline call's value (`find { }?.second?.parseDate()`): its
/// innermost link after the safe links is an inline call.
fn chain_starts_inline(receiver: &Expr<'_>) -> bool {
    let mut link = receiver;
    let mut safe_links = 0;
    loop {
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        match link {
            Expr::Call {
                safe: true,
                dispatch,
                extension,
                ..
            }
            | Expr::GetProperty {
                safe: true,
                dispatch,
                extension,
                ..
            } => {
                safe_links += 1;
                match extension.as_deref().or(dispatch.as_deref()) {
                    Some(inner) => link = inner,
                    None => return false,
                }
            }
            Expr::Call { function, .. } => return safe_links > 0 && function.flags.inline,
            _ => return false,
        }
    }
}

/// A safe access `receiver?.f(args)` or `receiver?.p`: the receiver is tested with `dup; ifnull`,
/// and the access takes the value that stays on the stack. A null receiver is the result: its `pop`
/// and `aconst_null`. `access` builds the access on the stacked receiver.
fn safe_access<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    smart: Option<Type>,
    fallback: Option<&Expr<'a>>,
    access_line: u32,
    access: impl FnOnce(Expr<'a>) -> Expr<'a>,
) -> Result<String, String> {
    // The temporaries of a folded chain are variables of its block: their slots are free again
    // once the whole chain is lowered.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitBlock
    let outermost = code.chain_null.is_none();
    let entry_slot = code.next_slot;
    let result = safe_access_link(
        code,
        facades,
        receiver,
        smart,
        fallback,
        access_line,
        access,
    );
    if outermost && code.next_slot > entry_slot {
        code.next_slot = entry_slot;
    }
    result
}

fn safe_access_link<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    smart: Option<Type>,
    fallback: Option<&Expr<'a>>,
    access_line: u32,
    access: impl FnOnce(Expr<'a>) -> Expr<'a>,
) -> Result<String, String> {
    // The safe access is a block whose temporary holds the receiver: its declaration marks the
    // line where the receiver starts, before the receiver is computed.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // A link of a chain (`a?.b?.c`) jumps to the null exit of the whole chain, and leaves its value for
    // the next link, as kotlinc folds the chain.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    let chain_null = code.chain_null.take();
    let chain_builder = std::mem::take(&mut code.chain_builder);
    let chain_elvis = std::mem::take(&mut code.chain_elvis);
    let inline_access = std::mem::take(&mut code.safe_inline_access);
    let builder_access = std::mem::take(&mut code.safe_builder_access);
    // The left side of an elvis statement is discarded, and its right side runs on the null path.
    let discarding = std::mem::take(&mut code.safe_discard) && fallback.is_some();
    let receiver_start = expr_start_line(receiver);
    // A safe access on a line of its own (`r.header("h")\n?.let { }`): the line entries between the
    // receiver's temporary's store and its loads keep kotlinc from folding the temporary into `dup`s
    // (`TemporaryVariablesEliminationTransformer`), so the receiver is stored, tested and read again
    // on their lines, and the null path pushes `null` itself (derived from kotlinc output).
    // The receiver's line: its own (a call's name), else where it starts.
    // A link of a chain reads the temporary of the link before it, whose expression starts where
    // the chain starts (derived from kotlinc output).
    let receiver_is_link = {
        let mut link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        matches!(
            link,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let receiver_line = if receiver.line() != 0 && !(receiver_is_link && receiver_start != 0) {
        receiver.line()
    } else {
        receiver_start
    };
    let multiline = chain_null.is_none()
        && !discarding
        && access_line != 0
        && receiver_line != 0
        && access_line != receiver_line
        && !code.in_reference
        && code.frames.is_empty();
    // A local that is the receiver of a link before a `String.plus` with its temporary is tested and read
    // again, as in a multiline chain: the null label has a predecessor that is not rewritable, so
    // `simplifyKnownSafeCallPatterns` rewrites none of its jumps (derived from kotlinc output, `safechain15s4b`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:simplifyKnownSafeCallPatterns
    let local_receiver = (multiline || chain_builder) && matches!(receiver, Expr::GetLocal { .. });
    // With an elvis, its value is stored in a temporary of its own too, tested and read again.
    // A value that is never null needs no temporary of the elvis.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/nullCheck/RedundantNullCheckMethodTransformer.kt
    let fused = std::mem::take(&mut code.safe_fused);
    let elvis_temporary = multiline && !local_receiver && fallback.is_some() && !fused;
    // The receiver is a link of a chain (`a()?.b\n?.let { }`), whose temporaries all stay.
    let chain_receiver = {
        let mut link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = link
        {
            link = operand;
        }
        matches!(
            link,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let multiline_chain = multiline && !local_receiver && chain_receiver;
    if multiline && !local_receiver && (fallback.is_none() || multiline_chain) {
        // The access's line, then the receiver's, both at the receiver's first instruction. A
        // chain keeps the line of its start before them (derived from kotlinc output).
        let access_mapped = code.map_line(access_line);
        let start_mapped = code.map_line(receiver_start);
        if multiline_chain {
            while code.line_is_at_end() {
                code.lines.pop();
            }
            // The folded chain is a `when` on the first link's line whose condition is the `&&`s
            // of the links' tests, each on its link's line, outermost first: the first link's line,
            // the last's, the ones before it down to the second, then the start (derived from
            // kotlinc output: `header(..)\n?.trim()\n?.takeIf { }\n?.substringAfter(' ')` has
            // 126, 128, 127, 125).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:foldSafeCall
            // With an elvis, the folded `when` is the elvis's, on the line where the chain starts.
            let links = chain_link_lines(receiver);
            let first = links
                .last()
                .copied()
                .filter(|line| *line != 0 && fallback.is_none());
            let first_mapped = first.map_or(start_mapped, |line| code.map_line(line));
            code.raw_line(first_mapped);
            code.raw_line(access_mapped);
            for line in links.iter().take(links.len().saturating_sub(1)) {
                if *line != 0 {
                    let mapped = code.map_line(*line);
                    code.raw_line(mapped);
                }
            }
            code.raw_line(start_mapped);
        } else if code.line_is_at_end() && code.last_line() == Some(start_mapped) {
            code.lines.pop();
        }
        if !multiline_chain {
            code.raw_line(access_mapped);
            code.raw_line(start_mapped);
        }
    } else if multiline && local_receiver {
        code.line(access_line);
    } else if receiver_start != 0 {
        code.line(receiver_start);
    }
    let null = chain_null.unwrap_or_else(|| code.new_label());
    // The receiver of a link is the previous link with a smart cast to its non-null type.
    let mut link = receiver;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        ..
    } = link
    {
        link = operand;
    }
    let chained = matches!(
        link,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    );
    if chained {
        code.chain_null = Some(null);
        code.chain_elvis = fallback.is_some();
    }
    // The receiver of a safe call on an inline call's value (`fold { }?.joinToString()`) is stored in a
    // temporary, allocated before the receiver's expansion, that is tested and read again; the null path
    // then pushes `null` itself (kotlinc's `astore; aload; ifnull; aload; ..; aconst_null`). An `@InlineOnly`
    // value (`takeIf`, `let`) is not stored: kotlinc tests it with `dup; ifnull` (measured on fixture
    // `unitlet15s8a`, `e1`, `e6`; derived from kotlinc output).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt
    // A `String.plus` of a link's value (`s?.trim()?.plus("a")`) keeps the link's temporary: its access
    // starts with `new StringBuilder`, not with the `aload` that `isRewritableSafeCallPart` requires.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:isRewritableSafeCallPart
    let temporary_receiver = chain_null.is_none()
        && !discarding
        && ((fallback.is_none()
            && matches!(link, Expr::Call { function, .. }
                if function.flags.inline && !crate::library::is_inline_only(facades, function)))
            || (multiline && !local_receiver)
            || (builder_access && chained));
    // A chain whose last link keeps its temporary (a link on a line of its own) keeps every link's:
    // kotlinc folds a chain's `aload; ifnull; aload` into `dup`s only when every link matches, and
    // the line entries of that link keep it from matching. The folded chain's temporaries are taken
    // in the order the links run (derived from kotlinc output: `cookie(..)?.value\n?.let { }`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/temporaryVals/TemporaryVariablesEliminationTransformer.kt:isRewritableSafeCallPart
    let inner_temp = chain_null.is_some() && code.chain_temps;
    let outer_chain_temp = temporary_receiver && chained && multiline && !local_receiver;
    // A link's temporary is taken before its receiver is computed, unless the receiver is a link
    // itself, whose own temporary comes first.
    let late_slot = chained && (inner_temp || outer_chain_temp);
    // The folded chain declares each link's temporary in the condition of the link before it,
    // after that link's receiver is tested and before its access (`{ val t1 = a; t1 != null } &&
    // { val t2 = t1.let { }; t2 != null }`), and an elvis's temporary after the last link's test:
    // a variable takes its slot before its initializer is lowered.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:foldSafeCall
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    let grant_link_temp = std::mem::take(&mut code.link_temp_request);
    // Every link that keeps its temporary asks the link before it, so that `t2` of
    // `getOrNull(1)?.split(",")\n?.filter { }` comes before `split`'s `vararg` array (derived from
    // kotlinc output, `safechain15s4`).
    let temporary_slot = ((temporary_receiver || inner_temp) && !late_slot)
        .then(|| code.temporary("Ljava/lang/Object;"));
    // A link folded into `dup`s still declares its temporary where kotlinc does, and the slot stays
    // until the chain ends: kotlinc removes the unused slot afterwards, which moves only the slots
    // of values above it that are used (`split`'s `vararg` array under `map`'s frame,
    // `safechaininline15s3a`). The first link's is taken before its receiver.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    // So does a single safe call: a local declared after it in an inlined lambda takes the unused
    // slot, which the lambda's renumbering then moves past the slots used before it
    // (`elvisretslot15s4a`, `DefaultCookieStorage.retrieve`).
    let folded_link = temporary_slot.is_none() && !late_slot;
    if folded_link && !chained && !(inline_access && matches!(receiver, Expr::GetLocal { .. })) {
        code.temporary("Ljava/lang/Object;");
    }
    let request_link_temp = late_slot || (folded_link && chained);
    let chain_temps = code.chain_temps;
    if chained {
        code.chain_temps = inner_temp || outer_chain_temp;
    }
    code.link_temp_request = request_link_temp;
    code.initializer_expansion =
        matches!(link, Expr::Call { function, .. } if function.flags.inline);
    code.chain_builder = builder_access && chained && temporary_receiver;
    let receiver_descriptor = expression(code, facades, receiver);
    code.chain_builder = false;
    code.initializer_expansion = false;
    code.link_temp_request = false;
    let granted = code.link_temp_granted.take();
    // The receiver's expression frees its temporaries, the granted one too: it stays taken.
    if let Some(slot) = granted
        && code.next_slot <= slot
    {
        code.next_slot = slot + 1;
    }
    code.chain_temps = chain_temps;
    if inner_temp && matches!(link, Expr::Call { function, .. } if function.flags.inline) {
        code.chain_from_inline = true;
    }
    let temporary_slot = temporary_slot
        .or(granted.filter(|_| late_slot))
        .or_else(|| late_slot.then(|| code.temporary("Ljava/lang/Object;")));
    code.chain_null = None;
    let mut receiver_descriptor = receiver_descriptor?;
    let end = code.new_label();
    // The receiver read from a link's temporary is on the line where the chain starts, which the
    // access's inline call compares with its own line (`receiver_before`: the call's line, then a
    // `nop`, after the receiver's store; derived from kotlinc output, `safechain15s4`).
    let link_receiver = chained && (inner_temp || multiline_chain) && temporary_slot.is_some();
    let stacked = Expr::GetLocal {
        id: STACKED,
        ty: smart.clone().unwrap_or_else(|| receiver.ty()),
        line: if link_receiver {
            receiver_line
        } else {
            receiver.line()
        },
    };
    let plain = access(stacked);
    // An inline call with markers marks its own line, after its receiver's store, on a `nop`
    // (derived from kotlinc output, `safechain15s4`).
    let marks_own_line = matches!(&plain, Expr::Call { function, .. }
        if function.flags.inline
            && function.flags.body_class.is_some()
            && !crate::library::is_inline_only(facades, function));
    // A link of a chain whose temporary stays marks the lines of its test as a safe access on a
    // line of its own does (derived from kotlinc output).
    let link_marks = inner_temp
        && temporary_slot.is_some()
        && access_line != 0
        && receiver_line != 0
        && access_line != receiver_line
        && !code.in_reference
        && code.frames.is_empty();
    let marks = multiline || link_marks;
    if let Some(slot) = temporary_slot {
        // The temporary's initializer marks its line before its value is coerced: a line written
        // after an inline call's result cast (`firstOrNull { }` to `Cookie`) moves to the cast.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        if inner_temp
            && code.line_is_at_end()
            && matches!(code.insns.last(), Some(Insn::Label(_)))
            && let Some(cast) = code
                .insns
                .iter()
                .rposition(|insn| !matches!(insn, Insn::Label(_)))
            && matches!(code.insns[cast], Insn::Type(op::CHECKCAST, _))
            && let Some((_, line)) = code.lines.pop()
        {
            let label = code.new_label();
            code.insns.insert(cast, Insn::Label(label));
            code.lines.push((label, line));
        }
        // An elvis receiver's temporary is stored on the elvis's first line, before the access's line
        // is written again for the test (derived from kotlinc output: `(a()\n?: b())?.c` stores the
        // join value on line 8 and tests it on line 9).
        let mut elvis_link = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = elvis_link
        {
            elvis_link = operand;
        }
        if marks && matches!(elvis_link, Expr::Elvis { .. }) && receiver_line != 0 {
            let start = code.map_line(receiver_line);
            code.raw_line(start);
        }
        code.store(&receiver_descriptor, slot);
        if marks {
            code.line(access_line);
        }
        code.load(&receiver_descriptor, slot);
        code.insn(Insn::Jump(op::IFNULL, null));
        // An `@InlineOnly` access without arguments (`?.trim()`) takes the receiver's load into its
        // body (`InplaceArgumentsMethodTransformer`): the call's line stays before it, on a `nop`,
        // and the load keeps its own line (derived from kotlinc output: `HeaderKt.bearerToken`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/InplaceArgumentsMethodTransformer.kt:transformCall
        let in_place_access = marks
            && matches!(&plain, Expr::Call { function, args, .. }
                if function.flags.inline
                    && function.flags.body_class.is_some()
                    && crate::library::is_inline_only(facades, function)
                    && args.is_empty());
        if in_place_access {
            let access_mapped = code.map_line(access_line);
            code.line_forced(access_mapped);
            code.op(op::NOP);
            code.call_line_marked = true;
        }
        // The temporary's load of an inline receiver (`it.p.takeIf { }?.let { }`) is on the line where the
        // receiver starts, not on the call's line (derived from kotlinc output, `takelet15s5d`: `line 4`
        // at the `aload` of the unboxed `let` parameter).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
        if marks {
            let inline_receiver = matches!(link, Expr::Call { function, .. } if function.flags.inline)
                && receiver_start != 0;
            code.line(if inline_receiver {
                receiver_start
            } else {
                receiver_line
            });
        }
        // A `String.plus` access builds its `StringBuilder` before it reads the temporary, so the read
        // is its first part's (`new StringBuilder; dup; <init>; aload t; append`).
        if builder_access {
            code.stacked_temp = Some((slot, receiver_descriptor.clone()));
        } else {
            code.load(&receiver_descriptor, slot);
        }
        // The access marks its own line at its first instruction; an extension call whose receiver
        // is cast to its parameter's type marks it after the cast (`?.joinToString("/")` of a
        // `List`; derived from kotlinc output).
        let cast_extension_receiver = matches!(&plain, Expr::Call { function, extension: Some(_), .. }
            if !function.flags.inline
                && function.receiver.as_ref().and_then(|ty| descriptor(ty).ok())
                    .is_some_and(|wanted| wanted.starts_with('L') && wanted != receiver_descriptor));
        // An inline call without a lambda literal (`?.let(lookup)`) stores the receiver in its
        // parameter first, unmarked; its body marks the line (derived from kotlinc output).
        let stored_receiver = matches!(&plain, Expr::Call { function, args, .. }
            if function.flags.inline
                && function.flags.body_class.is_some()
                && !args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
        // An inline call with markers on a chain's temporary marks its line itself (above).
        let marked_by_call = (link_marks || multiline_chain) && marks_own_line;
        if marks && !cast_extension_receiver && !stored_receiver && !marked_by_call {
            code.line(access_line);
            // An inline call with a lambda whose body stores its receiver (`?.takeIf { }`) moves
            // that line past the store, as kotlinc marks a call after its arguments (derived from
            // kotlinc output: `HeaderKt.bearerToken`).
            code.stacked_call_line = matches!(&plain, Expr::Call { function, args, .. }
                if function.flags.inline
                    && function.flags.body_class.is_some()
                    && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
        }
    } else if local_receiver {
        // A local is tested and read again, on the access's and the receiver's lines.
        code.insn(Insn::Jump(op::IFNULL, null));
        code.line(receiver_line);
        expression(code, facades, receiver)?;
        if !marks_own_line {
            code.line(access_line);
        }
    } else {
        // The line written after an inline call's result cast (`find { }` to `Pair`) is at the cast,
        // where the expansion ends (derived from kotlinc output, `findsafe15s4`).
        if matches!(link, Expr::Call { function, .. } if function.flags.inline) {
            move_line_before_cast(code);
        }
        // The test of a link's value after an inline call's expansion (`?.let { }?.groupValues`)
        // marks the line again, which kotlinc forgot after inlining: the `!= null` of the folded
        // condition is at the link's offsets (derived from kotlinc output, `ResponseCacheExtKt`).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:irValNotNull
        if chained && access_line != 0 && code.line_reset_at == Some(code.line_count()) {
            let mapped = code.map_line(access_line);
            code.line_mark(mapped);
        }
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
    }
    // A smart cast of the receiver to a primitive (`Long?` to `Long`) is unboxed once it is not null.
    if let Some(target) = &smart
        && receiver_descriptor.starts_with('L')
        && let Ok(wanted) = descriptor(target)
        && !wanted.starts_with('L')
    {
        receiver_descriptor = crate::lambda::unbox_result(code, &wanted)?;
    }
    code.stacked = Some(receiver_descriptor);
    // An inline call that is a link of a chain keeps its parameters' slots while the chain goes on
    // (`header?.takeIf { }?.let(::Decision)`: the `let` takes the slots after `takeIf`'s).
    // A link whose value goes to a temporary of its own frees them (the next link's temporary
    // takes the first one).
    if chain_null.is_some() && !(inner_temp && temporary_slot.is_some()) {
        code.inline_only_argument = true;
    }
    if grant_link_temp {
        code.link_temp_granted = Some(code.temporary("Ljava/lang/Object;"));
    }
    let elvis_slot = elvis_temporary.then(|| code.temporary("Ljava/lang/Object;"));
    // The receiver of an inline `let` read from the temporary is stored in the `let`'s own
    // parameter first, whose slot stays taken under the lambda's parameter (kotlinc's temporary
    // elimination drops the store, and the unused slot goes unless a later local takes it).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    if (multiline || inner_temp) && temporary_slot.is_some() && !local_receiver {
        code.chain_from_inline = true;
    }
    if chained && !local_receiver && chain_starts_inline(receiver) {
        code.chain_from_inline = true;
    }
    // An inline `let` link on a safe call of an argument-less inline call (`s?.trim()?.let { }`) takes
    // its `it` one slot after the free one, as the chain starts with an inline value: kotlinc stores the
    // receiver temporaries before the lambda's parameter and removes them without renumbering
    // (derived from kotlinc `-Xno-optimize` output, `safelet15s4bs`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/common/Util.kt:removeUnusedLocalVariables
    if chained
        && !local_receiver
        && matches!(&plain, Expr::Call { function, .. } if function.flags.inline)
        && matches!(unwrap_smart_cast(receiver), Expr::Call { safe: true, function, args, .. } if function.flags.inline && args.is_empty())
    {
        code.chain_from_inline = true;
    }
    // The value of an elvis statement's left call is discarded (kotlinc pushes nothing for it).
    code.statement_call = discarding && matches!(plain, Expr::Call { .. });
    let closed_before = code.closed.len();
    // The receiver link reads a local directly (`header?.toLongOrNull()`), not a call's value.
    // Derived from kotlinc output (`letlongslot15s7`: `header` is a parameter; `request.header(..)?.toLongOrNull()`
    // keeps its frame (`URLConnectionHttpClient.invoke`), see `expand_call`).
    let local_link = {
        let mut inner = receiver;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = inner
        {
            inner = operand;
        }
        chained
            && matches!(inner, Expr::Call { dispatch, extension, .. }
                if [dispatch, extension].iter().any(|r| matches!(r.as_deref(), Some(Expr::GetLocal { .. }))))
    };
    let outer_local_link = STACKED_LOCAL_LINK.with(|flag| flag.replace(local_link));
    // A `takeIf` link of a chain keeps the copy of its receiver in its slot after the call, as kotlinc
    // does (derived from kotlinc output: `?.takeIf { }?.let { }` has `$this$takeIf` in slot 6 while the
    // `let`'s `it` takes slot 7, `trimchain15s5d`).
    code.keep_receiver_copy = chained
        && matches!(&plain, Expr::Call { function, args, .. }
            if function.flags.inline
                && function.name == "takeIf"
                && args.iter().any(|a| matches!(a, Argument::Value(Expr::Lambda(_)))));
    code.chain_statement_link = chain_null.is_some() && !chain_elvis;
    let result = expression(code, facades, &plain);
    code.chain_statement_link = false;
    code.keep_receiver_copy = false;
    STACKED_LOCAL_LINK.with(|flag| flag.set(outer_local_link));
    // The first slot of the access's inlined lambda frame (the `let`'s parameter), if it has one.
    let lambda_frame_start = code.closed[closed_before.min(code.closed.len())..]
        .iter()
        .map(|node| node.index as u16)
        .min();
    if chain_null.is_none() {
        code.chain_from_inline = false;
    }
    code.statement_call = false;
    code.inline_only_argument = false;
    let mut result = result?;
    if code.stacked.take().is_some() {
        return Err("a safe access does not use its receiver".to_owned());
    }
    // An erased generic result (`List<String>.get`) is cast to its type before the paths join.
    if result == "Ljava/lang/Object;"
        && let Ok(wanted) = descriptor(&plain.ty())
        && (wanted.starts_with('L') || wanted.starts_with('['))
        && wanted != result
    {
        code.insn(Insn::Type(op::CHECKCAST, class_constant_name(&wanted)));
        result = wanted;
    }
    // An erased property of a type parameter (`Pair<String, Int>.second`) read as a primitive in an elvis
    // is unboxed from `Number`, as kotlinc does it on the not-null path (derived from kotlinc output,
    // `safeunbox15s1g`).
    if result == "Ljava/lang/Object;"
        && fallback.is_some()
        && let Ok(wanted) = descriptor(&plain.ty())
        && matches!(wanted.as_str(), "I" | "J" | "D" | "F" | "Z" | "C")
        && matches!(&plain, Expr::GetProperty { property: kt_front::fir::PropertyTarget::Property(symbol), .. } if matches!(symbol.ty, Type::Param { .. }))
    {
        result = crate::lambda::unbox_result(code, &wanted)?;
    }
    if chain_null.is_some() && result != "V" {
        let result = crate::lambda::box_value(code, &result);
        // The next link's temporary is stored on this link's line, written again after an inline
        // call's expansion (derived from kotlinc output).
        // After a plain call the line is the current one already: kotlinc's mark is deduplicated.
        if link_marks && !code.line_is_at_end() {
            let access_mapped = code.map_line(access_line);
            code.line_mark(access_mapped);
            code.line_after_expansion = false;
        }
        return Ok(result);
    }
    if result == "V" {
        // A safe access of a `Unit` result leaves no value on either path.
        // After an inline call's expansion kotlinc has forgotten its line: the null path's `null`
        // (popped, then a `nop`) marks the safe call's line again (derived from kotlinc output:
        // `h?.forEach { }` has `pop; nop` on the call's line).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        let null_line = (!discarding
            && code.line_reset_at == Some(code.line_count())
            && matches!(&plain, Expr::Call { function, .. }
                if function.flags.inline && function.flags.body_class.is_some()))
        .then_some(if receiver_start != 0 {
            receiver_start
        } else {
            access_line
        })
        .filter(|line| *line != 0);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if let Some(line) = null_line {
            let mapped = code.map_line(line);
            code.raw_line(mapped);
        }
        code.op(op::POP);
        if null_line.is_some() {
            code.op(op::NOP);
        }
        if discarding && let Some(fallback) = fallback {
            // The elvis is a statement: its right side runs when the receiver is null, and its value
            // is discarded.
            if fallback.line() != 0 {
                code.line(fallback.line());
            }
            let right = expression(code, facades, fallback)?;
            discard(code, &right);
        }
        code.mark(end);
        return Ok("V".to_owned());
    }
    let inline_call_line = match &plain {
        Expr::Call {
            function,
            args,
            line,
            ..
        } if function.flags.inline
            && function.flags.body_class.is_some()
            && args.iter().any(|a| {
                matches!(
                    a,
                    Argument::Value(Expr::Lambda(_) | Expr::CallableReference { .. })
                )
            }) =>
        {
            Some(*line)
        }
        _ => None,
    };
    let Some(fallback) = fallback else {
        let result = crate::lambda::box_value(code, &result);
        // The inline call's line is written again after its expansion, at the jump over the null
        // path, even when it is the last line (`this?.let { it.trim() }`; derived from kotlinc output).
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        let mut moved_mark = None;
        if let Some(line) = inline_call_line
            && !code.line_is_at_end()
            && std::mem::take(&mut code.lambda_return_line)
            && code.ends_with_nop()
        {
            code.line_after_expansion = false;
            code.line_again(line);
        } else if inline_call_line.is_none()
            && access_line != 0
            && (code.line_is_at_end() || code.line_is_before_end_cast())
        {
            // The line an expansion wrote again after its value (a plain `@InlineOnly` call such as
            // `?.trim()`) is written after the `goto` instead, where kotlinc's mark is the null path's
            // `pop` (derived from kotlinc output: `h(x)?.trim() == "*"`). A source inline call's
            // line, written again before its result's `checkcast` (`p?.pick(..)`), moves the same way:
            // kotlinc forgets the line after an inline call and writes it at the next marked element.
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
            let mapped = code.map_line(access_line);
            if code.last_line() == Some(mapped) {
                code.lines.pop();
                moved_mark = Some(mapped);
            }
        }
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if let Some(mapped) = moved_mark {
            code.line_forced(mapped);
        }
        // A chain's null path is on the first link's line (the folded `when`'s), and the join on
        // the access's.
        if multiline_chain {
            let first = chain_link_lines(receiver)
                .last()
                .copied()
                .filter(|line| *line != 0)
                .unwrap_or(receiver_start);
            let first = code.map_line(first);
            code.raw_line(first);
        } else if let Some(line) = inline_call_line {
            code.raw_line(line);
        } else if code.line_reset_at == Some(code.line_count()) && !builder_access {
            // (A `String.plus` is an intrinsic `StringBuilder`, not an expansion: it writes no line again.)
            // The `null` of the null path marks its line (`visitConst`), new after the access's
            // inline expansion (`?.replace(regex, "")`; derived from kotlinc output). An access on
            // a line of its own has the folded `when`'s line, the access's (`h(n)\n?.lowercase()`).
            let start = code.map_line(if multiline {
                access_line
            } else {
                receiver_start
            });
            code.raw_line(start);
        }
        if temporary_slot.is_none() && !local_receiver {
            code.op(op::POP);
        }
        code.op(op::ACONST_NULL);
        code.mark(end);
        if multiline_chain {
            let access = code.map_line(access_line);
            code.raw_line(access);
        }
        return Ok(result);
    };
    if let Some(slot) = elvis_slot {
        // The elvis's temporary is declared on the line where the elvis starts, after the access's
        // line written again; its test jumps to the right side, as the receiver's does.
        let result = crate::lambda::box_value(code, &result);
        let access_mapped = code.map_line(access_line);
        let start_mapped = code.map_line(receiver_start);
        // The access's line is written again only when kotlinc forgot it (after an inline call's
        // expansion); after a plain call it is the current line already.
        if !code.line_is_at_end()
            && (code.line_reset_at == Some(code.line_count())
                || code.last_line() != Some(access_mapped))
        {
            code.raw_line(access_mapped);
        }
        code.raw_line(start_mapped);
        code.line_after_expansion = false;
        code.store(&result, slot);
        code.load(&result, slot);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.load(&result, slot);
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        if fallback.line() != 0 {
            code.line(fallback.line());
        }
        let right = expression(code, facades, fallback)?;
        if !right.starts_with('L') && !right.starts_with('[') && !is_nothing(&fallback.ty()) {
            return Err("the sides of an elvis have different types".to_owned());
        }
        code.mark(end);
        return Ok(result);
    }
    if let Some(line) = inline_call_line {
        code.raw_line(line);
    }
    // The elvis: a primitive result is never null (`goto end`), and neither is a new object (the end of
    // `?.let(::SamplingDecision)`, which kotlinc's `RedundantNullCheckMethodTransformer` knows), while
    // another reference result is checked with `dup; ifnonnull end` before falling through to the
    // shared `pop` + fallback.
    // A `Unit` value (a `let` whose block returns `Unit`) is never tested: kotlinc takes it as it is.
    // Nor is a local known not to be null (`out?.let { t } ?: ""` with a checked `t: String`).
    let mut never_null =
        code.top_is_new_object() || is_unit(&plain.ty()) || code.top_is_non_null_local();
    // A wrapper result with a primitive right side (`s?.toDoubleOrNull() ?: 1.0`) is unboxed where it is
    // not null, and the elvis is primitive: `dup; ifnull null; doubleValue; goto end` (derived from
    // kotlinc output, `Header.findQValue`).
    let unboxed = descriptor(&fallback.ty()).ok().filter(|wanted| {
        !wanted.starts_with('L')
            && wanted != "V"
            && !is_nothing(&fallback.ty())
            && crate::lambda::boxed(wanted) == result
    });
    // A primitive value of an elvis whose right side is a reference is boxed, and is not null.
    let mut boxed_primitive = false;
    if !result.starts_with('L')
        && !result.starts_with('[')
        && descriptor(&fallback.ty()).is_ok_and(|right| right.starts_with('L'))
    {
        // The safe call's value, boxed for the elvis, is on the line where the safe call starts
        // when its receiver is on a line of its own (derived from kotlinc output, `letelvis15s4`).
        if multiline && inline_call_line.is_some() && receiver_start != 0 {
            let start = code.map_line(receiver_start);
            code.raw_line(start);
        }
        result = crate::lambda::box_value(code, &result);
        never_null = true;
        boxed_primitive = true;
    }
    if let Some(wanted) = unboxed {
        let method = match wanted.as_str() {
            "I" => "intValue",
            "B" => "byteValue",
            "S" => "shortValue",
            "Z" => "booleanValue",
            "C" => "charValue",
            "J" => "longValue",
            "D" => "doubleValue",
            _ => "floatValue",
        };
        let wrapper = crate::lambda::boxed(&wanted);
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            wrapper[1..wrapper.len() - 1].to_owned(),
            method.to_owned(),
            format!("(){wanted}"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, end));
        result = wanted;
    } else if (result.starts_with('L') || result.starts_with('[')) && !never_null {
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNONNULL, end));
    } else {
        code.insn(Insn::Jump(op::GOTO, end));
    }
    code.mark(null);
    // A receiver held in a temporary left nothing on the stack for the null path.
    if temporary_slot.is_none() && !local_receiver {
        code.op(op::POP);
    }
    if fallback.line() != 0 {
        code.line(fallback.line());
    }
    // The elvis's temporary, which kotlinc's optimizations remove when the value is never null,
    // keeps its slot while the right side runs (derived from kotlinc output: `LocalCookie`).
    // A boxed value's temporary takes the first slot of the left side's inlined lambda frame: kotlinc
    // numbers the frame after the receiver's temporary, which its optimizations remove, and the elvis's
    // temporary after it too, so the right side starts one slot after the frame's start (derived from
    // kotlinc output: `LocalCookie.isExpired`, `letelvis15s4`).
    // A right side that is a safe access takes its own temporary first, which follows the
    // elvis's (derived from kotlinc output, `letelvis15s4`).
    let right_temporary = {
        let mut right = fallback;
        while let Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } = right
        {
            right = operand;
        }
        matches!(
            right,
            Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
        )
    };
    let elvis_saved = code.save_slots();
    if fused {
        let mut frame_slot = false;
        if boxed_primitive
            && let Some(start) = lambda_frame_start
            && start >= elvis_saved
        {
            code.set_next_slot(start);
            frame_slot = true;
        }
        if !(frame_slot && right_temporary) {
            code.temporary("Ljava/lang/Object;");
        }
    }
    let right = expression(code, facades, fallback);
    code.free_temporaries(elvis_saved);
    let mut right = right?;
    // A primitive that is the wrapper of the left side's type is boxed to it.
    if !right.starts_with('L') && crate::lambda::boxed(&right) == result {
        right = crate::lambda::box_value(code, &right);
    }
    if right != result
        && !(right.starts_with('L') && result.starts_with('L'))
        && !is_nothing(&fallback.ty())
    {
        return Err("the sides of an elvis have different types".to_owned());
    }
    code.mark(end);
    Ok(result)
}

/// Moves a line entry at the end of the code, after a cast, to the cast: kotlinc marks the line
/// where an inline call's expansion ends, before its result is coerced.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitVariable
fn move_line_before_cast(code: &mut Code<'_>) {
    if code.line_is_at_end()
        && matches!(code.insns.last(), Some(Insn::Label(_)))
        && let Some(cast) = code
            .insns
            .iter()
            .rposition(|insn| !matches!(insn, Insn::Label(_)))
        && matches!(code.insns[cast], Insn::Type(op::CHECKCAST, _))
        && let Some((_, line)) = code.lines.pop()
    {
        let label = code.new_label();
        code.insns.insert(cast, Insn::Label(label));
        code.lines.push((label, line));
    }
}

/// A safe call `receiver?.f(args)`, as a safe access of the call on the stacked receiver.
/// A safe property access `receiver?.p`, with the elvis's right side as its null value if there is one.
fn safe_property_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &kt_front::fir::PropertyTarget<'a>,
    receiver: &Expr<'a>,
    ty: &Type,
    line: u32,
    fallback: Option<&Expr<'a>>,
) -> Result<String, String> {
    let compare = code.safe_compare.take();
    // Compared on the not-null path, the property has its own (not-null) type.
    let mut ty = ty.clone();
    if compare.is_some()
        && let Type::Class { nullable, .. } = &mut ty
    {
        *nullable = false;
    }
    // A property declared with a type parameter (`Pair<String, Int>.second`) is erased to `Object`, and
    // an elvis of the safe read takes the selector's own primitive type (`Int`), unboxed from `Number`
    // on the not-null path, with no null test of the value (derived from kotlinc output, `safeunbox15s1g`).
    let erased_selector = fallback.is_some()
        && compare.is_none()
        && matches!(property, kt_front::fir::PropertyTarget::Property(symbol) if matches!(symbol.ty, Type::Param { .. }));
    if erased_selector && let Type::Class { nullable: true, .. } = &ty {
        let mut primitive = ty.clone();
        if let Type::Class { nullable, .. } = &mut primitive {
            *nullable = false;
        }
        if descriptor(&primitive)
            .is_ok_and(|d| matches!(d.as_str(), "I" | "J" | "D" | "F" | "Z" | "C" | "B" | "S"))
        {
            ty = primitive;
        }
    }
    safe_access(code, facades, receiver, None, fallback, line, |stacked| {
        let access = Expr::GetProperty {
            property: property.clone(),
            dispatch: Some(Box::new(stacked)),
            extension: None,
            safe: false,
            ty: ty.clone(),
            line,
        };
        match compare {
            Some((right, line)) => Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                left: Box::new(access),
                right: Box::new(right),
                line,
            },
            None => access,
        }
    })
}

/// Whether `left == right` compares a safe access with a primitive value (`a?.f() == true`).
fn is_safe_primitive_equality(left: &Expr<'_>, right: &Expr<'_>) -> bool {
    matches!(
        left,
        Expr::Call { safe: true, .. } | Expr::GetProperty { safe: true, .. }
    ) && !is_marked_nullable(&right.ty())
        && !is_null_constant(right)
        && descriptor(&right.ty()).is_ok_and(|d| matches!(d.as_str(), "Z" | "I" | "C" | "B" | "S"))
}

/// `a?.f() == v` with a primitive `v`: the comparison is made on the access's value where the
/// receiver is not null, and is `false` where it is.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/JvmSafeCallChainFoldingLowering.kt:visitCall
fn safe_primitive_equality<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    left: &Expr<'a>,
    right: &Expr<'a>,
    line: u32,
) -> Result<String, String> {
    let fallse = Expr::Const {
        value: kt_front::fir::Constant::Boolean(false),
        ty: Type::boolean(),
        line: 0,
    };
    code.safe_compare = Some((right.clone(), line));
    let result = match left {
        Expr::GetProperty {
            property,
            dispatch: Some(receiver),
            ty,
            line,
            ..
        } => safe_property_with(code, facades, property, receiver, ty, *line, Some(&fallse)),
        _ => safe_call_with(code, facades, left, Some(&fallse)),
    };
    code.safe_compare = None;
    let result = result?;
    if result != "Z" {
        return Err("a safe comparison of another value is not lowered yet".to_owned());
    }
    Ok(result)
}

/// `String.plus` with one argument, whose access is a `StringBuilder` (`p?.plus("a")`).
fn on_dispatch_string_plus(
    function: &FunctionSymbol<'_>,
    args: &[Argument<'_>],
    has_extension: bool,
) -> bool {
    !has_extension
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == "kotlin/String")
        && function.name == "plus"
        && matches!(args, [Argument::Value(_)])
}

fn safe_call_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    expr: &Expr<'a>,
    fallback: Option<&Expr<'a>>,
) -> Result<String, String> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        type_args,
        args,
        ty,
        line,
        ..
    } = expr
    else {
        return Err("a safe call is a call".to_owned());
    };
    let mut receiver = extension
        .as_deref()
        .or(dispatch.as_deref())
        .ok_or_else(|| format!("a safe call of `{}` has no receiver", function.name))?;
    // The receiver is tested for `null` as it is: a smart cast to its non-null type comes after the test.
    let mut smart = None;
    while let Expr::TypeOp {
        operator: kt_front::fir::TypeOperator::SmartCast,
        operand,
        target,
        ..
    } = receiver
        && descriptor(target).is_ok_and(|wanted| !wanted.starts_with('L'))
    {
        smart = Some(target.clone());
        receiver = operand;
    }
    if platform_wrapper_primitive(receiver).is_some() {
        return Err(format!(
            "a safe call of `{}` on a platform `Int!`/`Long!` is not lowered yet (row 15r35aq15)",
            function.name
        ));
    }
    // The explicit receiver of `?.` is the extension receiver when there is one: a member extension
    // of an implicit dispatch receiver (a companion) is called on it.
    let on_dispatch = dispatch.is_some() && extension.is_none();
    // An inline `let` reads its receiver as the lambda's parameter: a primitive smart cast is unboxed there,
    // not before the null test (kotlinc's `dup; ifnull; checkcast Number; longValue; lstore`).
    let smart = if function.flags.inline && function.name == "let" {
        None
    } else {
        smart
    };
    // The call on the receiver found not null has the function's own result type: a `let` whose
    // block gives a `Boolean` gives it unboxed (derived from kotlinc output: `LocalCookie.isExpired`).
    // With an elvis, the value is coerced to the elvis's type after the call (a primitive is boxed
    // after the expansion); alone, the call's value is the nullable one (derived from kotlinc output).
    let call_ty = if fallback.is_some()
        && function.flags.inline
        && function.type_params.len() == type_args.len()
        && !is_marked_nullable(&function.return_type)
    {
        let map: HashMap<TypeParamId, TypeArg> = function
            .type_params
            .iter()
            .zip(type_args)
            .map(|(id, argument)| (*id, TypeArg::Type(Variance::Invariant, argument.clone())))
            .collect();
        let own = kt_front::session::substitute(&function.return_type, &map);
        if is_nullable(&own) { ty.clone() } else { own }
    } else {
        ty.clone()
    };
    // A primitive value is boxed on the not-null path, which kotlinc then knows is not null
    // (`RedundantNullCheckMethodTransformer`), so no temporary of the elvis stays.
    code.safe_fused = fallback.is_some()
        && !is_marked_nullable(&call_ty)
        && descriptor(&call_ty)
            .is_ok_and(|d| !d.starts_with('L') && !d.starts_with('[') && d != "V");
    let compare = code.safe_compare.take();
    if compare.is_some() {
        code.safe_fused = false;
    }
    code.safe_inline_access = function.flags.inline;
    code.safe_builder_access = on_dispatch_string_plus(function, args, extension.is_some());
    // `x?.let { } ?: y` in an inlined lambda's body: kotlinc's IR temporaries of the elvis, of the
    // safe call and the `let`'s receiver take slots of the lambda's frame before the `let`'s own
    // locals. Their code is folded into `dup`s, so the slots stay unused, but an inline call after
    // them lays its locals over the `let`'s, and the lambda's `LocalVariablesSorter` then gives those
    // locals the `let`'s numbers (derived from kotlinc output and `-Xno-optimize`, `flatspill15s7c`:
    // `$this$flatMapTo` takes the slot of the inner `let`'s `r`, and the `flatMap` receiver a new one).
    // At the method level the unused slots are dropped (`removeUnusedLocalVariables`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    let phantom_saved = code.save_slots();
    if !code.lambda_scope.is_empty()
        && fallback.is_some()
        && function.flags.inline
        && function.name == "let"
    {
        for _ in 0..3 {
            code.temporary(OBJECT_DESCRIPTOR);
        }
    }
    let phantom_on = code.save_slots() != phantom_saved;
    let result = safe_access(code, facades, receiver, smart, fallback, *line, |stacked| {
        let stacked = Box::new(stacked);
        let (dispatch, extension) = if on_dispatch {
            (Some(stacked), None)
        } else {
            (dispatch.clone(), Some(stacked))
        };
        let call = Expr::Call {
            function: function.clone(),
            dispatch,
            extension,
            type_args: type_args.clone(),
            args: args.clone(),
            safe: false,
            ty: call_ty.clone(),
            line: *line,
            end_line: *line,
        };
        match compare {
            Some((right, line)) => Expr::Equality {
                operator: kt_front::fir::EqualityOperator::Equals,
                left: Box::new(call),
                right: Box::new(right),
                line,
            },
            None => call,
        }
    });
    if phantom_on {
        code.free_temporaries(phantom_saved);
    }
    result
}

/// `when (p) { null -> null; else -> p.E }` over an unnamed subject that is a local, where the `else`
/// is a call on the subject: kotlinc lowers it as the safe call `p?.E` (`aload_0; dup; ifnull L; ..;
/// L: pop; aconst_null`). Returns that safe call, with the subject as its receiver.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitWhen
// (derived from kotlinc output: `when (p) { null -> null; else -> p.pick(b) }` has the safe call's bytecode).
fn null_when_as_safe_call<'a>(
    temporary: LocalId,
    value: &Expr<'a>,
    branches: &[kt_front::fir::WhenBranch<'a>],
) -> Option<Expr<'a>> {
    let [first, second] = branches else {
        return None;
    };
    let null_branch = matches!(
        first.conditions.as_slice(),
        [Expr::Equality { operator: kt_front::fir::EqualityOperator::Equals, left, right, .. }]
            if matches!(&**left, Expr::GetLocal { id, .. } if *id == temporary)
                && matches!(&**right, Expr::Const { value: kt_front::fir::Constant::Null, .. })
    ) && matches!(
        first.body,
        Expr::Const {
            value: kt_front::fir::Constant::Null,
            ..
        }
    );
    if !null_branch || !second.conditions.is_empty() {
        return None;
    }
    let Expr::Call {
        function,
        dispatch,
        extension,
        type_args,
        args,
        line: call_line,
        end_line,
        ..
    } = &second.body
    else {
        return None;
    };
    // The receiver is the subject, as it is or smart cast to its non-null type.
    // The subject is read as its temporary or as the local it is copied from.
    let Expr::GetLocal { id: source, .. } = value else {
        return None;
    };
    let source = *source;
    let is_subject = |receiver: &Expr<'a>| {
        let receiver = match receiver {
            Expr::TypeOp {
                operator: kt_front::fir::TypeOperator::SmartCast,
                operand,
                ..
            } => &**operand,
            other => other,
        };
        matches!(receiver, Expr::GetLocal { id, .. } if *id == temporary || *id == source)
    };
    let on_subject = |receiver: &Option<Box<Expr<'a>>>| receiver.as_deref().is_some_and(is_subject);
    // The receiver is the subject's value: the safe call tests it itself, as `p?.E` does.
    let replace = |receiver: &Option<Box<Expr<'a>>>| -> Option<Box<Expr<'a>>> {
        receiver.as_deref()?;
        Some(Box::new(value.clone()))
    };
    let (new_dispatch, new_extension) = if on_subject(extension) {
        (dispatch.clone(), replace(extension))
    } else if on_subject(dispatch) {
        (replace(dispatch), extension.clone())
    } else {
        return None;
    };
    Some(Expr::Call {
        function: function.clone(),
        dispatch: new_dispatch,
        extension: new_extension,
        type_args: type_args.clone(),
        args: args.clone(),
        safe: true,
        // The `when`'s value is the call's, made nullable by the null branch.
        ty: second.body.ty().with_nullable(true),
        line: *call_line,
        end_line: *end_line,
    })
}

/// Loads the value of a local: from its slot, or in a member of an anonymous object from its field.
/// The `Ref` cell of a shared local (row 15r44g): the cell's class, its descriptor, and the descriptor
/// of its `element` field. `IntRef` for `Int`, `ObjectRef` for a reference type (`captures::ref_cell`).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getProvider
fn shared_cell(ty: &Type) -> Result<(String, String, String), String> {
    let cell = match kt_front::captures::ref_cell(ty) {
        Some(cell) => cell,
        None => {
            return Err(
                "a captured `var` of this type is not lowered yet (row 15r44g1)".to_owned(),
            );
        }
    };
    let class = format!("kotlin/jvm/internal/Ref${cell}");
    let element = if cell == "IntRef" {
        "I"
    } else {
        "Ljava/lang/Object;"
    };
    Ok((class.clone(), format!("L{class};"), element.to_owned()))
}

/// The generic signature of a shared local's cell, given the value's signature (`Ref$ObjectRef<T>`);
/// `IntRef` is not generic, so it has none.
pub fn shared_signature(ty: &Type, value: Option<String>) -> Result<Option<String>, String> {
    let (_, cell, _) = shared_cell(ty)?;
    if cell != "Lkotlin/jvm/internal/Ref$ObjectRef;" {
        return Ok(None);
    }
    let value = match value {
        Some(value) => value,
        None => descriptor(ty)?,
    };
    Ok(Some(format!(
        "Lkotlin/jvm/internal/Ref$ObjectRef<{value}>;"
    )))
}

/// The `element` field's descriptor of a cell, from the cell's descriptor in a slot.
fn cell_element(cell: &str) -> (String, String) {
    let class = cell[1..cell.len() - 1].to_owned();
    let element = if class.ends_with("IntRef") {
        "I"
    } else {
        "Ljava/lang/Object;"
    };
    (class, element.to_owned())
}

/// Declares a shared local: `new Ref; dup; invokespecial <init>; astore`, then the value is stored in
/// the cell's `element` (`aload; <value>; putfield`). The local is in the cell's slot from after the
/// `astore`, as kotlinc has it.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:defineSharedValue
fn shared_declaration<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    id: LocalId,
    value: &Expr<'a>,
    line: u32,
) -> Result<(), String> {
    let ty = code
        .types
        .get(&id)
        .cloned()
        .ok_or_else(|| "a shared local has no type".to_owned())?;
    let (class, cell, element) = shared_cell(&ty)?;
    if line != 0 {
        code.line_keeping(line);
    }
    code.insn(Insn::Type(op::NEW, class.clone()));
    code.op(op::DUP);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.clone(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    let slot = code.skip_holes();
    code.store(&cell, slot);
    let start = code.here();
    code.declare(id, &cell, start, false);
    // The field starts at the default value, so a constant default (`0`, `false`, `null`) is not stored.
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:defineSharedValue
    if matches!(
        value,
        Expr::Const {
            value: kt_front::fir::Constant::Int(0)
                | kt_front::fir::Constant::Boolean(false)
                | kt_front::fir::Constant::Null,
            ..
        }
    ) {
        return Ok(());
    }
    code.load(&cell, slot);
    let pushed = expression(code, facades, value)?;
    if pushed != element && !(element.starts_with('L') && pushed.starts_with('L')) {
        return Err(format!(
            "a shared local of {element} is given {pushed} is not lowered yet (row 15r44g1)"
        ));
    }
    code.insn(Insn::Field(
        op::PUTFIELD,
        class,
        "element".to_owned(),
        element,
    ));
    Ok(())
}

/// Loads a captured local for a closure or an object: a shared local's cell itself, not its value
/// (row 15r44g), otherwise its value.
pub fn load_capture<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        code.load(&cell, slot);
        return Ok(cell);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        return Ok(cell);
    }
    load_local(code, id)
}

/// Reads a shared local: `aload` of its cell, then `getfield element`. An `ObjectRef` element is
/// `Object`, so a read of a reference type is checked to the local's type.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getSharedValue
fn load_shared<'a>(
    code: &mut Code<'a>,
    id: LocalId,
    slot: u16,
    cell: &str,
) -> Result<String, String> {
    code.load(cell, slot);
    let declared = code.types.get(&id).cloned();
    read_cell_element(code, cell, declared)
}

/// Reads the `element` of the cell on the stack (`getfield element`). An `ObjectRef` element is
/// `Object`, so a reference type is checked to the declared type of the local.
fn read_cell_element<'a>(
    code: &mut Code<'a>,
    cell: &str,
    declared: Option<Type>,
) -> Result<String, String> {
    let (class, element) = cell_element(cell);
    code.insn(Insn::Field(
        op::GETFIELD,
        class,
        "element".to_owned(),
        element.clone(),
    ));
    if element == "I" {
        return Ok(element);
    }
    let declared = match declared {
        Some(ty) => descriptor(&ty)?,
        None => element.clone(),
    };
    if declared != element && declared.starts_with('L') {
        code.insn(Insn::Type(
            op::CHECKCAST,
            declared[1..declared.len() - 1].to_owned(),
        ));
        return Ok(declared);
    }
    Ok(element)
}

/// Whether a captured field of an anonymous object holds a `Ref` cell (a shared local), by its
/// descriptor (`captured_descriptor`).
pub fn is_cell(descriptor: &str) -> bool {
    descriptor.starts_with("Lkotlin/jvm/internal/Ref$")
}

/// The descriptor of a captured local that a closure or an object takes: its value, or its `Ref`
/// cell when it is shared (row 15r44g3).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getProvider
pub fn captured_descriptor(ty: &Type, shared: bool) -> Result<String, String> {
    if shared {
        Ok(shared_cell(ty)?.1)
    } else {
        descriptor(ty)
    }
}

/// Loads the cell of a captured shared local of an anonymous object (`aload_0; getfield $name`),
/// if the local is one; returns the cell's descriptor.
fn load_captured_cell<'a>(code: &mut Code<'a>, id: LocalId) -> Result<Option<String>, String> {
    if code.slots.contains_key(&id) {
        return Ok(None);
    }
    let Some((name, cell)) = code.captured_fields.get(&id).cloned() else {
        return Ok(None);
    };
    if !is_cell(&cell) {
        return Ok(None);
    }
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(op::GETFIELD, this_class, name, cell.clone()));
    Ok(Some(cell))
}

/// Stores into a shared local: `aload` of its cell, the value, then `putfield element`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:setSharedValue
fn store_shared<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    slot: u16,
    cell: &str,
    value: &Expr<'a>,
) -> Result<(), String> {
    code.load(cell, slot);
    store_element(code, facades, cell, value)
}

/// Stores into the cell on the stack: the value, then `putfield element`.
fn store_element<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    cell: &str,
    value: &Expr<'a>,
) -> Result<(), String> {
    let (class, element) = cell_element(cell);
    let pushed = expression(code, facades, value)?;
    if pushed != element && !(element.starts_with('L') && pushed.starts_with('L')) {
        return Err(format!(
            "an assignment of {pushed} to a shared local of {element} is not lowered yet (row 15r44g1)"
        ));
    }
    code.insn(Insn::Field(
        op::PUTFIELD,
        class,
        "element".to_owned(),
        element,
    ));
    Ok(())
}

pub fn load_local<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        return load_shared(code, id, slot, &cell);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        let declared = code.captured_types.get(&id).cloned();
        return read_cell_element(code, &cell, declared);
    }
    if id == STACKED {
        let descriptor = code
            .stacked
            .take()
            .ok_or_else(|| "a receiver on the stack is missing".to_owned())?;
        if let Some((slot, temp)) = code.stacked_temp.take() {
            code.load(&temp, slot);
        }
        return Ok(descriptor);
    }
    if let Some((slot, descriptor)) = code.slots.get(&id).cloned() {
        code.load(&descriptor, slot);
        if code.boxed_locals.contains(&id) {
            // Unboxed at each use, as kotlinc reads a boxed parameter (`Integer.intValue`).
            let (method, primitive) = match descriptor.as_str() {
                "Ljava/lang/Integer;" => ("intValue", "I"),
                "Ljava/lang/Long;" => ("longValue", "J"),
                "Ljava/lang/Double;" => ("doubleValue", "D"),
                "Ljava/lang/Float;" => ("floatValue", "F"),
                "Ljava/lang/Byte;" => ("byteValue", "B"),
                "Ljava/lang/Short;" => ("shortValue", "S"),
                "Ljava/lang/Boolean;" => ("booleanValue", "Z"),
                "Ljava/lang/Character;" => ("charValue", "C"),
                other => return Ok(other.to_owned()),
            };
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                descriptor[1..descriptor.len() - 1].to_owned(),
                method.to_owned(),
                format!("(){primitive}"),
                false,
            ));
            return Ok(primitive.to_owned());
        }
        return Ok(descriptor);
    }
    let (name, descriptor) = code
        .captured_fields
        .get(&id)
        .cloned()
        .ok_or_else(|| "a local variable is not lowered yet".to_owned())?;
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(
        op::GETFIELD,
        this_class,
        name,
        descriptor.clone(),
    ));
    Ok(descriptor)
}

/// Pushes the operand of a safe cast: the temporary that holds a computed operand, else the operand.
fn push_safe_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    temporary: &Option<(u16, String)>,
) -> Result<(), String> {
    match temporary {
        Some((slot, pushed)) => code.load(pushed, *slot),
        None => {
            expression(code, facades, operand)?;
        }
    }
    Ok(())
}

/// Whether a descriptor is a reference: a class or an array.
fn is_reference(descriptor: &str) -> bool {
    descriptor.starts_with('L') || descriptor.starts_with('[')
}

/// The element descriptor and the `newarray` type code of a primitive array's class (`kotlin/ByteArray`).
fn primitive_array_type(constructor: &FunctionSymbol<'_>) -> Option<(&'static str, i32)> {
    let Owner::Class(class) = &constructor.owner else {
        return None;
    };
    match class.internal_name().as_str() {
        "kotlin/ByteArray" => Some(("B", op::T_BYTE)),
        "kotlin/ShortArray" => Some(("S", op::T_SHORT)),
        "kotlin/IntArray" => Some(("I", op::T_INT)),
        "kotlin/LongArray" => Some(("J", op::T_LONG)),
        "kotlin/CharArray" => Some(("C", op::T_CHAR)),
        "kotlin/BooleanArray" => Some(("Z", op::T_BOOLEAN)),
        "kotlin/FloatArray" => Some(("F", op::T_FLOAT)),
        "kotlin/DoubleArray" => Some(("D", op::T_DOUBLE)),
        _ => None,
    }
}

/// Whether a constructor makes an array of a size and an `init` lambda: `Array(n) { }` or a primitive
/// array's `IntArray(n) { }`.
fn is_array_constructor(constructor: &FunctionSymbol<'_>) -> bool {
    let Owner::Class(class) = &constructor.owner else {
        return false;
    };
    class.internal_name() == "kotlin/Array" || primitive_array_type(constructor).is_some()
}

/// The `Array(n) { init }` and `IntArray(n) { init }` constructors, as kotlinc expands them: a counted loop
/// that stores the value of `init` at each index of a new array. A size that is a constant or a local is
/// read where it is needed; any other size is stored in a temporary first. The loop's index, the array and
/// the lambda's parameter (the index copied to a temporary) are temporaries of the expression. The value is
/// boxed for a reference element. Derived from kotlinc output (`Array(3) { it * 2 }` is `anewarray Integer`,
/// `iconst_3`, a `while` over `i < 3` with `i` copied to a temporary, and `Integer.valueOf` before `aastore`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/ArrayConstructorLowering.kt:ArrayConstructorTransformer.visitConstructorCall
fn array_constructor<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    args: &[Argument<'a>],
    ty: &Type,
    line: u32,
) -> Result<String, String> {
    let [Argument::Value(size), Argument::Value(Expr::Lambda(init))] = args else {
        return Err("an array constructor with a function value (row 15u1a)".to_owned());
    };
    let array = descriptor(ty)?;
    let element = array
        .strip_prefix('[')
        .ok_or_else(|| format!("an array constructor of {array} is not lowered yet (row 15u1b)"))?
        .to_owned();
    if element == "V" || has_type_parameter(ty) || init.parameters.len() != 1 {
        return Err(format!(
            "an array constructor of {array} is not lowered yet (row 15u1b)"
        ));
    }
    code.line(line);
    let scope = code.open_scope();
    // The index is `var index = 0`, the first temporary.
    code.push_int(0);
    let index = code.temporary("I");
    code.store("I", index);
    // The size: a constant is pushed where it is read, a parameter or local is read in place, and any
    // other size is computed once into a temporary.
    let size_slot = if constant_int_in(size, Some(facades)).is_some() {
        None
    } else if let Expr::GetLocal { id, .. } = size
        && *id != STACKED
        && code.slots.contains_key(id)
        && !code.shared_locals.contains(id)
        && !code.var_locals.contains(id)
    {
        None
    } else {
        if expression(code, facades, size)? != "I" {
            return Err("an array size that is not an Int is not lowered yet".to_owned());
        }
        let slot = code.temporary("I");
        code.store("I", slot);
        Some(slot)
    };
    let push_size = |code: &mut Code<'a>| match (size_slot, size) {
        (Some(slot), _) => code.load("I", slot),
        (None, Expr::GetLocal { id, .. }) => {
            let (slot, _) = code.slot_of(*id);
            code.load("I", slot);
        }
        (None, _) => code.push_int(constant_int_in(size, Some(facades)).unwrap_or(0)),
    };
    // The array is created with the size, and kept in a temporary.
    push_size(code);
    new_array(code, &element);
    let result = code.temporary(&array);
    code.store(&array, result);
    // `while (index < size) { val i = index; array[i] = init(i); index++ }`
    let head = code.here();
    let finish = code.new_label();
    code.load("I", index);
    // A bound of `0` is tested with `ifge`, as kotlinc tests `i < 0` (`Array(0) { }`).
    if constant_int_in(size, Some(facades)) == Some(0) {
        code.insn(Insn::Jump(op::IFGE, finish));
    } else {
        push_size(code);
        code.insn(Insn::Jump(op::IF_ICMPGE, finish));
    }
    let parameter = code.temporary("I");
    code.load("I", index);
    code.store("I", parameter);
    code.alias(init.parameters[0], parameter, "I");
    code.load(&array, result);
    code.load("I", parameter);
    let pushed = expression(code, facades, &init.body)?;
    if pushed == "V" {
        return Err(format!(
            "an array constructor of {array} whose init returns Unit is not lowered yet (row 15u1b)"
        ));
    }
    if is_reference(&element) {
        // A primitive value is boxed into the reference element (`Integer.valueOf`).
        if !is_reference(&pushed) {
            crate::lambda::box_value(code, &pushed);
        }
    } else if pushed != element {
        return Err(format!(
            "an array constructor of {array} whose init returns {pushed} is not lowered yet (row 15u1b)"
        ));
    }
    code.op(array_store_opcode(&element));
    code.insn(Insn::Iinc(i32::from(index), 1));
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.load(&array, result);
    code.close_scope(scope, finish);
    Ok(array)
}

/// Whether an array's element type is a type parameter (`Array<T>`), whose erasure is not the element
/// kotlinc creates.
fn has_type_parameter(ty: &Type) -> bool {
    matches!(ty, Type::Class { args, .. } if args.iter().any(|argument| matches!(argument, TypeArg::Type(_, Type::Param { .. }))))
}

/// Creates an array of `element` (a descriptor) with the size on the stack: `newarray` of a primitive,
/// `anewarray` of a class or an array descriptor.
fn new_array(code: &mut Code<'_>, element: &str) {
    let atype = match element {
        "Z" => op::T_BOOLEAN,
        "C" => op::T_CHAR,
        "F" => op::T_FLOAT,
        "D" => op::T_DOUBLE,
        "B" => op::T_BYTE,
        "S" => op::T_SHORT,
        "I" => op::T_INT,
        "J" => op::T_LONG,
        _ => {
            let class = element
                .strip_prefix('L')
                .and_then(|name| name.strip_suffix(';'))
                .unwrap_or(element)
                .to_owned();
            code.insn(Insn::Type(op::ANEWARRAY, class));
            return;
        }
    };
    code.insn(Insn::IntOp(op::NEWARRAY, atype));
}

/// `arrayOfNulls<T>(size)`: an array of `size` nulls of the element type of its result (`anewarray`, derived
/// from kotlinc output: `anewarray String` for `arrayOfNulls<String>(3)`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:arrayOfNulls
fn array_of_nulls<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    size: &Expr<'a>,
    ty: &Type,
) -> Result<String, String> {
    let array = descriptor(ty)?;
    let element = array
        .strip_prefix('[')
        .ok_or_else(|| format!("arrayOfNulls of {array} is not lowered yet (row 15u1b)"))?
        .to_owned();
    if has_type_parameter(ty) || element == "V" {
        return Err(format!(
            "arrayOfNulls of {array} is not lowered yet (row 15u1b)"
        ));
    }
    if expression(code, facades, size)? != "I" {
        return Err("an array size that is not an Int is not lowered yet".to_owned());
    }
    new_array(code, &element);
    Ok(array)
}

/// The store of an array element: `iastore` for `int`, `aastore` for a reference (derived from the element).
fn array_store_opcode(element: &str) -> i32 {
    match element {
        "Z" | "B" => op::BASTORE,
        "C" => op::CASTORE,
        "S" => op::SASTORE,
        "I" => op::IASTORE,
        "J" => op::LASTORE,
        "F" => op::FASTORE,
        "D" => op::DASTORE,
        _ => op::AASTORE,
    }
}

/// The type with its reified type parameters replaced by the types of the call that inlines them.
pub fn substitute_reified(ty: &Type, reified: &[(TypeParamId, Type)]) -> Type {
    let map: HashMap<TypeParamId, TypeArg> = reified
        .iter()
        .map(|(id, argument)| (*id, TypeArg::Type(Variance::Invariant, argument.clone())))
        .collect();
    kt_front::session::substitute(ty, &map)
}

/// The name kotlinc gives the class of a lambda, from the name of its method (`f$lambda$0` is `f$1`, and
/// a lambda in it is `f$1$1`): the lambdas of a function are numbered from 1 in the order they occur.
fn lambda_class_name(method: &str) -> String {
    let mut parts = method.split('$');
    let mut name = vec![parts.next().unwrap_or_default().to_owned()];
    for part in parts {
        match part.parse::<u32>() {
            Ok(number) => name.push((number + 1).to_string()),
            Err(_) if part == "lambda" => {}
            Err(_) => name.push(part.to_owned()),
        }
    }
    name.join("$")
}

/// Whether the expression is a call of an inline library function (expanded by `library::expand`).
/// The line of a field initializer, marked at the start of its field store; a mark of another line
/// at the same offset (a vararg's first element line) is written after it rather than replacing it.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
pub(crate) fn mark_field_line(code: &mut Code<'_>, initializer: &Expr<'_>) {
    let before = code.lines.len();
    code.line(initializer.line());
    code.pinned_line = (code.lines.len() > before).then(|| code.lines.len() - 1);
}

/// The line of a field initializer marked again at its `putfield`/`putstatic` when the value's code
/// ended on another line (a `byteArrayOf(` whose elements are on the lines after it). An inline
/// call's expansion keeps its own handling (`field_store_line`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
pub(crate) fn mark_field_store_line(code: &mut Code<'_>, initializer: &Expr<'_>) {
    code.pinned_line = None;
    let line = initializer.line();
    // After the expansion of a source inline function, kotlinc's last line is reset, so the store's
    // line is written again (`private val lens = Header.composite(get(), set())`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
    if line != 0
        && matches!(initializer, Expr::Call { function, .. }
            if function.flags.inline && function.flags.body_class.is_none())
    {
        code.line_mark(line);
    } else if line != 0
        && !matches!(initializer, Expr::Call { function, .. } if function.flags.inline)
        && code.lines.last().is_some_and(|&(_, last)| last != line)
    {
        code.line(line);
    }
}

pub(crate) fn is_inline_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, safe: false, .. }
        if function.flags.inline && function.flags.body_class.is_some())
}
