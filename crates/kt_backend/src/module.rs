//! What the back end of a module shares between its classes: the facade of each file, the bodies
//! of the functions declared `inline` (which a call expands), the methods of library inline
//! functions (read from their class files), and the virtual lines of the inlined code, which the
//! source map of a file records.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::rc::Rc;

use kt_front::Classpath;
use kt_front::check::{CheckedFunction, ModuleCheck};
use kt_front::fir::{Capture, Expr, Local, LocalId};
use kt_front::names::ClassId;
use kt_front::symbols::TypeParamData;
use kt_front::symbols::{ClassKind, FunctionSymbol, Modality};
use kt_front::types::{Type, TypeParamId, Variance};

use crate::library::{self, LibraryMethod};

/// The class-file flag of an interface.
const ACC_INTERFACE: i32 = 0x0200;

/// A function declared `inline`: its body, with the lines that its virtual lines map from.
/// A lowered local function: its owner, its method name, and the values it takes first.
pub type LocalFunction = (String, String, Vec<Capture>);

pub struct InlineBody<'a> {
    pub name: String,
    pub locals: Vec<Local>,
    pub parameters: Vec<LocalId>,
    pub body: Expr<'a>,
    pub return_type: Type,
    /// The closing line of the body (of an expression body, its line).
    pub end_line: u32,
    /// The key of the extension receiver of the function, which its body's `this` refers to.
    pub receiver_key: Option<u32>,
    /// The key of the function's return target, which a `return` of the body names.
    pub return_key: Option<u32>,
    /// The default value of each parameter that has one, which an expansion evaluates for a defaulted argument.
    pub defaults: Vec<Option<Expr<'a>>>,
}

/// One expansion of an inline function, for one line run of its code: the lines of the file
/// `file` (its source map id) that it covers, and the virtual lines they map to.
/// The provisional inlined lines of a lambda method: its file, name, descriptor and ranges.
type DeferredLines = (usize, String, String, Vec<InlineRange>);

/// The first provisional virtual line of a lambda method's inlined lines, and the span of each.
const PROVISIONAL_LINES: u32 = 1 << 30;
const PROVISIONAL_SPAN: u32 = 1 << 16;

#[derive(Clone, Copy)]
pub struct InlineRange {
    pub file: u32,
    pub first: u32,
    pub count: u32,
    pub virt: u32,
    pub call_line: u32,
    /// Recorded by a file facade's static copy of a `Delegates` property (`<clinit>`). The virtual lines
    /// stay numbered, but kotlinc's `SourceDebugExtension` leaves the copy's ranges out (probe `pe`).
    pub copy: bool,
}

/// A run of consecutive lines of a source file that an expansion maps to consecutive virtual lines.
#[derive(Clone, Copy)]
pub struct LineRun {
    pub source: u32,
    pub first: u32,
    pub count: u32,
    pub virt: u32,
}

/// The virtual lines of one file: its next free line, its expansions in order, and the other
/// source files its inlined code comes from, with their source map ids (from 2).
/// The inlined lines of a file that are set aside while a class body is lowered (`Module::begin_body`).
pub(crate) struct FileState {
    ranges: Vec<InlineRange>,
    next: Rc<Cell<u32>>,
    sources: Vec<(String, String)>,
    normal: Vec<usize>,
    scopes: Vec<LambdaScope>,
}

/// The class of a lambda of a public inline function, and whether the lambda is reified.
pub type InlineLambda = (String, bool);

/// A request of a synthetic member of a class: the class, the member, the first source line that
/// uses it, whether only static initializers use it, and whether only lambdas' methods use it.
type MemberRequest = (String, crate::access::Synthetic, u32, bool, bool);

/// The lambda and reference classes of the module's public inline functions, by owner, function and ordinal.
pub type InlineRecords = (
    HashMap<(String, String, u32), InlineLambda>,
    HashMap<(String, String, u32), String>,
);

struct FileLines {
    name: String,
    lines: u32,
    /// The first virtual line that is free: a user expansion takes its lines as its code is lowered.
    next: Rc<Cell<u32>>,
    ranges: Vec<InlineRange>,
    sources: Vec<(String, String)>,
    /// The sources in the order of their first use outside a lambda method's body; the sources that
    /// only lambda methods use come after them (`finalize_lambda_lines`), as kotlinc generates the
    /// lambda methods last.
    normal: Vec<usize>,
    /// The source mappers of the inline lambda bodies being lowered, innermost last
    /// (`begin_lambda_scope`).
    scopes: Vec<LambdaScope>,
    /// Whether the code being lowered is a file facade's static copy of a `Delegates` property, whose
    /// expansions are recorded with `InlineRange::copy` (`set_copying`).
    copying: bool,
}

/// The source mapper of an inline lambda's body: kotlinc generates the body with a source mapper of
/// its own, whose lines are copied into the enclosing body's mapper when the lambda is inlined. Its
/// virtual lines are numbered in a window of their own until then.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrSourceCompilerForInline.kt:generateLambdaBody
struct LambdaScope {
    ranges: Vec<InlineRange>,
    max_used: u32,
    base: u32,
}

/// What `Module::begin_lambda_lines` sets aside while a lambda method is lowered: the file's next
/// line, the method's provisional base, and the mappers of the inline lambda bodies around it.
pub(crate) struct LambdaLines {
    next: u32,
    base: u32,
    scopes: Vec<LambdaScope>,
}

/// The first virtual line of the window of an inline lambda body's mapper at depth 0, and the span of
/// each depth's window.
const SCOPE_LINES: u32 = 1 << 28;
const SCOPE_SPAN: u32 = 1 << 20;

/// Maps line `input` of `source`, inlined at `call_line`, in a source mapper whose ranges are
/// `ranges[start..]` and whose highest virtual line so far is `max_used`: the last or else the first
/// range of that source is reused when it has the same call site and the line falls in it (or up to
/// 10 lines after it, when the highest virtual line so far is in it), and grows to cover the line;
/// otherwise a new range starts after the highest virtual line. Returns the virtual line.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAP.kt:mapNewLineNumber
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAPBuilder.kt:SourceMapper.mapLineNumber
fn map_new_line(
    ranges: &mut Vec<InlineRange>,
    start: usize,
    max_used: u32,
    source: u32,
    input: u32,
    call_line: u32,
    copy: bool,
) -> u32 {
    let of_source: Vec<usize> = ranges
        .iter()
        .enumerate()
        .filter(|(index, range)| *index >= start && range.file == source)
        .map(|(index, _)| index)
        .collect();
    let reusable = |range: &InlineRange| {
        let slack = if max_used >= range.virt && max_used < range.virt + range.count {
            10
        } else {
            0
        };
        range.call_line == call_line
            && range.copy == copy
            && input >= range.first
            && input - range.first < range.count + slack
    };
    let picked = of_source
        .last()
        .copied()
        .filter(|&index| reusable(&ranges[index]))
        .or_else(|| {
            of_source
                .first()
                .copied()
                .filter(|&index| reusable(&ranges[index]))
        });
    let index = match picked {
        Some(index) => index,
        None => {
            ranges.push(InlineRange {
                file: source,
                first: input,
                count: 1,
                virt: max_used + 1,
                call_line,
                copy,
            });
            ranges.len() - 1
        }
    };
    let range = &mut ranges[index];
    range.count = range.count.max(input - range.first + 1);
    range.virt + (input - range.first)
}

/// A default method of an interface: its name, its descriptor, its parameters with their
/// descriptors and whether each is checked for `null` on entry, and its symbol (for nullability,
/// generic signatures and `@Throws` in `$DefaultImpls`).
pub type DefaultMethod<'a> = (
    String,
    String,
    Vec<(String, String, bool)>,
    Rc<FunctionSymbol<'a>>,
);

pub struct Module<'a> {
    facades: Vec<String>,
    inline: HashMap<usize, InlineBody<'a>>,
    files: RefCell<Vec<FileLines>>,
    classpath: &'a Classpath,
    libraries: RefCell<HashMap<(String, String, String), Rc<LibraryMethod>>>,
    /// The anonymous classes of library inline bodies that the module copies (`$inlined$`), in order.
    inlined: RefCell<Vec<crate::library::InlinedClass<'a>>>,
    /// The copies of anonymous library objects that a reified inline body reads as `INSTANCE`, built
    /// when the body is expanded, in order (`copy_singleton_objects`).
    inlined_objects: RefCell<Vec<kt_asm::tree::ClassNode>>,
    /// How many copies each name of an inline function has been given, by the name without its number.
    inlined_names: RefCell<HashMap<String, u32>>,
    /// The internal names of the interfaces declared in the module.
    interfaces: std::collections::HashSet<String>,
    /// The inner classes of the module, each with its outer class (JVM internal names).
    inner_classes: std::collections::HashMap<String, String>,
    /// The inner classes of a generic class that a signature of the module names (a parameter, a result, a
    /// property or a supertype `Outer<U>.In`): kotlinc writes the outer type's arguments there (row 15u38u3).
    generic_inner_signatures: HashSet<String>,
    /// Whether each library class named as a supertype is an interface, from its class file.
    library_interfaces: RefCell<HashMap<String, bool>>,
    /// The default methods (with a body) of each interface of the module: name and descriptor.
    interface_defaults: HashMap<String, Vec<DefaultMethod<'a>>>,
    /// The methods (name and descriptor) each source class declares or inherits from interface defaults.
    class_members: HashMap<String, std::collections::HashSet<(String, String)>>,
    /// The functions with no parameters that each source class declares itself (name), not inherited.
    own_nullary: std::collections::HashSet<(String, String)>,
    /// The source members that override a generic member and return a primitive: their JVM result is the wrapper
    /// (class, name, parameter descriptors). A call through the class names that descriptor.
    boxed_members: std::collections::HashSet<(String, String, String)>,
    /// The source properties that override a generic member with a primitive type: their getter returns the wrapper
    /// (class, property name). A read through the class calls the getter with the wrapper and unboxes it.
    boxed_getters: std::collections::HashSet<(String, String)>,
    /// The internal names of the anonymous objects of the module.
    anonymous: std::collections::HashSet<String>,
    /// The internal names of the local classes declared in function bodies.
    declared_local: std::collections::HashSet<String>,
    /// The local class of a function that an anonymous object or a local class of the module extends
    /// (`MainKt$main$x$1` -> `MainKt$main$O`): the facade lists it in its `InnerClasses` (probe `openobj`).
    local_superclasses: HashMap<String, String>,
    /// The local classes declared in a lambda body, with the class and function that enclose their lambda
    /// (row 15u37d4e1).
    lambda_local_outers: std::collections::HashMap<String, (String, String)>,
    /// The subclasses of enum entries with a body. They are local classes, and kotlinc annotates their members
    /// (`E$A.toString` has `@NotNull`), unlike an anonymous object's.
    enum_entry_bodies: HashSet<String>,
    /// The synthetic classes of the callable references lowered so far, written with their file.
    synthetic: RefCell<Vec<kt_asm::tree::ClassNode>>,
    /// The order in which the synthetic classes were added, by name.
    creations: RefCell<HashMap<String, usize>>,
    /// How many inline lambda bodies are being expanded (`library::inline_lambda`); a class added
    /// meanwhile is `inlined_created`.
    inline_expansions: Cell<u32>,
    /// The synthetic classes added while an inline lambda body was expanded by a call.
    inlined_created: RefCell<HashSet<String>>,
    /// The enclosing `(owner, method)` of each anonymous or synthetic class, for `InnerClasses`
    /// sorting (`ClassCodegen.kt:generateInnerAndOuterClasses`).
    outers: RefCell<HashMap<String, (String, Option<String>)>>,
    /// The lambda method (`f$lambda$1`) an anonymous class is created in, by class name.
    lambda_outers: RefCell<HashMap<String, String>>,
    /// The functions in the order kotlinc first generates their method nodes: a function is
    /// generated when its own turn comes, or earlier when an inline call expands it first.
    generated: RefCell<Vec<usize>>,
    /// The enclosing function declaration of each anonymous class, by its internal name.
    enclosing_functions: RefCell<HashMap<String, usize>>,
    /// The function whose method is being lowered, which encloses the synthetic classes made now.
    current_function: Cell<Option<usize>>,
    /// The `when` mappings of each owner class, which become its `$WhenMappings` class.
    enum_mappings: RefCell<Vec<crate::enum_when::OwnerMappings>>,
    /// How many references each enclosing method has, by its class and name.
    references: RefCell<HashMap<String, u32>>,
    /// The reference classes of the public inline functions of the module, by their owner, function and
    /// ordinal in the body: a call site of the function uses the owner's class (`SB$en$2`).
    inline_references: RefCell<HashMap<(String, String, u32), String>>,
    /// The lambda classes of the public inline functions of the module, by owner, function and ordinal: the
    /// class, and whether the lambda is reified (its copies are made in the calls).
    inline_lambdas: RefCell<HashMap<(String, String, u32), InlineLambda>>,
    /// The lambdas of public inline functions that a call site asked for before their owner was compiled.
    inline_misses: RefCell<Vec<(String, String, u32)>>,
    /// The type parameters of the module, by id, with their final bounds.
    type_params: Vec<TypeParamData>,
    /// The declared variance of the type parameters of each class of the module.
    source_variance: HashMap<String, ClassVariance>,
    /// The arity of the function type that each class of the module implements (its supertypes),
    /// by internal name.
    function_arities: HashMap<String, usize>,
    /// The classes of the module that declare an `invoke` of their own, or delegate a function type
    /// (`(Request) -> R by handler`).
    invoke_declarers: HashSet<String>,
    /// The declared variance of each library class that is named, read once.
    library_variance: RefCell<HashMap<String, ClassVariance>>,
    /// The members that other classes use of each owner's private members, in the order requested.
    /// Each with the smallest source line it was requested at, and whether only a static initializer
    /// requested it.
    members: RefCell<Vec<MemberRequest>>,
    /// Whether the code being lowered is the body of a lambda's method (`invokedynamic`).
    in_lambda_method: Cell<bool>,
    /// The line where the declaration of each class of the module starts, by internal name.
    class_lines: HashMap<String, u32>,
    /// The facade and the method name of each local function that is lowered, by the checker's key.
    local_functions: RefCell<HashMap<u32, LocalFunction>>,
    /// The parameter names of the captured values of each local function, by the checker's key (the names its
    /// accessor takes when a class other than the owner calls it).
    local_capture_names: RefCell<HashMap<u32, Vec<String>>>,
    /// The lambdas of a function's local functions, which kotlinc writes after the lambdas of the
    /// function's default values: held until the `$default` method is lowered.
    trailing_lambdas: RefCell<HashMap<usize, Vec<kt_asm::tree::MethodNode>>>,
    /// The getters of local delegated properties of member functions, by `(class, method name)`: kotlinc writes
    /// them before every lambda of the class (row 15u35a2).
    delegate_getters: RefCell<HashSet<(String, String)>>,
    /// The names of the getters of local delegated properties in inline lambdas, by the checker's placeholder name
    /// (row 15u35a2c): a call of the getter is lowered before or after its name is known.
    delegate_names: RefCell<HashMap<String, String>>,
    /// The outer class and the field that holds the instance, of each companion object of the module.
    companions: HashMap<String, (String, String)>,
    /// Compile-time constant values of `const val` properties in the module, keyed by `(owner, name)`.
    const_values: HashMap<(String, String), kt_asm::symbols::Constant>,
    /// Top-level properties of the module delegated to a `ReadWriteProperty` (`Delegates.observable`), keyed by
    /// `(facade, name)`: a private one is read through its getter, not its `Lazy` field (probe `rf`).
    interface_delegates: HashSet<(String, String)>,
    /// Cached Java `static final` `ConstantValue` fields from classpath/JDK classes.
    java_const_values: RefCell<HashMap<(String, String), Option<kt_asm::symbols::Constant>>>,
    /// The first classpath class file that cannot be read (row 15r44c7d). A lookup that meets it
    /// answers as if the class were not there; `compile_pass` returns this error instead of output.
    classpath_error: RefCell<Option<String>>,
    /// Per-`(owner, method_name)` lambda ordinal counter so overloaded methods share numbering.
    lambda_counts: RefCell<HashMap<(String, String), u32>>,
    /// The class names that the instructions copied from library inline bodies refer to, with
    /// their counts, by the class they are copied into.
    inlined_references: RefCell<HashMap<String, HashMap<String, usize>>>,
    /// The nested classes that a class's own code names without an instruction of its own (the
    /// type of a destructured lambda parameter), by class.
    source_references: RefCell<HashMap<String, std::collections::HashSet<String>>>,
    /// The inlined lines of lambda methods, numbered provisionally while the lambda is lowered and
    /// given their virtual lines when the class's methods are in order (`finalize_lambda_lines`):
    /// the file, the method's name and descriptor, and its provisional ranges.
    deferred_lines: RefCell<Vec<DeferredLines>>,
    /// The next provisional base of a lambda's inlined lines.
    provisional: Cell<u32>,
    /// How many lambda method bodies are being lowered (`begin_lambda_lines`).
    lambda_depth: Cell<u32>,
    /// Internal names of `sealed class` declarations in the module (subclasses pass a
    /// `DefaultConstructorMarker` to the sealed superclass's synthetic constructor).
    sealed_classes: std::collections::HashSet<String>,
    /// Internal names of `enum class` declarations in the module (`data class` `equals` compares
    /// enum fields with `if_acmpeq` instead of `Intrinsics.areEqual`).
    enum_classes: std::collections::HashSet<String>,
    /// The JVM descriptor of the primary constructor of each class of the module.
    primary_constructors: HashMap<String, String>,
    /// Mangled module name suffix for `internal` members (`http4k_core`, or `main` by default).
    module_suffix: String,
    /// Each source class's `(type_params, supertypes)`, for substituting inherited `$DefaultImpls`
    /// generic signatures across superinterfaces.
    class_hierarchy: HashMap<String, (Vec<TypeParamId>, Vec<Type>)>,
    /// Each source class's `(TypeParamId, name)` scope, for anonymous objects nested inside it.
    class_scopes: HashMap<String, Vec<(TypeParamId, String)>>,
}

/// The declared variance of a class's type parameters (`in`, `out` or invariant), and whether the
/// class is final, which decides whether a type argument needs a wildcard.
#[derive(Clone, Debug, Default)]
pub struct ClassVariance {
    pub parameters: Vec<Variance>,
    pub final_class: bool,
}

/// The `Variance` of a type parameter as the Kotlin metadata declares it.
fn metadata_variance(variance: kt_metadata::model::MVariance) -> Variance {
    match variance {
        kt_metadata::model::MVariance::In => Variance::In,
        kt_metadata::model::MVariance::Out => Variance::Out,
        kt_metadata::model::MVariance::Invariant => Variance::Invariant,
    }
}

/// The class-file flag of a final class.
const ACC_FINAL: i32 = 0x0010;
const ACC_ENUM: i32 = 0x4000;

/// The primitive classes of the standard library, which are final.
const PRIMITIVES: [&str; 9] = [
    "Int", "Long", "Short", "Byte", "Char", "Boolean", "Float", "Double", "Unit",
];

impl<'a> Module<'a> {
    /// The facades of the files, the inline functions of the checked module, and the line count of
    /// each file, from which the virtual lines of its inlined code start.
    pub fn new(
        facades: Vec<String>,
        names: &[String],
        lines: &[u32],
        check: &ModuleCheck<'a>,
        classpath: &'a Classpath,
        module: Option<&str>,
    ) -> Self {
        // A class bound is a bound that is neither an interface nor a type parameter: the module's interfaces,
        // and a classpath class whose access flags say so (read here, as `Module::is_interface` will).
        let source_interfaces: HashSet<String> = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind == ClassKind::Interface)
            .map(|class| class.symbol.id.internal_name())
            .collect();
        // Only the access flags are read, once per class: a full parse of each bound's class file
        // (methods and code) took 70% of a small compile.
        let library_interfaces: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
        crate::code::set_type_param_bounds(&check.type_params, |bound| match bound {
            Type::Class { id, .. } => {
                let internal = id.internal_name();
                if source_interfaces.contains(&internal) {
                    return false;
                }
                if let Some(interface) = library_interfaces.borrow().get(&internal) {
                    return !*interface;
                }
                let interface = classpath
                    .class_file(&crate::code::jvm_name(&internal))
                    .ok()
                    .flatten()
                    .and_then(|bytes| kt_classfile::read_access_flags(&bytes).ok())
                    .is_some_and(|access| i32::from(access) & ACC_INTERFACE != 0);
                library_interfaces.borrow_mut().insert(internal, interface);
                !interface
            }
            _ => false,
        });
        let value_classes = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.is_value)
            .filter_map(|class| {
                let property = class.symbol.properties.first()?;
                let underlying = crate::code::descriptor(&property.ty).ok()?;
                Some((class.symbol.id.internal_name(), underlying))
            })
            .collect();
        crate::code::set_value_classes(value_classes);
        crate::code::set_non_null_underlying_classes(
            check
                .classes
                .iter()
                .flatten()
                .filter(|class| class.symbol.is_value)
                .filter_map(|class| {
                    let property = class.symbol.properties.first()?;
                    matches!(
                        property.ty,
                        Type::Class {
                            nullable: false,
                            ..
                        }
                    )
                    .then(|| class.symbol.id.internal_name())
                })
                .collect(),
        );
        crate::code::set_class_type_param_ids(check.class_type_params.clone());
        crate::code::set_class_type_params(
            check
                .classes
                .iter()
                .flatten()
                .map(|class| {
                    (
                        class.symbol.id.internal_name(),
                        class.symbol.type_params.len() as u32,
                    )
                })
                .collect(),
        );
        let singletons = check
            .classes
            .iter()
            .flatten()
            .filter_map(|class| match class.symbol.kind {
                ClassKind::Object => Some((
                    class.symbol.id.internal_name(),
                    (class.symbol.id.internal_name(), "INSTANCE".to_owned()),
                )),
                ClassKind::Companion => {
                    let (outer, simple) = class.symbol.id.relative.rsplit_once('.')?;
                    let outer =
                        kt_front::names::ClassId::new(class.symbol.id.package.clone(), outer);
                    Some((
                        class.symbol.id.internal_name(),
                        (outer.internal_name(), simple.to_owned()),
                    ))
                }
                _ => None,
            })
            .collect();
        crate::code::set_object_classes(singletons);
        let interfaces: std::collections::HashSet<String> = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind == ClassKind::Interface)
            .map(|class| class.symbol.id.internal_name())
            .collect();
        let inner_classes = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.is_inner)
            .map(|class| {
                // An inner class is nested in a class, so its outer class has a name.
                let outer = crate::code::outer_class_name(&class.symbol.id)
                    .expect("an inner class is nested in a class");
                (class.symbol.id.internal_name(), outer)
            })
            .collect();
        let generic_inner_signatures = generic_inner_signature_classes(check, &inner_classes);
        // A local class of a function is local too, but is not an anonymous object.
        let anonymous = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.visibility == kt_front::symbols::Visibility::Local)
            .map(|class| class.symbol.id.internal_name())
            .filter(|name| !check.local_classes.contains(name))
            .collect();
        let enum_entry_bodies = check
            .classes
            .iter()
            .flatten()
            .filter(|class| crate::class::enum_entry_of_symbol(&class.symbol).is_some())
            .map(|class| class.symbol.id.internal_name())
            .collect();
        let interface_defaults = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind == ClassKind::Interface)
            .map(|class| {
                let getters = crate::class::interface_getters(class);
                let mut entries: Vec<((u32, u32), DefaultMethod<'a>)> = getters
                    .iter()
                    .chain(&class.functions)
                    .filter(|function| function.symbol.modality != Modality::Abstract)
                    .filter_map(|function| {
                        let descriptor = crate::code::function_descriptor(&function.symbol).ok()?;
                        let parameters = crate::code::parameter_list(&function.symbol).ok()?;
                        // The line, then the member's index on it (`crate::class::member_key`), so the
                        // members of one line keep their declaration order.
                        let property = class
                            .symbol
                            .properties
                            .iter()
                            .find(|p| {
                                crate::mangle::getter_name(&p.name, &p.ty) == function.symbol.name
                            })
                            .filter(|_| function.symbol.declaration.is_none());
                        let line = function
                            .symbol
                            .declaration
                            .map(|declaration| declaration.line)
                            .or_else(|| property.map(|p| p.declaration.map_or(0, |d| d.line)))
                            .unwrap_or(0);
                        let order = match property {
                            Some(p) => crate::class::property_order(class, &p.name),
                            None => Some(function.order),
                        };
                        Some((
                            crate::class::member_key(line, order),
                            (
                                crate::code::method_name(&function.symbol),
                                descriptor,
                                parameters,
                                Rc::clone(&function.symbol),
                            ),
                        ))
                    })
                    .collect();
                entries.sort_by_key(|(key, _)| *key);
                let defaults = entries.into_iter().map(|(_, entry)| entry).collect();
                (class.symbol.id.internal_name(), defaults)
            })
            .collect();
        let interface_defaults = close_interface_defaults(check, interface_defaults);
        // The methods each source class declares, or inherits from the defaults of its interfaces: a
        // class whose superclass has one does not bridge it again (derived from kotlinc output:
        // `BiDiLens` inherits `extract` and `get` from `Lens`, which bridges them from its interface).
        // The members that override a generic member with a primitive result, which the class writes boxed
        // (`overrides_generic_primitive`); a call through the class must name the boxed descriptor too.
        let boxed_members: std::collections::HashSet<(String, String, String)> = check
            .classes
            .iter()
            .flatten()
            .flat_map(|class| {
                let id = class.symbol.id.internal_name();
                class
                    .functions
                    .iter()
                    .filter(|function| crate::class::overrides_generic_primitive(class, function))
                    .filter_map(move |function| {
                        let descriptor = crate::code::function_descriptor(&function.symbol).ok()?;
                        let close = descriptor.rfind(')')?;
                        Some((
                            id.clone(),
                            function.symbol.name.clone(),
                            descriptor[..=close].to_owned(),
                        ))
                    })
            })
            .collect();
        // The properties that override a generic member with a primitive type: their getter returns the wrapper
        // (`generic_getter_descriptor`).
        let boxed_getters: std::collections::HashSet<(String, String)> = check
            .classes
            .iter()
            .flatten()
            .flat_map(|class| {
                let id = class.symbol.id.internal_name();
                class
                    .property_overrides
                    .iter()
                    .filter(|(own, overridden)| {
                        matches!(overridden.ty, Type::Param { .. })
                            && crate::code::descriptor(&own.ty).is_ok_and(|d| d.len() == 1)
                    })
                    .map(move |(own, _)| (id.clone(), own.name.clone()))
            })
            .collect();
        // The no-parameter functions each class declares itself (`Countdown.next`), for a `for` over an `Iterator`.
        let own_nullary: std::collections::HashSet<(String, String)> = check
            .classes
            .iter()
            .flatten()
            .flat_map(|class| {
                let id = class.symbol.id.internal_name();
                class
                    .functions
                    .iter()
                    .filter(|function| {
                        function.symbol.params.is_empty() && function.symbol.receiver.is_none()
                    })
                    .map(move |function| (id.clone(), function.symbol.name.clone()))
            })
            .collect();
        let class_members: HashMap<String, std::collections::HashSet<(String, String)>> = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind != ClassKind::Interface)
            .map(|class| {
                let own = class
                    .functions
                    .iter()
                    .filter(|function| function.symbol.modality != Modality::Abstract)
                    .filter_map(|function| {
                        Some((
                            function.symbol.name.clone(),
                            crate::code::function_descriptor(&function.symbol).ok()?,
                        ))
                    });
                let inherited = class
                    .symbol
                    .supertypes
                    .iter()
                    .filter_map(|supertype| match supertype {
                        Type::Class { id, .. } => Some(id.internal_name()),
                        _ => None,
                    })
                    .flat_map(|name| interface_defaults.get(&name).cloned().unwrap_or_default())
                    .map(|(method, descriptor, _, _)| (method, descriptor));
                (
                    class.symbol.id.internal_name(),
                    own.chain(inherited).collect(),
                )
            })
            .collect();
        // A class also has what its source superclass has, through any chain of them (`BiDiPathLens` :
        // `PathLens` : `Lens`, which bridges `extract` and `get` from its interface).
        let superclasses: HashMap<String, String> = check
            .classes
            .iter()
            .flatten()
            .filter(|class| class.symbol.kind != ClassKind::Interface)
            .filter_map(|class| {
                class
                    .symbol
                    .supertypes
                    .iter()
                    .find_map(|supertype| match supertype {
                        Type::Class { id, .. }
                            if id.internal_name() != "kotlin/Any"
                                && !interfaces.contains(&id.internal_name()) =>
                        {
                            Some((class.symbol.id.internal_name(), id.internal_name()))
                        }
                        _ => None,
                    })
            })
            .collect();
        let mut class_members = class_members;
        loop {
            let mut changed = false;
            for (class, superclass) in &superclasses {
                let inherited: Vec<(String, String)> = class_members
                    .get(superclass)
                    .map(|members| members.iter().cloned().collect())
                    .unwrap_or_default();
                let members = class_members.entry(class.clone()).or_default();
                for member in inherited {
                    changed |= members.insert(member);
                }
            }
            if !changed {
                break;
            }
        }
        let mut inline = HashMap::new();
        let members = check
            .classes
            .iter()
            .flatten()
            .flat_map(|class| class.functions.iter());
        for function in check.functions.iter().flatten().chain(members) {
            if let Some(body) = inline_body(function)
                && let Some(key) = key(&function.symbol)
            {
                inline.insert(key, body);
            }
        }
        let mut function_arities: HashMap<String, usize> = check
            .classes
            .iter()
            .flatten()
            .filter_map(|class| {
                class
                    .symbol
                    .supertypes
                    .iter()
                    .find_map(|ty| match ty {
                        Type::Class { args, .. } if crate::lambda::is_function_type(ty) => {
                            Some(args.len() - 1)
                        }
                        _ => None,
                    })
                    .map(|arity| (class.symbol.id.internal_name(), arity))
            })
            .collect();
        // Propagate function-type arities transitively through supertypes (e.g. `C : I : Function1`).
        loop {
            let mut changed = false;
            for class in check.classes.iter().flatten() {
                let name = class.symbol.id.internal_name();
                if function_arities.contains_key(&name) {
                    continue;
                }
                if let Some(arity) = class.symbol.supertypes.iter().find_map(|ty| match ty {
                    Type::Class { id, .. } => function_arities.get(&id.internal_name()).copied(),
                    _ => None,
                }) {
                    function_arities.insert(name, arity);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let invoke_declarers: HashSet<String> = check
            .classes
            .iter()
            .flatten()
            .filter(|class| {
                class.functions.iter().any(|f| f.symbol.name == "invoke")
                    || class
                        .delegates
                        .iter()
                        .any(|delegate| crate::lambda::is_function_type(&delegate.interface))
            })
            .map(|class| class.symbol.id.internal_name())
            .collect();
        let source_variance = check
            .classes
            .iter()
            .flatten()
            .map(|class| {
                let parameters = class
                    .symbol
                    .type_param_names
                    .iter()
                    .map(|(_, variance)| *variance)
                    .collect();
                // Kotlin: compiler/ir/ir.tree/src/org/jetbrains/kotlin/ir/types/IrTypeSystemContext.kt:isFinalClassOrEnumEntryOrAnnotationClassConstructor
                let final_class =
                    !matches!(class.symbol.kind, ClassKind::Interface | ClassKind::Enum)
                        && class.symbol.modality == Modality::Final;
                (
                    class.symbol.id.internal_name(),
                    ClassVariance {
                        parameters,
                        final_class,
                    },
                )
            })
            .collect();
        // The `const val`s of the module, each read by the next: `const val B = A + 1` needs `A`, so
        // the values are found in rounds until none is new.
        let mut const_values: HashMap<(String, String), kt_asm::symbols::Constant> = HashMap::new();
        loop {
            let mut found = Vec::new();
            {
                let lookup = |symbol: &kt_front::symbols::PropertySymbol<'_>| {
                    crate::code::const_key(symbol, &|file| facades[file].clone())
                        .and_then(|key| const_values.get(&key).cloned())
                };
                for (file_index, properties) in check.properties.iter().enumerate() {
                    let owner = facades[file_index].clone();
                    for property in properties {
                        if crate::code::is_const_property(&property.symbol)
                            && let Some(initializer) = &property.initializer
                            && let Some(value) =
                                crate::code::const_property_value_in(initializer, &lookup)
                        {
                            found.push(((owner.clone(), property.symbol.name.clone()), value));
                        }
                    }
                }
                for class in check.classes.iter().flatten() {
                    let owner = class.symbol.id.internal_name();
                    for property in &class.property_initializers {
                        if crate::code::is_const_property(&property.symbol)
                            && let Some(initializer) = &property.initializer
                            && let Some(value) =
                                crate::code::const_property_value_in(initializer, &lookup)
                        {
                            found.push(((owner.clone(), property.symbol.name.clone()), value));
                        }
                    }
                }
            }
            found.retain(|(key, _)| !const_values.contains_key(key));
            if found.is_empty() {
                break;
            }
            const_values.extend(found);
        }
        let interface_delegates: HashSet<(String, String)> = check
            .properties
            .iter()
            .enumerate()
            .flat_map(|(file_index, properties)| {
                properties
                    .iter()
                    .filter(|property| crate::facade::interface_delegate(property))
                    .map(|property| (facades[file_index].clone(), property.symbol.name.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        let class_hierarchy: HashMap<String, (Vec<TypeParamId>, Vec<Type>)> = check
            .classes
            .iter()
            .flatten()
            .map(|class| {
                (
                    class.symbol.id.internal_name(),
                    (
                        class.symbol.type_params.clone(),
                        class.symbol.supertypes.clone(),
                    ),
                )
            })
            .collect();
        Module {
            facades,
            inline,
            files: RefCell::new(
                lines
                    .iter()
                    .zip(names)
                    .map(|(count, name)| FileLines {
                        name: name.clone(),
                        lines: *count,
                        next: Rc::new(Cell::new(count + 1)),
                        ranges: Vec::new(),
                        sources: Vec::new(),
                        normal: Vec::new(),
                        scopes: Vec::new(),
                        copying: false,
                    })
                    .collect(),
            ),
            classpath,
            libraries: RefCell::new(HashMap::new()),
            inlined: RefCell::new(Vec::new()),
            inlined_objects: RefCell::new(Vec::new()),
            inlined_names: RefCell::new(HashMap::new()),
            interfaces,
            inner_classes,
            generic_inner_signatures,
            library_interfaces: RefCell::new(HashMap::new()),
            interface_defaults,
            class_members,
            own_nullary,
            boxed_members,
            boxed_getters,
            anonymous,
            declared_local: check.local_classes.clone(),
            local_superclasses: check
                .classes
                .iter()
                .flatten()
                .filter(|class| class.symbol.visibility == kt_front::symbols::Visibility::Local)
                .filter_map(|class| {
                    let superclass = class.symbol.supertypes.iter().find_map(|ty| match ty {
                        Type::Class { id, .. }
                            if check.local_classes.contains(&id.internal_name()) =>
                        {
                            Some(id.internal_name())
                        }
                        _ => None,
                    })?;
                    Some((class.symbol.id.internal_name(), superclass))
                })
                .collect(),
            lambda_local_outers: check.lambda_local_outers.clone(),
            enum_entry_bodies,
            synthetic: RefCell::new(Vec::new()),
            creations: RefCell::new(HashMap::new()),
            inline_expansions: Cell::new(0),
            inlined_created: RefCell::new(HashSet::new()),
            outers: RefCell::new(HashMap::new()),
            lambda_outers: RefCell::new(HashMap::new()),
            generated: RefCell::new(Vec::new()),
            enclosing_functions: RefCell::new(HashMap::new()),
            current_function: Cell::new(None),
            enum_mappings: RefCell::new(Vec::new()),
            references: RefCell::new(HashMap::new()),
            inline_references: RefCell::new(HashMap::new()),
            inline_lambdas: RefCell::new(HashMap::new()),
            inline_misses: RefCell::new(Vec::new()),
            source_variance,
            function_arities,
            invoke_declarers,
            library_variance: RefCell::new(HashMap::new()),
            members: RefCell::new(Vec::new()),
            in_lambda_method: Cell::new(false),
            local_functions: RefCell::new(HashMap::new()),
            local_capture_names: RefCell::new(HashMap::new()),
            trailing_lambdas: RefCell::new(HashMap::new()),
            delegate_getters: RefCell::new(HashSet::new()),
            delegate_names: RefCell::new(HashMap::new()),
            companions: check
                .classes
                .iter()
                .flatten()
                .filter_map(|class| {
                    let companion = class.symbol.companion.as_ref()?;
                    let field = crate::class::companion_simple_name(&class.symbol)?;
                    Some((
                        companion.internal_name(),
                        (class.symbol.id.internal_name(), field),
                    ))
                })
                .collect(),
            class_lines: check
                .classes
                .iter()
                .flatten()
                .map(|class| (class.symbol.id.internal_name(), class.start_line))
                .collect(),
            type_params: check.type_params.clone(),
            const_values,
            interface_delegates,
            java_const_values: RefCell::new(HashMap::new()),
            classpath_error: RefCell::new(None),
            lambda_counts: RefCell::new(HashMap::new()),
            inlined_references: RefCell::new(HashMap::new()),
            source_references: RefCell::new(HashMap::new()),
            deferred_lines: RefCell::new(Vec::new()),
            provisional: Cell::new(0),
            lambda_depth: Cell::new(0),
            sealed_classes: check
                .classes
                .iter()
                .flatten()
                .filter(|class| {
                    class.symbol.kind == kt_front::symbols::ClassKind::Class
                        && class.symbol.modality == kt_front::symbols::Modality::Sealed
                })
                .map(|class| class.symbol.id.internal_name())
                .collect(),
            enum_classes: check
                .classes
                .iter()
                .flatten()
                .filter(|class| class.symbol.kind == kt_front::symbols::ClassKind::Enum)
                .map(|class| class.symbol.id.internal_name())
                .collect(),
            primary_constructors: check
                .classes
                .iter()
                .flatten()
                .filter_map(|class| {
                    let constructor = class.symbol.constructors.first()?;
                    let descriptor = crate::code::function_descriptor(constructor).ok()?;
                    let parameters = &descriptor[..descriptor.rfind(')')? + 1];
                    Some((class.symbol.id.internal_name(), format!("{parameters}V")))
                })
                .collect(),
            module_suffix: module.unwrap_or("main").replace('-', "_"),
            class_hierarchy,
            class_scopes: check
                .classes
                .iter()
                .flatten()
                .filter(|class| !class.symbol.type_params.is_empty())
                .map(|class| {
                    let scope = class
                        .symbol
                        .type_params
                        .iter()
                        .copied()
                        .zip(
                            class
                                .symbol
                                .type_param_names
                                .iter()
                                .map(|(name, _)| name.clone()),
                        )
                        .collect();
                    (class.symbol.id.internal_name(), scope)
                })
                .collect(),
        }
    }

    /// The JVM descriptor of a module class's primary constructor.
    pub fn primary_constructor(&self, internal: &str) -> Option<&str> {
        self.primary_constructors.get(internal).map(String::as_str)
    }

    /// The tree of a classpath class file, by its JVM name. A file that cannot be read is recorded
    /// as the module's classpath error (row 15r44c7d) and answers `None`.
    fn classpath_class(&self, jvm: &str) -> Option<kt_asm::tree::ClassNode> {
        let Ok(Some(bytes)) = self.classpath.class_file(jvm) else {
            return None;
        };
        match kt_asm::reader::read_class(&bytes) {
            Ok(node) => Some(node),
            Err(reason) => {
                self.record_classpath_error(jvm, &reason);
                None
            }
        }
    }

    fn record_classpath_error(&self, jvm: &str, reason: &str) {
        self.classpath_error
            .borrow_mut()
            .get_or_insert_with(|| format!("cannot read class {jvm} on the classpath: {reason}"));
    }

    /// The classpath error of the module, if a class file could not be read.
    pub fn take_classpath_error(&self) -> Option<String> {
        self.classpath_error.borrow_mut().take()
    }

    /// Whether a class (in this module or on the classpath) is an `enum class`.
    pub fn is_enum(&self, internal: &str) -> bool {
        if self.enum_classes.contains(internal) {
            return true;
        }
        let Some(node) = self.classpath_class(&crate::code::jvm_name(internal)) else {
            return false;
        };
        node.access & kt_asm::opcodes::ACC_ENUM != 0
    }

    /// The declared `(TypeParamId, name)` scope of a source class, if any.
    pub fn class_type_scope(&self, internal: &str) -> Vec<(TypeParamId, String)> {
        self.class_scopes.get(internal).cloned().unwrap_or_default()
    }

    /// The declared type parameter names of a classpath (Java) class, from its class `Signature` (`Comparator` is `T`).
    pub fn classpath_type_param_names(&self, internal: &str) -> Vec<String> {
        self.classpath_class(&crate::code::jvm_name(internal))
            .and_then(|node| node.signature)
            .and_then(|signature| kt_front::java::parse_class_signature(&signature).ok())
            .map(|signature| {
                signature
                    .type_params
                    .into_iter()
                    .map(|param| param.name)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The source name of a type parameter by id.
    pub fn type_param_name(&self, id: TypeParamId) -> Option<String> {
        self.type_params
            .get(id.0 as usize)
            .map(|data| data.name.clone())
    }

    /// The compile-time `ConstantValue` of a Java `static final` field (`Deflater.DEFAULT_COMPRESSION`).
    pub fn java_const_value(&self, owner: &str, name: &str) -> Option<kt_asm::symbols::Constant> {
        let key = (owner.to_owned(), name.to_owned());
        if let Some(cached) = self.java_const_values.borrow().get(&key) {
            return cached.clone();
        }
        let value = self.classpath_class(owner).and_then(|node| {
            node.fields
                .into_iter()
                .find(|field| field.name == name)
                .and_then(|field| field.constant)
        });
        self.java_const_values
            .borrow_mut()
            .insert(key, value.clone());
        value
    }

    /// Next lambda ordinal for `(owner, method_name)` (shared across overloaded methods of the same name).
    /// Records a class name that an instruction copied from a library inline body into `owner`
    /// refers to.
    pub fn note_inlined_reference(&self, owner: &str, name: &str) {
        *self
            .inlined_references
            .borrow_mut()
            .entry(owner.to_owned())
            .or_default()
            .entry(name.to_owned())
            .or_insert(0) += 1;
    }

    /// Records that the code of `owner` itself names the nested class `name`, which keeps its
    /// `InnerClasses` entry even when only inlined library bytecode refers to it.
    pub fn note_source_reference(&self, owner: &str, name: &str) {
        self.source_references
            .borrow_mut()
            .entry(owner.to_owned())
            .or_default()
            .insert(name.to_owned());
    }

    /// Whether the code of `owner` itself names the nested class `name`.
    pub fn source_referenced(&self, owner: &str, name: &str) -> bool {
        self.source_references
            .borrow()
            .get(owner)
            .is_some_and(|names| names.contains(name))
    }

    /// How many references to `name` in `owner` were copied from library inline bodies.
    pub fn inlined_reference_count(&self, owner: &str, name: &str) -> usize {
        self.inlined_references
            .borrow()
            .get(owner)
            .and_then(|names| names.get(name))
            .copied()
            .unwrap_or(0)
    }

    pub fn next_lambda(&self, owner: &str, method: &str) -> u32 {
        let mut counts = self.lambda_counts.borrow_mut();
        let entry = counts
            .entry((owner.to_owned(), method.to_owned()))
            .or_insert(0);
        let current = *entry;
        *entry += 1;
        current
    }

    /// Reserves at least `ordinal + 1` in the lambda counter for `(owner, method)`.
    pub fn reserve_lambda(&self, owner: &str, method: &str, ordinal: u32) {
        let mut counts = self.lambda_counts.borrow_mut();
        let entry = counts
            .entry((owner.to_owned(), method.to_owned()))
            .or_insert(0);
        if *entry <= ordinal {
            *entry = ordinal + 1;
        }
    }

    /// Whether `internal` is a `sealed class` declared in this module.
    pub fn is_sealed(&self, internal: &str) -> bool {
        self.sealed_classes.contains(internal)
    }

    /// Mangled module name suffix for `internal` JVM member names (e.g. `http4k_core`).
    pub fn module_suffix(&self) -> &str {
        &self.module_suffix
    }

    /// The direct supertypes of a source class of the module.
    pub fn direct_supertypes(&self, class: &str) -> Option<&[Type]> {
        self.class_hierarchy
            .get(class)
            .map(|(_, supertypes)| supertypes.as_slice())
    }

    /// Type-parameter substitution map from `target` (a superinterface/superclass) into `sub`'s
    /// type parameters, walking `class_hierarchy`.
    pub fn supertype_substitution(
        &self,
        sub: &str,
        target: &str,
    ) -> HashMap<TypeParamId, kt_front::types::TypeArg> {
        if sub == target {
            return HashMap::new();
        }
        let mut queue: Vec<(String, HashMap<TypeParamId, kt_front::types::TypeArg>)> =
            vec![(sub.to_owned(), HashMap::new())];
        let mut visited = std::collections::HashSet::new();
        while let Some((current, map)) = queue.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            let Some((_, supertypes)) = self.class_hierarchy.get(&current) else {
                continue;
            };
            for supertype in supertypes {
                let Type::Class { id, args, .. } = supertype else {
                    continue;
                };
                let sup_name = id.internal_name();
                let Some((sup_params, _)) = self.class_hierarchy.get(&sup_name) else {
                    continue;
                };
                let mut next_map = HashMap::new();
                for (param, arg) in sup_params.iter().zip(args) {
                    let substituted = match arg {
                        kt_front::types::TypeArg::Star => kt_front::types::TypeArg::Star,
                        kt_front::types::TypeArg::Type(v, ty) => kt_front::types::TypeArg::Type(
                            *v,
                            kt_front::session::substitute(ty, &map),
                        ),
                    };
                    next_map.insert(*param, substituted);
                }
                if sup_name == target {
                    return next_map;
                }
                queue.push((sup_name, next_map));
            }
        }
        HashMap::new()
    }

    /// The compile-time constant value of a `const val` property of this module, if known.
    /// Whether a top-level property of the facade is delegated to a `ReadWriteProperty`.
    pub fn is_interface_delegate(&self, facade: &str, name: &str) -> bool {
        self.interface_delegates
            .contains(&(facade.to_owned(), name.to_owned()))
    }

    pub fn const_value(&self, owner: &str, name: &str) -> Option<kt_asm::symbols::Constant> {
        self.const_values
            .get(&(owner.to_owned(), name.to_owned()))
            .cloned()
    }

    /// Whether a type parameter is `reified`, which makes its function synthetic in the class.
    pub fn is_reified(&self, id: TypeParamId) -> bool {
        self.type_params
            .get(id.0 as usize)
            .is_some_and(|param| param.reified)
    }

    /// The upper bounds of a type parameter, as the declaration and its `where` clauses give them
    /// (an absent bound is `Any?`).
    /// Whether a type parameter's bounds are written in the source.
    pub fn written_bounds(&self, id: TypeParamId) -> bool {
        self.type_params
            .get(id.0 as usize)
            .is_some_and(|param| param.written_bounds)
    }

    pub fn type_param_bounds(&self, id: TypeParamId) -> Vec<Type> {
        self.type_params
            .get(id.0 as usize)
            .map(|param| param.bounds.clone())
            .unwrap_or_default()
    }

    /// The declared variance of a class's type parameters, and whether it is final: from the module,
    /// or from the library's class file (its Kotlin metadata, or the built-in declarations).
    pub fn class_variance(&self, id: &ClassId) -> ClassVariance {
        let internal = id.internal_name();
        if let Some(variance) = self.source_variance.get(&internal) {
            return variance.clone();
        }
        if let Some(variance) = self.library_variance.borrow().get(&internal) {
            return variance.clone();
        }
        let variance = self.read_library_variance(id);
        self.library_variance
            .borrow_mut()
            .insert(internal, variance.clone());
        variance
    }

    fn read_library_variance(&self, id: &ClassId) -> ClassVariance {
        let jvm = crate::code::jvm_name(&id.internal_name());
        let file = self.classpath.class_file(&jvm).ok().flatten();
        let final_class = match &file {
            Some(bytes) => match kt_asm::reader::read_class(bytes) {
                Ok(node) => node.access & ACC_FINAL != 0 && node.access & ACC_ENUM == 0,
                Err(reason) => {
                    self.record_classpath_error(&jvm, &reason);
                    false
                }
            },
            None => false,
        } || (id.package == "kotlin"
            && PRIMITIVES.contains(&id.relative.as_str()));
        let parameters = if let Some(class) = self.classpath.builtin_class(id) {
            class
                .type_parameters
                .iter()
                .map(|parameter| metadata_variance(parameter.variance))
                .collect()
        } else {
            match file.as_deref().map(kt_classfile::read_java_class) {
                Some(Ok(java)) => match java.metadata {
                    Some(metadata) if metadata.kind == 1 => {
                        kt_metadata::model::read_class_metadata(&metadata.data1, &metadata.data2)
                            .map(|class| {
                                class
                                    .type_parameters
                                    .iter()
                                    .map(|parameter| metadata_variance(parameter.variance))
                                    .collect()
                            })
                            .unwrap_or_default()
                    }
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            }
        };
        ClassVariance {
            parameters,
            final_class,
        }
    }

    /// Whether a class is an anonymous object of the module.
    pub fn is_anonymous(&self, internal: &str) -> bool {
        self.anonymous.contains(internal)
    }

    /// Whether a class is a local class declared in a function body (not an anonymous object).
    pub fn is_declared_local(&self, internal: &str) -> bool {
        self.declared_local.contains(internal)
    }

    /// The local class of a function that an anonymous object or local class extends, if any.
    pub fn local_superclass(&self, internal: &str) -> Option<&str> {
        self.local_superclasses.get(internal).map(String::as_str)
    }

    /// Records a local class of a lambda body that an inline expansion creates (`inlined_created`).
    pub fn note_inline_local(&self, internal: &str) {
        if self.inline_expansions.get() > 0 && self.lambda_local_outers.contains_key(internal) {
            self.inlined_created
                .borrow_mut()
                .insert(internal.to_owned());
        }
    }

    /// The enclosing `(class, function)` of a local class declared in a lambda body (`MainKt`, `main`).
    pub fn lambda_local_outer(&self, internal: &str) -> Option<(String, String)> {
        self.lambda_local_outers.get(internal).cloned()
    }

    /// Whether a class is the subclass of an enum entry with a body.
    pub fn is_enum_entry_body(&self, internal: &str) -> bool {
        self.enum_entry_bodies.contains(internal)
    }

    /// The default methods of an interface of the module: name and descriptor.
    /// Whether a source superclass declares or inherits the method, so a subclass does not bridge it.
    pub fn superclass_implements(&self, class: &str, method: &str, descriptor: &str) -> bool {
        self.class_members
            .get(class)
            .is_some_and(|members| members.contains(&(method.to_owned(), descriptor.to_owned())))
    }

    /// Whether a source class's function (by name and parameter descriptors) is written with a boxed result.
    pub fn boxed_member(&self, class: &str, name: &str, parameters: &str) -> bool {
        self.boxed_members
            .contains(&(class.to_owned(), name.to_owned(), parameters.to_owned()))
    }

    /// Whether a source class's property overrides a generic member with a primitive type, so its getter returns the wrapper.
    pub fn boxed_getter(&self, class: &str, name: &str) -> bool {
        self.boxed_getters
            .contains(&(class.to_owned(), name.to_owned()))
    }

    /// Whether a source class declares a function of this name with no parameters itself (not inherited).
    pub fn declares_nullary(&self, internal: &str, name: &str) -> bool {
        self.own_nullary
            .contains(&(internal.to_owned(), name.to_owned()))
    }

    pub fn interface_defaults(&self, internal: &str) -> Vec<DefaultMethod<'a>> {
        self.interface_defaults
            .get(internal)
            .cloned()
            .unwrap_or_default()
    }

    /// Starts the inlined lines of a lambda class's body, which has its own source map: the file's lines are
    /// set aside (with its next virtual line and its library sources) until `end_body`.
    pub(crate) fn begin_body(&self, file: usize) -> FileState {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let next = std::mem::replace(&mut lines.next, Rc::new(Cell::new(lines.lines + 1)));
        FileState {
            ranges: std::mem::take(&mut lines.ranges),
            next,
            sources: std::mem::take(&mut lines.sources),
            normal: std::mem::take(&mut lines.normal),
            scopes: std::mem::take(&mut lines.scopes),
        }
    }

    /// Starts the body of a lambda method: its inlined lines are numbered from a provisional base,
    /// as kotlinc generates the lambda methods after the class's other methods. Returns the file's
    /// next line and the base.
    pub(crate) fn begin_lambda_lines(&self, file: usize) -> LambdaLines {
        self.lambda_depth.set(self.lambda_depth.get() + 1);
        let index = self.provisional.get();
        self.provisional.set(index + 1);
        let base = PROVISIONAL_LINES + index * PROVISIONAL_SPAN;
        let mut files = self.files.borrow_mut();
        let next = files[file].next.get();
        files[file].next.set(base);
        // The lambda method has mappers of its own: those of the inline lambda bodies around it are set aside.
        let scopes = std::mem::take(&mut files[file].scopes);
        LambdaLines { next, base, scopes }
    }

    /// Ends the body of a lambda method: its provisional ranges are set aside for the method, and
    /// the file's next line is restored.
    pub(crate) fn end_lambda_lines(
        &self,
        file: usize,
        LambdaLines { next, base, scopes }: LambdaLines,
        method: &str,
        descriptor: &str,
    ) {
        self.lambda_depth
            .set(self.lambda_depth.get().saturating_sub(1));
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let (mut own, rest): (Vec<InlineRange>, Vec<InlineRange>) =
            std::mem::take(&mut lines.ranges)
                .into_iter()
                .partition(|range| range.virt >= base && range.virt < base + PROVISIONAL_SPAN);
        // The ranges are kept in the order of their provisional lines, which is the order kotlinc's
        // mapper of the method made them in (a source inline function's lines are recorded when its
        // body ends, after the library ranges inside it).
        own.sort_by_key(|range| range.virt);
        lines.ranges = rest;
        lines.next.set(next);
        lines.scopes = scopes;
        if !own.is_empty() {
            self.deferred_lines.borrow_mut().push((
                file,
                method.to_owned(),
                descriptor.to_owned(),
                own,
            ));
        }
    }

    /// Gives the lambda methods of a class their inlined lines, in the order of the class's
    /// methods, after the lines of the other methods, and rewrites their line numbers.
    pub(crate) fn finalize_lambda_lines(&self, file: usize, class: &mut kt_asm::tree::ClassNode) {
        let mut deferred = self.deferred_lines.borrow_mut();
        // The sources are numbered as kotlinc registers them: first those of the other methods, then
        // those that only the lambda methods use, in the order of the class's methods.
        {
            let mut files = self.files.borrow_mut();
            let lines = &mut files[file];
            let mut order: Vec<usize> = lines.normal.clone();
            for method in &class.methods {
                for (f, name, descriptor, ranges) in deferred.iter() {
                    if *f != file || *name != method.name || *descriptor != method.descriptor {
                        continue;
                    }
                    for range in ranges {
                        let index = (range.file as usize).wrapping_sub(2);
                        if index < lines.sources.len() && !order.contains(&index) {
                            order.push(index);
                        }
                    }
                }
            }
            for index in 0..lines.sources.len() {
                if !order.contains(&index) {
                    order.push(index);
                }
            }
            if order.iter().enumerate().any(|(new, old)| new != *old) {
                let mut new_of = vec![0u32; lines.sources.len()];
                for (new, old) in order.iter().enumerate() {
                    new_of[*old] = new as u32;
                }
                let remap = |id: u32| -> u32 {
                    let index = (id as usize).wrapping_sub(2);
                    new_of.get(index).map_or(id, |new| new + 2)
                };
                lines.sources = order
                    .iter()
                    .map(|old| lines.sources[*old].clone())
                    .collect();
                for range in &mut lines.ranges {
                    range.file = remap(range.file);
                }
                for (f, _, _, ranges) in deferred.iter_mut() {
                    if *f == file {
                        for range in ranges.iter_mut() {
                            range.file = remap(range.file);
                        }
                    }
                }
            }
            lines.normal = (0..lines.sources.len()).collect();
        }
        for method in &mut class.methods {
            let Some(position) = deferred.iter().position(|(f, name, descriptor, _)| {
                *f == file && *name == method.name && *descriptor == method.descriptor
            }) else {
                continue;
            };
            let (_, _, _, ranges) = deferred.remove(position);
            let mut mapped: Vec<(u32, u32, u32)> = Vec::new();
            {
                let mut files = self.files.borrow_mut();
                let lines = &mut files[file];
                for range in ranges {
                    // The one line of `fake.kt` is shared by the class's methods.
                    let fake = lines
                        .sources
                        .get((range.file as usize).wrapping_sub(2))
                        .is_some_and(|(name, _)| name == "fake.kt");
                    if fake
                        && let Some(known) =
                            lines.ranges.iter().find(|known| known.file == range.file)
                    {
                        mapped.push((range.virt, range.count, known.virt));
                        continue;
                    }
                    let virt = lines.next.get();
                    lines.next.set(virt + range.count);
                    mapped.push((range.virt, range.count, virt));
                    lines.ranges.push(InlineRange { virt, ..range });
                }
            }
            if let Some(code) = &mut method.code {
                for (_, line) in &mut code.lines {
                    if let Some((from, _, to)) = mapped
                        .iter()
                        .find(|(from, count, _)| *line >= *from && *line < from + count)
                    {
                        *line = to + (*line - from);
                    }
                }
            }
        }
    }

    /// Ends the inlined lines of a class body, restoring the file's lines set aside by `begin_body`.
    pub(crate) fn end_body(&self, file: usize, state: FileState) {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        lines.ranges = state.ranges;
        lines.next = state.next;
        lines.sources = state.sources;
        lines.normal = state.normal;
        lines.scopes = state.scopes;
    }

    /// Records the class of the reference with this ordinal in the body of a public inline function.
    pub fn record_inline_reference(&self, owner: &str, function: &str, ordinal: u32, name: &str) {
        self.inline_references.borrow_mut().insert(
            (owner.to_owned(), function.to_owned(), ordinal),
            name.to_owned(),
        );
    }

    /// Records the class of the lambda with this ordinal in the body of a public inline function.
    pub fn record_inline_lambda(
        &self,
        owner: &str,
        function: &str,
        ordinal: u32,
        name: &str,
        reified: bool,
    ) {
        self.inline_lambdas.borrow_mut().insert(
            (owner.to_owned(), function.to_owned(), ordinal),
            (name.to_owned(), reified),
        );
    }

    /// The class of the lambda with this ordinal in the body of a public inline function, and whether it is
    /// reified, if its owner has been compiled.
    pub fn inline_lambda(
        &self,
        owner: &str,
        function: &str,
        ordinal: u32,
    ) -> Option<(String, bool)> {
        let key = (owner.to_owned(), function.to_owned(), ordinal);
        let found = self.inline_lambdas.borrow().get(&key).cloned();
        if found.is_none() {
            self.inline_misses.borrow_mut().push(key);
        }
        found
    }

    /// The classes of the lambdas and references of the module's public inline functions, once every
    /// file is compiled, when a call site asked for one before its owner was compiled: a second pass
    /// starts with them (`seed_inline`), as kotlinc compiles an inline function on demand.
    pub fn inline_records_for_rerun(&self) -> Option<InlineRecords> {
        let lambdas = self.inline_lambdas.borrow();
        self.inline_misses
            .borrow()
            .iter()
            .any(|key| lambdas.contains_key(key))
            .then(|| (lambdas.clone(), self.inline_references.borrow().clone()))
    }

    /// Starts the module with the inline records of a first pass (`inline_records_for_rerun`).
    pub fn seed_inline(&self, records: InlineRecords) {
        let (lambdas, references) = records;
        *self.inline_lambdas.borrow_mut() = lambdas;
        *self.inline_references.borrow_mut() = references;
    }

    /// The class of the reference with this ordinal in the body of a public inline function, if its
    /// owner has been compiled.
    pub fn inline_reference(&self, owner: &str, function: &str, ordinal: u32) -> Option<String> {
        self.inline_references
            .borrow()
            .get(&(owner.to_owned(), function.to_owned(), ordinal))
            .cloned()
    }

    /// The next number of a callable reference in a method (`Owner$method$1`, `Owner$method$2`).
    pub fn next_reference(&self, outer: &str, method: &str) -> u32 {
        let mut references = self.references.borrow_mut();
        let count = references.entry(format!("{outer}${method}")).or_insert(0);
        *count += 1;
        *count
    }

    /// Reserves a pre-assigned 1-based local-class number so fallback `next_reference` stays ahead.
    pub fn reserve_reference(&self, outer: &str, method: &str, number: u32) {
        let mut references = self.references.borrow_mut();
        let count = references.entry(format!("{outer}${method}")).or_insert(0);
        if *count < number {
            *count = number;
        }
    }

    /// The `InnerClasses` entries of the synthetic classes recorded so far, for the class that
    /// refers to them.
    pub fn synthetic_entries(&self) -> Vec<kt_asm::tree::InnerClassNode> {
        self.synthetic
            .borrow()
            .iter()
            // A copy of an inlined body's class is not listed by the class that inlines it, as kotlinc
            // leaves it out.
            .filter(|class| !class.name.contains("$inlined$"))
            .map(|class| match class.name.strip_suffix("$WhenMappings") {
                Some(owner) => crate::enum_when::mapping_entry(owner),
                // An enum entry's subclass is a nested `static final` class of the enum, named by the entry.
                None if class
                    .name
                    .rsplit_once('$')
                    .is_some_and(|(owner, entry)| !entry.contains('$') && self.is_enum(owner)) =>
                {
                    let (owner, entry) = class.name.rsplit_once('$').unwrap_or_default();
                    kt_asm::tree::InnerClassNode {
                        name: class.name.clone(),
                        outer: Some(owner.to_owned()),
                        inner: Some(entry.to_owned()),
                        access: kt_asm::opcodes::ACC_STATIC | kt_asm::opcodes::ACC_FINAL,
                    }
                }
                None => kt_asm::tree::InnerClassNode {
                    name: class.name.clone(),
                    outer: None,
                    inner: None,
                    access: class
                        .inner_classes
                        .iter()
                        .find(|entry| entry.name == class.name)
                        .map_or(
                            kt_asm::opcodes::ACC_STATIC
                                | kt_asm::opcodes::ACC_FINAL
                                | kt_asm::opcodes::ACC_SYNTHETIC,
                            |entry| entry.access,
                        ),
                },
            })
            .collect()
    }

    /// Records a synthetic class that a lowering produced.
    /// The number of an enum entry in the `when` mappings of an owner, and the mapping's field.
    pub fn enum_switch(&self, owner: &str, enum_class: &str, entry: &str) -> (String, i32) {
        crate::enum_when::switch_value(
            &mut self.enum_mappings.borrow_mut(),
            owner,
            enum_class,
            entry,
        )
    }

    /// The field of an enum's array in the owner's mappings, for a `when` that names no entry.
    pub fn enum_field(&self, owner: &str, enum_class: &str) -> String {
        crate::enum_when::switch_field(&mut self.enum_mappings.borrow_mut(), owner, enum_class)
    }

    /// The `$WhenMappings` class of an owner, when a `when` of it switches on an enum: added to the
    /// synthetic classes, so that the owner's `InnerClasses` names it.
    pub fn add_enum_mappings(&self, owner: &str) {
        let class = self
            .enum_mappings
            .borrow()
            .iter()
            .find(|m| m.owner == owner)
            .map(crate::enum_when::mapping_class);
        if let Some(class) = class {
            self.add_synthetic(class);
        }
    }

    pub fn add_synthetic(&self, class: kt_asm::tree::ClassNode) {
        if let Some(function) = self.current_function.get() {
            self.enclosing_functions
                .borrow_mut()
                .entry(class.name.clone())
                .or_insert(function);
        }
        if let Some((owner, method)) = &class.outer {
            self.record_outer(
                class.name.clone(),
                owner.clone(),
                method.as_ref().map(|(m, _)| m.clone()),
            );
        }
        {
            let mut creations = self.creations.borrow_mut();
            let next = creations.len();
            creations.entry(class.name.clone()).or_insert(next);
        }
        if self.inline_expansions.get() > 0 {
            self.inlined_created.borrow_mut().insert(class.name.clone());
        }
        self.synthetic.borrow_mut().push(class);
    }

    /// Runs `expand` as the expansion of an inline lambda body: the synthetic classes it adds are
    /// `inlined_created`.
    pub fn inline_expansion<T>(&self, expand: impl FnOnce() -> T) -> T {
        self.inline_expansions.set(self.inline_expansions.get() + 1);
        let result = expand();
        self.inline_expansions.set(self.inline_expansions.get() - 1);
        result
    }

    /// Whether a synthetic class was added while an inline lambda body was expanded.
    pub fn is_inlined_created(&self, name: &str) -> bool {
        self.inlined_created.borrow().contains(name)
    }

    /// Records the enclosing class and optional method of an anonymous or synthetic class.
    pub fn record_outer(&self, name: String, owner: String, method: Option<String>) {
        self.outers.borrow_mut().insert(name, (owner, method));
    }

    /// Notes that kotlinc generates the method node of a function now, unless it did before: at
    /// the function's own turn, or at an inline call that expands it before that turn (kotlinc
    /// generates an inline function's node on demand for the inliner, so the classes its body
    /// refers to are registered in the owner's `InnerClasses` at that point).
    ///
    /// // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:generateMethodNode
    pub fn note_generated(&self, symbol: &FunctionSymbol<'_>) {
        let Some(key) = key(symbol) else {
            return;
        };
        let mut generated = self.generated.borrow_mut();
        if !generated.contains(&key) {
            generated.push(key);
        }
    }

    /// Makes `symbol` the function being lowered until the guard is dropped.
    pub fn enter_function(&self, symbol: &FunctionSymbol<'_>) -> FunctionGuard<'_> {
        let saved = self.current_function.replace(key(symbol));
        FunctionGuard {
            cell: &self.current_function,
            saved,
        }
    }

    /// Records the function that encloses an anonymous class.
    pub fn record_enclosing_function(&self, name: String, symbol: &FunctionSymbol<'_>) {
        if let Some(key) = key(symbol) {
            self.enclosing_functions.borrow_mut().insert(name, key);
        }
    }

    /// Registers a class in the creation order when it is not a synthetic class yet (an anonymous
    /// object is made by its own checked class, in the order the checker met it).
    pub fn record_creation(&self, name: &str) {
        let mut creations = self.creations.borrow_mut();
        let next = creations.len();
        creations.entry(name.to_owned()).or_insert(next);
    }

    /// The position of a synthetic class in the order the lowering made it, or `usize::MAX` when it is
    /// not a synthetic class. Classes of one enclosing function are generated in that order
    /// (`ctor15r35ag`, `zed`/`ab` references in one method).
    pub fn creation_rank(&self, name: &str) -> usize {
        self.creations
            .borrow()
            .get(name)
            .copied()
            .unwrap_or(usize::MAX)
    }

    /// The position of an anonymous class's enclosing function in kotlinc's generation order, or
    /// `usize::MAX` when it is not known.
    pub fn generation_rank(&self, name: &str) -> usize {
        let Some(key) = self.enclosing_functions.borrow().get(name).copied() else {
            return usize::MAX;
        };
        self.generated
            .borrow()
            .iter()
            .position(|generated| *generated == key)
            .unwrap_or(usize::MAX)
    }

    /// The recorded enclosing class and optional method of an anonymous or synthetic class.
    pub fn outer_of(&self, name: &str) -> Option<(String, Option<String>)> {
        self.outers.borrow().get(name).cloned()
    }

    /// Records the lambda method that an anonymous class is created in (`MainKt.h$lambda$1`), which is
    /// the method its `InnerClasses` entry sorts by once lambdas are methods.
    pub fn record_lambda_outer(&self, name: &str, method: &str) {
        self.lambda_outers
            .borrow_mut()
            .insert(name.to_owned(), method.to_owned());
    }

    pub fn lambda_outer_of(&self, name: &str) -> Option<String> {
        self.lambda_outers.borrow().get(name).cloned()
    }

    /// The synthetic classes recorded since the last call, in order.
    pub fn take_synthetic(&self) -> Vec<kt_asm::tree::ClassNode> {
        std::mem::take(&mut *self.synthetic.borrow_mut())
    }

    /// Records that a class uses a private member of `owner`, which the owner holds as `member`.
    pub fn request_member(&self, owner: &str, member: crate::access::Synthetic) {
        let late = matches!(member, crate::access::Synthetic::CompanionMarker);
        self.request_member_at(owner, member, u32::MAX, late);
    }

    /// Records a use at source line `line` (`u32::MAX` when unknown); `late` for a use in a class's
    /// static initializer (`<clinit>`).
    pub fn request_member_at(
        &self,
        owner: &str,
        member: crate::access::Synthetic,
        line: u32,
        late: bool,
    ) {
        let in_lambda = self.in_lambda_method.get();
        let mut members = self.members.borrow_mut();
        match members
            .iter()
            .position(|(name, existing, _, _, _)| name == owner && *existing == member)
        {
            Some(index) => {
                // A first use on an earlier line moves the member after the requests made before it: kotlinc
                // visits the source in order, while rmt compiled a nested class first, so a tie on the line is
                // broken by the request that set it (derived from kotlinc output, probe `p3`: `setCount` then
                // `getCount` on the assignment's line, with a nested class's read on a later line).
                let (_, _, first, only_late, only_lambda) = members.remove(index);
                let moved = line < first && self.facades.iter().any(|facade| facade == owner);
                let entry = (
                    owner.to_owned(),
                    member,
                    first.min(line),
                    only_late && late,
                    only_lambda && in_lambda,
                );
                if moved {
                    members.push(entry);
                } else {
                    members.insert(index, entry);
                }
            }
            None => members.push((owner.to_owned(), member, line, late, in_lambda)),
        }
    }

    /// Sets whether the code being lowered is a lambda's method body, and returns the previous state.
    pub fn enter_lambda_method(&self, in_lambda: bool) -> bool {
        self.in_lambda_method.replace(in_lambda)
    }

    /// The members that other classes use of `owner`'s private members, in the order requested. A
    /// file facade's are in the order of their first use in the source: kotlinc lowers a file in
    /// source order, while rmt compiles its classes first (derived from kotlinc output, `CookieKt`).
    /// The requests of static initializers come last: kotlinc visits a class's `<clinit>` (which
    /// makes the companion) after its other methods (a `by lazy` lambda's `standardTypes_delegate$lambda$0`):
    /// `access$loadStandard`, then `<init>(DefaultConstructorMarker)` (derived from kotlinc output,
    /// `MimeTypes$Companion`; in `ZipkinTraces$Companion` both come from `<clinit>`, in order).
    /// A class's requests from its lambdas' methods come after its other methods': kotlinc lowers the
    /// lambdas to methods at the end of the class before it adds the accessors (`ZipkinTraces`:
    /// `access$getLens$cp` of `invoke`, then `access$getX_B3_SAMPLED$cp` of `set$lambda$0`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:lower
    pub fn members_of(&self, owner: &str) -> Vec<crate::access::Synthetic> {
        let mut members: Vec<(crate::access::Synthetic, u32, bool, bool)> = self
            .members
            .borrow()
            .iter()
            .filter(|(name, _, _, _, _)| name == owner)
            .map(|(_, member, line, late, lambda)| (member.clone(), *line, *late, *lambda))
            .collect();
        if self.facades.iter().any(|facade| facade == owner) {
            members.sort_by_key(|(_, line, _, _)| *line);
        } else {
            members.sort_by_key(|(_, _, _, lambda)| *lambda);
        }
        members.sort_by_key(|(_, _, late, _)| *late);
        members
            .into_iter()
            .map(|(member, _, _, _)| member)
            .collect()
    }

    /// The outer class and the field that holds the instance, when the class is a companion object.
    pub fn companion_of(&self, internal: &str) -> Option<(String, String)> {
        self.companions.get(internal).cloned()
    }

    /// Records the owner and the method name of a local function, by the checker's key.
    /// Holds the lambdas of a function's local functions until its `$default` method is lowered.
    pub fn hold_trailing_lambdas(&self, key: usize, lambdas: Vec<kt_asm::tree::MethodNode>) {
        self.trailing_lambdas.borrow_mut().insert(key, lambdas);
    }

    /// Notes that the method `name` of `class` is the getter of a local delegated property (row 15u35a2).
    pub fn note_delegate_getter(&self, class: &str, name: &str) {
        self.delegate_getters
            .borrow_mut()
            .insert((class.to_owned(), name.to_owned()));
    }

    /// Records the name a getter of a local delegated property in an inline lambda takes, by its placeholder (row 15u35a2c).
    pub fn name_delegate_getter(&self, placeholder: &str, name: String) {
        self.delegate_names
            .borrow_mut()
            .insert(placeholder.to_owned(), name);
    }

    /// The name of a method: the name recorded for a getter's placeholder, or the name itself (row 15u35a2c).
    pub fn method_name_of(&self, name: String) -> String {
        self.delegate_names
            .borrow()
            .get(&name)
            .cloned()
            .unwrap_or(name)
    }

    /// Whether `name` of `class` is a getter noted by `note_delegate_getter`.
    pub fn is_delegate_getter(&self, class: &str, name: &str) -> bool {
        self.delegate_getters
            .borrow()
            .contains(&(class.to_owned(), name.to_owned()))
    }

    /// The lambdas held for a function by `hold_trailing_lambdas`.
    pub fn take_trailing_lambdas(&self, key: usize) -> Vec<kt_asm::tree::MethodNode> {
        self.trailing_lambdas
            .borrow_mut()
            .remove(&key)
            .unwrap_or_default()
    }

    pub fn register_local(&self, key: u32, owner: &str, name: &str, captures: Vec<Capture>) {
        self.local_functions
            .borrow_mut()
            .insert(key, (owner.to_owned(), name.to_owned(), captures));
    }

    pub fn register_local_capture_names(&self, key: u32, names: Vec<String>) {
        self.local_capture_names.borrow_mut().insert(key, names);
    }

    /// The parameter names of the captured values of a local function (empty when none are registered).
    pub fn local_capture_names(&self, key: u32) -> Vec<String> {
        self.local_capture_names
            .borrow()
            .get(&key)
            .cloned()
            .unwrap_or_default()
    }

    /// The owner and the method name of a local function that has been lowered.
    pub fn local_function(&self, key: u32) -> Option<LocalFunction> {
        self.local_functions.borrow().get(&key).cloned()
    }

    /// Whether a method of `owner` is a lowered local function (`f$g`).
    pub fn is_local_function_method(&self, owner: &str, name: &str) -> bool {
        self.local_functions
            .borrow()
            .values()
            .any(|(local_owner, local_name, _)| local_owner == owner && local_name == name)
    }

    /// The line where the declaration of a class of the module starts.
    pub fn class_line(&self, owner: &str) -> u32 {
        self.class_lines.get(owner).copied().unwrap_or(1)
    }

    /// The arity of the function type that a class of the module implements, if it does.
    pub fn function_arity(&self, internal: &str) -> Option<usize> {
        self.function_arities.get(internal).copied()
    }

    /// Whether a class of the module declares an `invoke` of its own or delegates a function type.
    pub fn declares_invoke(&self, internal: &str) -> bool {
        self.invoke_declarers.contains(internal)
    }

    /// Whether a library class has a method of this name with no parameters, from its class file.
    pub fn has_nullary_method(&self, internal: &str, name: &str) -> bool {
        let Some(node) = self.classpath_class(&crate::code::jvm_name(internal)) else {
            return false;
        };
        node.methods
            .iter()
            .any(|method| method.name == name && method.descriptor.starts_with("()"))
    }

    /// The descriptor of a static field of a library class, from its class file.
    pub fn static_field(&self, internal: &str, name: &str) -> Option<String> {
        self.classpath_class(&crate::code::jvm_name(internal))?
            .fields
            .into_iter()
            .find(|field| field.name == name && field.access & 0x0008 != 0)
            .map(|field| field.descriptor)
    }

    /// The `InnerClasses` entry for a library nested class (such as `kotlin/random/Random$Default`
    /// or `java/util/Map$Entry`), read from its class file on the classpath.
    pub fn library_inner_class(&self, internal: &str) -> Option<kt_asm::tree::InnerClassNode> {
        self.classpath_class(&crate::code::jvm_name(internal))?
            .inner_classes
            .into_iter()
            .find(|entry| entry.name == internal)
    }

    /// Whether a class of the module is an inner class.
    pub fn is_inner(&self, internal: &str) -> bool {
        self.inner_classes.contains_key(internal)
    }

    /// Whether a signature of the module names this inner class of a generic class (row 15u38u3).
    pub fn in_generic_inner_signature(&self, internal: &str) -> bool {
        self.generic_inner_signatures.contains(internal)
    }

    /// The outer class of each inner class of the module, as JVM internal names.
    pub fn inner_outers(&self) -> &std::collections::HashMap<String, String> {
        &self.inner_classes
    }

    /// Whether a class is an interface: a class of the module, or a library class whose class file
    /// has the interface flag.
    pub fn is_interface(&self, internal: &str) -> bool {
        if self.interfaces.contains(internal) {
            return true;
        }
        if let Some(known) = self.library_interfaces.borrow().get(internal) {
            return *known;
        }
        let interface = self
            .classpath_class(&crate::code::jvm_name(internal))
            .is_some_and(|node| node.access & ACC_INTERFACE != 0);
        self.library_interfaces
            .borrow_mut()
            .insert(internal.to_owned(), interface);
        interface
    }

    /// The body of an inline function, if the symbol is one.
    pub fn inline(&self, symbol: &FunctionSymbol<'_>) -> Option<&InlineBody<'a>> {
        self.inline.get(&key(symbol)?)
    }

    /// The counter of the virtual lines of a file, which an expansion takes its lines from as its code is lowered.
    pub fn line_counter(&self, file: usize) -> Rc<Cell<u32>> {
        Rc::clone(&self.files.borrow()[file].next)
    }

    /// The first virtual line that a file's next expansion can use.
    pub fn next_line(&self, file: usize) -> u32 {
        self.files.borrow()[file].next.get()
    }

    /// The source map id of a library source file that the file's inlined code comes from, which is
    /// registered on first use.
    /// The facade of a source file, which its class file's own lines are mapped to.
    pub fn facade_of(&self, file: usize) -> &str {
        &self.facades[file]
    }

    pub fn source_id(&self, file: usize, name: &str, facade: &str) -> u32 {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let index = match lines
            .sources
            .iter()
            .position(|(n, f)| n == name && f == facade)
        {
            Some(index) => index,
            None => {
                lines.sources.push((name.to_owned(), facade.to_owned()));
                lines.sources.len() - 1
            }
        };
        // A source first used outside a lambda method's body keeps its place.
        if self.lambda_depth.get() == 0 && !lines.normal.contains(&index) {
            lines.normal.push(index);
        }
        index as u32 + 2
    }

    /// Records the line runs of one library expansion in `file`, and moves the next virtual line past
    /// them.
    pub fn commit_runs(&self, file: usize, call_line: u32, runs: &[LineRun]) {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        for run in runs {
            // A run that starts at a range of an earlier expansion grows that range (`BodyLines::extendable`).
            let copy = lines.copying;
            match lines.ranges.iter_mut().find(|range| {
                range.file == run.source
                    && range.first == run.first
                    && range.virt == run.virt
                    && range.call_line == call_line
                    && range.copy == copy
            }) {
                Some(range) => range.count = range.count.max(run.count),
                None => lines.ranges.push(InlineRange {
                    file: run.source,
                    first: run.first,
                    count: run.count,
                    virt: run.virt,
                    call_line,
                    copy,
                }),
            }
            lines.next.set(lines.next.get().max(run.virt + run.count));
        }
    }

    /// The name of a source file, as its source map names it.
    pub fn file_name(&self, file: usize) -> String {
        self.files.borrow()[file].name.clone()
    }

    /// The number of lines of a source file, which its source map records.
    pub fn line_count(&self, file: usize) -> u32 {
        self.files.borrow()[file].lines
    }

    /// The source files that a file's inlined code comes from besides itself, with their facades.
    pub fn sources(&self, file: usize) -> Vec<(String, String)> {
        self.files.borrow()[file].sources.clone()
    }

    /// The method of a library inline function, read from its class file, which is cached.
    pub fn library_method(
        &self,
        part: &str,
        name: &str,
        descriptor: &str,
    ) -> Result<Rc<LibraryMethod>, String> {
        let key = (part.to_owned(), name.to_owned(), descriptor.to_owned());
        if let Some(method) = self.libraries.borrow().get(&key) {
            return Ok(Rc::clone(method));
        }
        let bytes = self
            .classpath
            .class_file(part)?
            .ok_or_else(|| format!("the class {part} of an inline function is not found"))?;
        let mut method = library::load(&bytes, part, name, descriptor)?;
        // The `@InlineOnly` of a property's getter is on its synthetic `getX$annotations(P)V` method, not on
        // the getter (derived from the stdlib's `MathJVM.kt` `absoluteValue`), so the getter is inline-only too.
        if !method.inline_only
            && let Some(close) = descriptor.find(')')
            && let Ok(annotations) = library::load(
                &bytes,
                part,
                &format!("{name}$annotations"),
                &format!("{}V", &descriptor[..=close]),
            )
        {
            method.inline_only = annotations.inline_only;
        }
        let method = Rc::new(method);
        self.libraries.borrow_mut().insert(key, Rc::clone(&method));
        Ok(method)
    }

    /// Records a copy of a library's anonymous class for an inline body, named `Owner$f$$inlined$fn$N`
    /// as kotlinc names it, and returns the name.
    pub fn add_inlined(&self, class: crate::library::InlinedClass<'a>) -> String {
        let name = self.inlined_name(&class.owner, &class.name_method, &class.callee);
        let mut class = class;
        class.name = name.clone();
        self.inlined.borrow_mut().push(class);
        name
    }

    /// The name of the next copy of a function's code that a caller of `callee` inlines, numbered
    /// among the copies of that name (`MainKt$main$$inlined$pick$1`).
    pub fn inlined_name(&self, owner: &str, method: &str, callee: &str) -> String {
        let base = format!("{owner}${method}$$inlined${callee}");
        let mut names = self.inlined_names.borrow_mut();
        let count = names.entry(base.clone()).or_insert(0);
        *count += 1;
        format!("{base}${count}")
    }

    /// Records a copy of an anonymous library object, built by `copy_singleton_objects`.
    pub fn add_inlined_object(&self, class: kt_asm::tree::ClassNode) {
        self.inlined_objects.borrow_mut().push(class);
    }

    /// The copies of anonymous library objects recorded so far, which are written after the facade.
    pub fn take_inlined_objects(&self) -> Vec<kt_asm::tree::ClassNode> {
        std::mem::take(&mut *self.inlined_objects.borrow_mut())
    }

    /// The copies of library anonymous classes recorded so far, which are written after the facade.
    pub fn take_inlined(&self) -> Vec<crate::library::InlinedClass<'a>> {
        std::mem::take(&mut *self.inlined.borrow_mut())
    }

    /// The class file of a library class, read from the class path.
    pub fn library_class(&self, part: &str) -> Result<kt_asm::tree::ClassNode, String> {
        let bytes = self
            .classpath
            .class_file(part)?
            .ok_or_else(|| format!("the class {part} of an inline function is not found"))?;
        kt_asm::reader::read_class(&bytes).map_err(|reason| format!("{part}: {reason}"))
    }

    /// Maps a line of an inlined body (line `input` of the source `source`, inlined at `call_line`) to a
    /// virtual line, in the mapper of the innermost inline lambda body being lowered, or else in the
    /// method's (its ranges from `start` on).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAPBuilder.kt:SourceMapper.mapLineNumber
    pub fn map_inline_line(
        &self,
        file: usize,
        source: u32,
        input: u32,
        call_line: u32,
        start: usize,
    ) -> u32 {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let copy = lines.copying;
        if let Some(scope) = lines.scopes.last_mut() {
            let virt = map_new_line(
                &mut scope.ranges,
                0,
                scope.max_used,
                source,
                input,
                call_line,
                copy,
            );
            scope.max_used = scope.max_used.max(virt);
            return virt;
        }
        let max_used = lines.next.get().saturating_sub(1);
        // A line without a call site (`fake.kt`'s) is the class's one line: the class's mapper reuses
        // the range that a method's mapper made first.
        let start = if call_line == 0 { 0 } else { start };
        let virt = map_new_line(
            &mut lines.ranges,
            start,
            max_used,
            source,
            input,
            call_line,
            copy,
        );
        lines.next.set(lines.next.get().max(virt + 1));
        virt
    }

    /// Starts the source mapper of an inline lambda's body (`LambdaScope`).
    pub fn begin_lambda_scope(&self, file: usize) {
        let mut files = self.files.borrow_mut();
        let lines = &mut files[file];
        let base = SCOPE_LINES + lines.scopes.len() as u32 * SCOPE_SPAN;
        lines.scopes.push(LambdaScope {
            ranges: Vec::new(),
            max_used: base - 1,
            base,
        });
    }

    /// Ends the source mapper of an inline lambda's body: each of the body's lines in its window is
    /// mapped into the enclosing mapper, in the order of the line entries, once each, with the call
    /// site of its range (kotlinc's `SourceMapCopier` of a lambda has no call site of its own).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/SMAPBuilder.kt:SourceMapCopier.mapLineNumber
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/MethodInliner.kt:doInline
    pub fn end_lambda_scope(&self, file: usize, start: usize, entries: &mut [(usize, u32)]) {
        let scope = {
            let mut files = self.files.borrow_mut();
            match files[file].scopes.pop() {
                Some(scope) => scope,
                None => return,
            }
        };
        let mut visited: HashMap<u32, u32> = HashMap::new();
        for (_, line) in entries.iter_mut() {
            if *line < scope.base || *line >= scope.base + SCOPE_SPAN {
                continue;
            }
            if let Some(&mapped) = visited.get(line) {
                *line = mapped;
                continue;
            }
            let Some(range) = scope
                .ranges
                .iter()
                .find(|range| *line >= range.virt && *line < range.virt + range.count)
                .copied()
            else {
                continue;
            };
            let mapped = self.map_inline_line(
                file,
                range.file,
                range.first + (*line - range.virt),
                range.call_line,
                start,
            );
            visited.insert(*line, mapped);
            *line = mapped;
        }
    }

    /// Marks the expansions recorded in a file from now on as a static copy's (`InlineRange::copy`) or
    /// not. Set around the lowering of a `Delegates` property's copy in the static initializer.
    pub fn set_copying(&self, file: usize, copying: bool) {
        self.files.borrow_mut()[file].copying = copying;
    }

    /// The expansions recorded in a file, in order.
    pub fn ranges(&self, file: usize) -> Vec<InlineRange> {
        self.files.borrow()[file].ranges.clone()
    }
}

impl Deref for Module<'_> {
    type Target = [String];

    fn deref(&self) -> &[String] {
        &self.facades
    }
}

/// The default methods of each interface of the module, with those it inherits from its module
/// superinterfaces (not overridden), in kotlinc's order: its own first, then each superinterface's.
fn close_interface_defaults<'a>(
    check: &ModuleCheck<'a>,
    own: HashMap<String, Vec<DefaultMethod<'a>>>,
) -> HashMap<String, Vec<DefaultMethod<'a>>> {
    let mut supers: HashMap<String, Vec<String>> = HashMap::new();
    // The names of each interface's functions in declaration order, abstract ones included.
    let mut declared: HashMap<String, Vec<String>> = HashMap::new();
    for class in check.classes.iter().flatten() {
        if class.symbol.kind != ClassKind::Interface {
            continue;
        }
        // Keyed by line, then by the member's index on it, as the interface's members are written.
        let mut lines: Vec<((u32, u32), String)> = class
            .symbol
            .properties
            .iter()
            .map(|property| {
                (
                    crate::class::member_key(
                        property.declaration.map_or(0, |d| d.line),
                        crate::class::property_order(class, &property.name),
                    ),
                    crate::mangle::getter_name(&property.name, &property.ty),
                )
            })
            .chain(class.functions.iter().map(|function| {
                (
                    crate::class::member_key(
                        function.symbol.declaration.map_or(0, |d| d.line),
                        Some(function.order),
                    ),
                    crate::code::method_name(&function.symbol),
                )
            }))
            .collect();
        lines.sort_by_key(|(key, _)| *key);
        let mut names: Vec<String> = Vec::new();
        for (_, name) in lines {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        declared.insert(class.symbol.id.internal_name(), names);
        let names = class
            .symbol
            .supertypes
            .iter()
            .filter_map(|ty| match ty {
                Type::Class { id, .. } if own.contains_key(&id.internal_name()) => {
                    Some(id.internal_name())
                }
                _ => None,
            })
            .collect();
        supers.insert(class.symbol.id.internal_name(), names);
    }
    let mut closed: HashMap<String, Vec<DefaultMethod<'a>>> = HashMap::new();
    let mut names: Vec<String> = own.keys().cloned().collect();
    names.sort();
    for name in names {
        close_one(&name, &own, &supers, &mut closed, &mut Vec::new());
    }
    // The defaults are in the order of their names in the interface's scope: its own declarations,
    // abstract ones included, then its superinterfaces' (`header(String)` before `toMessage()` when
    // the interface declares a `header` overload first), as FIR's member scope lists them by name.
    // Derived from kotlinc output (`MemoryRequest`, `MemoryResponse`).
    let mut orders: HashMap<String, Vec<String>> = HashMap::new();
    for name in closed.keys() {
        name_order(name, &declared, &supers, &mut orders, &mut Vec::new());
    }
    for (name, defaults) in &mut closed {
        if let Some(order) = orders.get(name) {
            defaults.sort_by_key(|d| order.iter().position(|n| *n == d.0).unwrap_or(usize::MAX));
        }
    }
    closed
}

fn name_order(
    name: &str,
    declared: &HashMap<String, Vec<String>>,
    supers: &HashMap<String, Vec<String>>,
    orders: &mut HashMap<String, Vec<String>>,
    visiting: &mut Vec<String>,
) {
    if orders.contains_key(name) || visiting.iter().any(|v| v == name) {
        return;
    }
    visiting.push(name.to_owned());
    let mut order = declared.get(name).cloned().unwrap_or_default();
    for sup in supers.get(name).cloned().unwrap_or_default() {
        name_order(&sup, declared, supers, orders, visiting);
        for method in orders.get(&sup).cloned().unwrap_or_default() {
            if !order.contains(&method) {
                order.push(method);
            }
        }
    }
    visiting.pop();
    orders.insert(name.to_owned(), order);
}

fn close_one<'a>(
    name: &str,
    own: &HashMap<String, Vec<DefaultMethod<'a>>>,
    supers: &HashMap<String, Vec<String>>,
    closed: &mut HashMap<String, Vec<DefaultMethod<'a>>>,
    visiting: &mut Vec<String>,
) {
    if closed.contains_key(name) || visiting.iter().any(|v| v == name) {
        return;
    }
    visiting.push(name.to_owned());
    let mut defaults = own.get(name).cloned().unwrap_or_default();
    for sup in supers.get(name).cloned().unwrap_or_default() {
        close_one(&sup, own, supers, closed, visiting);
        for method in closed.get(&sup).cloned().unwrap_or_default() {
            if !defaults.iter().any(|d| d.0 == method.0 && d.1 == method.1) {
                defaults.push(method);
            }
        }
    }
    visiting.pop();
    closed.insert(name.to_owned(), defaults);
}

/// Restores the function being lowered when its method is done (`Module::enter_function`).
pub struct FunctionGuard<'m> {
    cell: &'m Cell<Option<usize>>,
    saved: Option<usize>,
}

impl Drop for FunctionGuard<'_> {
    fn drop(&mut self) {
        self.cell.set(self.saved);
    }
}

/// The key of a function's declaration: the address of its declaration in the module's syntax.
fn key(symbol: &FunctionSymbol<'_>) -> Option<usize> {
    symbol
        .declaration
        .map(|declaration| declaration as *const _ as usize)
}

fn inline_body<'a>(function: &CheckedFunction<'a>) -> Option<InlineBody<'a>> {
    if !function.symbol.flags.inline {
        return None;
    }
    let body = function.body.body.as_ref()?;
    Some(InlineBody {
        receiver_key: function.body.receiver_key,
        return_key: function.body.return_key,
        name: function.symbol.name.clone(),
        locals: function.body.locals.clone(),
        parameters: function.body.parameters.clone(),
        body: body.clone(),
        return_type: function.symbol.return_type.clone(),
        defaults: function.body.defaults.clone(),
        end_line: match body {
            Expr::Block { end_line, .. } => *end_line,
            other => other.line(),
        },
    })
}

/// The inner classes of a generic class (`class Outer<U> { inner class In }`) that a signature of the module
/// names without its outer type's arguments (`Outer<U>.In`): a supertype, a property's extension receiver. kotlinc
/// writes the outer type's arguments in those signatures, which is not written yet (row 15u38u3). Every other
/// position is written with its outer arguments (a constructor's parameter, a function's receiver, parameter,
/// `vararg` element or result, a property's type, and the type arguments of those): rows 15u20c1, 15u20j1a to
/// 15u20j1f. Only a class's own signatures and the top-level ones are read; a local `val` of the type writes no
/// signature (probe `g2`).
fn generic_inner_signature_classes(
    check: &ModuleCheck<'_>,
    inner: &HashMap<String, String>,
) -> HashSet<String> {
    let generic: HashSet<String> = check
        .classes
        .iter()
        .flatten()
        .filter(|class| !class.symbol.type_params.is_empty())
        .map(|class| class.symbol.id.internal_name())
        .collect();
    let generic_inner: HashSet<&String> = inner
        .iter()
        .filter(|(_, outer)| generic.contains(*outer))
        .map(|(name, _)| name)
        .collect();
    let mut found = HashSet::new();
    if generic_inner.is_empty() {
        return found;
    }
    fn visit(ty: &Type, generic_inner: &HashSet<&String>, found: &mut HashSet<String>) {
        match ty {
            Type::Class { id, args, .. } => {
                let name = id.internal_name();
                if generic_inner.contains(&name) {
                    found.insert(name);
                }
                for arg in args {
                    if let kt_front::types::TypeArg::Type(_, inner) = arg {
                        visit(inner, generic_inner, found);
                    }
                }
            }
            Type::Flexible(lower, upper) => {
                visit(lower, generic_inner, found);
                visit(upper, generic_inner, found);
            }
            Type::Param { .. } | Type::Error => {}
        }
    }
    // A type that the metadata and the signatures write with its outer type's arguments (a property's type, a parameter,
    // a receiver, a result, and the type arguments of those): such an inner class with its outer arguments is not
    // named, and its own arguments are visited the same way. The outer arguments are written by the metadata
    // (`FunctionSignature::return_outer_arguments`, `parameter_outer_arguments`, `receiver_outer_arguments`,
    // `ConstructorSignature::parameter_outer_arguments`, `PropertySignature::outer_arguments`,
    // `TypeArgRef::Class::outer_arguments`, `TypeSignature::outer_arguments`) and by `generic_text` (rows 15u20c1,
    // 15u20j1a to 15u20j1f). Derived from kotlinc output: probes `p2` (property `LOuter<TU;>.In;`), `p3`
    // (`List<Outer<U>.In>`), `pr1` to `pr3`.
    fn visit_written(
        ty: &kt_front::types::Type,
        generic_inner: &HashSet<&String>,
        found: &mut HashSet<String>,
    ) {
        match ty {
            kt_front::types::Type::Class { id, args, .. } => {
                let name = id.internal_name();
                if generic_inner.contains(&name) && ty.outer_args().is_empty() {
                    found.insert(name);
                }
                for arg in args {
                    if let kt_front::types::TypeArg::Type(_, inner) = arg {
                        visit_written(inner, generic_inner, found);
                    }
                }
            }
            kt_front::types::Type::Flexible(lower, upper) => {
                visit_written(lower, generic_inner, found);
                visit_written(upper, generic_inner, found);
            }
            kt_front::types::Type::Param { .. } | kt_front::types::Type::Error => {}
        }
    }
    // A constructor's `return_type` is its class, which no signature names (only the parameters are). A parameter (a
    // constructor's, a `vararg`'s array with its element) and a receiver are written with the outer arguments too
    // (probes `pr1` to `pr3`, `Holder(h: LOuter<String>.In;)V`, `twice(LOuter<String>.In;)I`, `sum([LOuter<TU;>.In;)I`).
    let visit_function =
        |function: &FunctionSymbol<'_>, found: &mut HashSet<String>, result: bool| {
            for param in &function.params {
                visit_written(&param.ty, &generic_inner, found);
            }
            if result {
                visit_written(&function.return_type, &generic_inner, found);
            }
            if let Some(receiver) = &function.receiver {
                visit_written(receiver, &generic_inner, found);
            }
        };
    for class in check.classes.iter().flatten() {
        let symbol = &class.symbol;
        for supertype in &symbol.supertypes {
            visit(supertype, &generic_inner, &mut found);
        }
        for constructor in &symbol.constructors {
            visit_function(constructor, &mut found, false);
        }
        for function in &symbol.functions {
            visit_function(function, &mut found, true);
        }
        for property in &symbol.properties {
            visit_written(&property.ty, &generic_inner, &mut found);
            if let Some(receiver) = &property.receiver {
                visit(receiver, &generic_inner, &mut found);
            }
        }
    }
    for function in check.functions.iter().flatten() {
        visit_function(&function.symbol, &mut found, true);
    }
    // A top-level property's receiver is not written with its outer arguments yet (probe `proprecv`: the metadata's
    // receiver has no `outer_type`), so it is named without them and refused (row 15u20j1e1).
    for property in check.properties.iter().flatten() {
        visit_written(&property.symbol.ty, &generic_inner, &mut found);
        if let Some(receiver) = &property.symbol.receiver {
            visit(receiver, &generic_inner, &mut found);
        }
    }
    found
}
