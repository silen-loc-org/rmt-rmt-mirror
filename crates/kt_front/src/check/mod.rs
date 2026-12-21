//! The body checker: resolves every name and call in function bodies, property initializers and
//! class headers, and infers the types that the sources leave out.
//!
//! Resolution follows FIR's tower (compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/calls/
//! tower/FirTowerResolveTask.kt, TowerGroup.kt): local scopes first, then the non-local tower
//! elements from the innermost (the implicit receivers and static scopes of the enclosing classes,
//! then the file's importing scopes). A receiver contributes its members, then the extensions on it
//! from the local scopes, the non-local scopes and the member extensions of other receivers. The
//! class elements follow `BodyResolveContext.withRegularClass` and
//! `collectTowerDataElementsForClass` (ImplicitReceiverUtils.kt).

mod call;
mod expr;
pub mod infer;
mod jvm_field;
pub mod lookup;
mod loop_assigns;
mod mapped;

use std::collections::HashMap;
use std::rc::Rc;

use kt_parse::ast::{
    self, ClassDeclaration, ClassKind as AstClassKind, Declaration, FunctionBody,
    FunctionDeclaration, Member, TypeArgument, TypeRef,
};

use crate::captures::{
    Captures, closure_captured, refuse_shared_member_writes, refuse_shared_writes,
    refuse_shared_writes_accessor, refuse_shared_writes_expr,
};
use crate::fir::{self, Body, Capture, Expr, Local, LocalAccessor, LocalId, LocalKind, ThisTarget};
use crate::module::class_name;
use crate::names::ClassId;
use crate::session::{Session, TypeContext, substitute};
use crate::symbols::{ClassKind, ClassSymbol, FunctionSymbol, Origin, Owner, PropertySymbol};
use crate::types::{Type, TypeArg, TypeParamId, Variance};
use lookup::{IMPORT_KINDS, ImportKind};

/// A problem found while checking: the file, the line, and what could not be resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError {
    pub file: usize,
    pub line: u32,
    pub message: String,
}

/// An implicit receiver: its type, how to load it, and its label (`this@Label`).
#[derive(Clone)]
pub struct Receiver {
    pub ty: Type,
    pub value: ReceiverValue,
    pub label: Option<String>,
}

#[derive(Clone)]
pub enum ReceiverValue {
    This(ThisTarget),
    Object(ClassId),
}

/// A non-local element of the tower.
#[derive(Clone)]
pub enum TowerElement {
    Importing(ImportKind),
    /// The static scope of a class: its nested classes and Java statics.
    Static(ClassId),
    Receiver(Receiver),
}

/// A lexical scope inside a body: locals, local functions and local classes by name.
#[derive(Default, Clone)]
pub struct LocalScope<'a> {
    pub values: HashMap<String, LocalId>,
    pub functions: HashMap<String, Vec<Rc<FunctionSymbol<'a>>>>,
    pub classes: HashMap<String, ClassId>,
    /// Whether the scope holds the constructor parameters of a property initializer, which a lambda
    /// in the initializer does not see: the lambda reads the property instead.
    pub hidden_in_lambdas: bool,
}

/// Where a `return` goes: the function or lambda, its label, and its return type (`None` while it
/// is being inferred, when the returned types are collected).
pub struct ReturnTarget {
    pub key: u32,
    pub label: Option<String>,
    pub expected: Option<Type>,
    pub returned: Vec<Type>,
}

/// What smart casts track: locals and `this`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FlowKey {
    Local(LocalId),
    This(ThisTarget),
    /// A stable property (a final `val` with the default getter) read from a stable receiver,
    /// by the property symbol's address.
    Member(Box<FlowKey>, usize),
}

/// A secondary constructor of a class, checked: its parameters are locals of its body, its
/// `this(...)` or `super(...)` call is an `Expr::New` with the checked arguments, and its body.
pub struct CheckedConstructor<'a> {
    /// The constructor's symbol, whose parameters are those of the declaration, in order.
    pub symbol: Rc<FunctionSymbol<'a>>,
    /// The locals of the parameters, in order, then the locals of the body.
    pub parameters: Vec<LocalId>,
    pub locals: Vec<Local>,
    /// The default value expression of each parameter, in order (`None` when it has no default).
    pub defaults: Vec<Option<Expr<'a>>>,
    /// The declaration line of the secondary constructor.
    pub line: u32,
    /// The index of the constructor among the class body's members (0 for the primary constructor), which
    /// orders its method against the members on the same line.
    pub order: u32,
    /// The delegation call (`this(...)`, or `super(...)` in a class without a primary constructor).
    pub delegation: Option<Expr<'a>>,
    /// The line of the delegation call's closing parenthesis, where the constructor returns.
    pub delegation_end_line: u32,
    pub body: Option<Expr<'a>>,
}

/// A class with the bodies of its member functions, checked.
/// A member function of a class and the supertype function that it overrides.
pub type OverridePairs<'a> = Vec<(Rc<FunctionSymbol<'a>>, Rc<FunctionSymbol<'a>>)>;
pub type PropertyOverridePairs<'a> = Vec<(Rc<PropertySymbol<'a>>, Rc<PropertySymbol<'a>>)>;

/// One `SuperInterface by expr` interface delegation clause of a class or object.
#[derive(Clone)]
pub struct CheckedDelegate<'a> {
    pub interface: Type,
    pub expr: Expr<'a>,
    pub line: u32,
    /// The members of the interface that the delegate receives calls of (`lookup::delegable_members`).
    pub members: Vec<lookup::DelegatedMember<'a>>,
}

pub struct CheckedClass<'a> {
    pub symbol: Rc<ClassSymbol<'a>>,
    /// For an anonymous object in a member property's initializer, the class of that property.
    pub property_owner: Option<ClassId>,
    /// Each member function of the class with the supertype function it overrides, when the two
    /// erase differently (a bridge answers to the overridden erasure).
    pub overrides: OverridePairs<'a>,
    /// Each member property of the class with the supertype property it overrides (for getter bridges).
    pub property_overrides: PropertyOverridePairs<'a>,
    /// The line of the class declaration.
    pub line: u32,
    /// The line where the class declaration starts: its first annotation's, else `line`.
    pub start_line: u32,
    /// The line of the primary constructor (its `constructor` keyword or the class's name), which
    /// the `$default` constructor is on.
    pub constructor_line: u32,
    /// The closing line of the primary constructor's parameter list (`)`), or `line` if none.
    pub constructor_end_line: u32,
    /// The `@Deprecated` annotation on the class, if any.
    pub deprecated: Result<Option<crate::deprecation::Deprecated>, String>,
    /// The internal names of the class's argument-less annotations with `BINARY` retention, in
    /// source order (`kotlin/ExposedCopyVisibility`): kotlinc writes them to the class's
    /// `RuntimeInvisibleAnnotations` and to its metadata.
    pub binary_annotations: Vec<String>,
    /// The internal names of the class's argument-less annotations that are source annotation classes with the
    /// `RUNTIME` retention (the default, or an explicit `@Retention(RUNTIME)`), in source order: kotlinc writes them
    /// to the class's `RuntimeVisibleAnnotations` and to its metadata (derived from kotlinc output, probe `pd2`,
    /// fixture `annot15h254c`, `annot15h254c2b`).
    pub runtime_annotations: Vec<String>,
    /// The class's annotations in source order (`ClassAnnotation`): a `Meta` for an annotation class's own
    /// `@Target` and `@Retention`, which kotlinc writes in this order before the Java `Retention` and `Target`
    /// (probe `o1`, fixture `annot15h254c2b`).
    pub class_annotations: Vec<crate::meta_annotation::ClassAnnotation>,
    /// The line of the first enum entry (the class's line for a class without entries), which an
    /// enum's static initializer is at.
    pub entry_line: u32,
    /// The line of each enum entry, in order.
    pub entry_lines: Vec<u32>,
    /// For an anonymous object, the function whose body declares it (its `EnclosingMethod`).
    pub enclosing: Option<Rc<FunctionSymbol<'a>>>,
    /// The superclass constructor call with the checked arguments, an `Expr::New` whose arguments
    /// may name the primary constructor's parameters (ids `0..n`, in declaration order).
    pub super_call: Option<Expr<'a>>,
    /// `Interface by expr` interface delegations on the class/object header, in declaration order.
    pub delegates: Vec<CheckedDelegate<'a>>,
    /// The stubs of the mutable collection members that the class gets (`lookup::collection_stubs`).
    pub collection_stubs: Vec<lookup::CollectionStub<'a>>,
    /// The built-in collection members with special bridges that the class inherits from a Java
    /// superclass (`lookup::java_collection_special_members`).
    pub java_special_members: Vec<lookup::JavaSpecialMember<'a>>,
    /// The members of a read-only `List` that the class, if abstract, declares abstract
    /// (`lookup::abstract_list_members`).
    pub abstract_list_members: Vec<lookup::AbstractListMember<'a>>,
    /// The table of the locals that the superclass call's arguments declare, by id.
    pub super_locals: Vec<Local>,
    /// The captures that only the superclass call of an anonymous object takes: constructor
    /// parameters, which are not fields.
    pub super_captures: Vec<Capture>,
    /// The superclass call arguments that kotlinc lifts to the call site (an anonymous object's):
    /// the temporaries that the `super_call` reads, in order, after the captured values.
    pub super_params: Vec<(LocalId, Type)>,
    pub functions: Vec<CheckedFunction<'a>>,
    /// The local delegated properties of the class's member functions, in order (its metadata's
    /// `class_local_variable`, row 15u35a2a).
    pub local_delegates: Vec<LocalDelegate>,
    /// The body properties of the class, in declaration order, with their initializers.
    pub property_initializers: Vec<CheckedProperty<'a>>,
    /// The `init { ... }` blocks of the class, in source order, with their member order (the index
    /// among the class body's members, which orders them against the property initializers), their
    /// start line and their body.
    pub init_blocks: Vec<(u32, u32, Body<'a>)>,
    /// The default value of each primary constructor parameter that has one, in order (the
    /// parameters are the ids `0..n`).
    pub constructor_defaults: Vec<Option<Expr<'a>>>,
    /// The values an anonymous object takes from its enclosing code: its constructor's parameters,
    /// in order, with whether each needs a synthetic backing field (used by member functions/getters).
    /// Empty for other classes.
    pub captures: Vec<(Capture, bool)>,
    /// The secondary constructors, in source order. Their symbols follow the primary constructor's
    /// (`symbol.constructors`).
    pub secondary: Vec<CheckedConstructor<'a>>,
    /// The checked constructor call of each enum entry that has arguments, in entry order.
    pub entry_calls: Vec<Option<Expr<'a>>>,
    /// The table of the locals that the entries' arguments declare (a lambda's `it`).
    pub entry_locals: Vec<Local>,
}

/// The superclass call of an anonymous object without its lifted arguments, which the enclosing code
/// evaluates: their captures are not the object's, so the object's captures are computed without them.
fn without_lifted<'a>(call: &Expr<'a>, lifted: &[(LocalId, Type)]) -> Expr<'a> {
    fn value<'a>(expr: &Expr<'a>, lifted: &[(LocalId, Type)]) -> Expr<'a> {
        match expr {
            Expr::GetLocal { id, ty, line }
                if lifted.iter().any(|(lifted_id, _)| lifted_id == id) =>
            {
                Expr::Const {
                    value: fir::Constant::Int(0),
                    ty: ty.clone(),
                    line: *line,
                }
            }
            Expr::TypeOp {
                operator,
                operand,
                target,
                ty,
                line,
            } => Expr::TypeOp {
                operator: *operator,
                operand: Box::new(value(operand, lifted)),
                target: target.clone(),
                ty: ty.clone(),
                line: *line,
            },
            other => other.clone(),
        }
    }
    match call {
        Expr::New {
            constructor,
            type_args,
            args,
            ty,
            line,
            end_line,
            outer,
            captured,
            site,
        } => Expr::New {
            constructor: constructor.clone(),
            type_args: type_args.clone(),
            args: args
                .iter()
                .map(|argument| match argument {
                    fir::Argument::Value(expr) => fir::Argument::Value(value(expr, lifted)),
                    other => other.clone(),
                })
                .collect(),
            ty: ty.clone(),
            line: *line,
            end_line: *end_line,
            outer: outer.as_ref().map(|outer| Box::new(value(outer, lifted))),
            captured: captured.iter().map(|expr| value(expr, lifted)).collect(),
            site: *site,
        },
        other => other.clone(),
    }
}

/// The outer class of a companion object, which holds it in a field. `None` for other classes.
pub fn companion_of(session: &Session<'_>, id: &ClassId) -> Option<ClassId> {
    let class = session.class(id).ok().flatten()?;
    if class.kind != ClassKind::Companion {
        return None;
    }
    let (outer, _) = id.relative.rsplit_once('.')?;
    Some(ClassId::new(id.package.clone(), outer))
}

/// A local delegated property of a file (`val numbers by lazy { .. }`), in the order it was checked: its name
/// and the type its getter returns (the file facade's `local_delegated_properties` in the metadata).
#[derive(Debug, Clone)]
pub struct LocalDelegate {
    pub name: String,
    pub ty: Type,
    /// The delegate is a user class (`by D()`), read through its `getValue` with the property reference in
    /// `$$delegatedProperties` (row 15u35a1), not through the `Lazy` of `lazy`.
    pub user: bool,
    /// A `Delegates.observable`/`vetoable` delegate: its `ReadWriteProperty` is called, not a user class. Its reference
    /// is still in `$$delegatedProperties`; an object's member local of it is lowered there (row 15u35a1baaa).
    pub interface: bool,
    /// A `var`: its setter is written too, and its reference is a `MutablePropertyReference0Impl`.
    pub mutable: bool,
    /// The delegate's index in the class's `$$delegatedProperties`, for a member function's user delegate (row 15u35a2bb).
    pub index: usize,
}

/// A local delegated property (`val numbers by lazy { .. }`) whose getter is written after its declaration.
pub struct DelegatePending<'a> {
    /// The property's local, which reads call the getter.
    pub getter: LocalId,
    /// The hidden `name$delegate` local that holds the `Lazy`.
    pub delegate: LocalId,
    pub name: String,
    pub value: Type,
    pub line: u32,
    /// The user delegate's `getValue` (row 15u35a1); `None` for `lazy`.
    pub user: Option<LocalAccessor<'a>>,
    /// A `val` `Map` delegate (`val n: Int by m`): its getter calls `MapsKt.getOrImplicitDefaultNullable`
    /// on the map, with the property's name, at this `$$delegatedProperties` index (row 15u35a1a).
    pub map: Option<usize>,
    /// The user delegate's `setValue` of a `var` (row 15u35a1).
    pub set: Option<LocalAccessor<'a>>,
    /// A `var` `Map` delegate: its setter calls `Map.put` at this `$$delegatedProperties` index (row 15u35a1aa).
    pub set_map: Option<usize>,
    /// A `Delegates.observable` delegate (row 15u35a1ab): its getter and setter call the `ReadWriteProperty`
    /// through the interface, at this `$$delegatedProperties` index.
    pub interface: Option<usize>,
}

pub struct Checker<'s, 'a> {
    pub session: &'s Session<'a>,
    pub file: usize,
    /// The classes of the file, in the order they were checked (a class before its nested classes).
    pub classes: Vec<CheckedClass<'a>>,
    /// The top-level properties of the file, checked in declaration order.
    pub properties: Vec<CheckedProperty<'a>>,
    /// The initializer that the last property check left, for the file's properties.
    pub last_initializer: Option<Expr<'a>>,
    /// The expression of the last property's getter, when it is written as `get() = expr`.
    pub last_getter: Option<Expr<'a>>,
    /// The backing-field local (`field`) of the getter in `last_getter`.
    pub last_getter_field: Option<LocalId>,
    /// The checked block of a custom setter (row 15r19j).
    pub last_setter: Option<CheckedSetter<'a>>,
    /// The checked delegate of the last property, when it is written as `by expr`.
    pub last_delegate: Option<Expr<'a>>,
    /// The `getValue` and `setValue` of the last property's delegate, when it is a user class's.
    pub last_delegate_accessors: Option<DelegateAccessors<'a>>,
    /// The function whose body is being checked, and how many anonymous objects each function has
    /// declared, which number their classes.
    pub enclosing: Option<Rc<FunctionSymbol<'a>>>,
    /// The class and the name of the member property whose initializer is being checked.
    pub property_scope: Option<(ClassId, String)>,
    /// Set for the next `with_constructor_parameters` call only: the `init` block of a value class, where a
    /// property parameter is the parameter (kotlinc's `constructor-impl` reads its copy, not `this.raw`).
    pub keep_constructor_properties: bool,
    /// Set while the members of an anonymous object are checked: its accessors see the locals of the
    /// code around it (captured by the object), where a class's accessors see none.
    pub in_anonymous_members: bool,
    /// The key of the receiver of the function checked last, when it is an extension.
    pub last_function_key: u32,
    pub anonymous_count: HashMap<String, u32>,
    /// Local number of each lambda taken at check time, by lambda key (`scope_local_number`).
    pub checked_lambda_numbers: HashMap<u32, u32>,
    /// Local number of each lambda AST taken at its first check (`checked_lambda_numbers` by key).
    pub lambda_numbers_by_ast: HashMap<usize, u32>,
    /// Local number of each callable reference AST taken at its first check.
    pub callable_numbers_by_ast: HashMap<usize, u32>,
    /// The argument of each infix call's operand, copied once (`infix_arguments` in `expr.rs`).
    pub infix_arguments: HashMap<usize, &'a [ast::Argument]>,
    /// Per-`(package/outer$name)` 0-based lambda ordinal counter assigned in source order
    /// (default parameters first, then function body).
    pub lambda_ordinals: HashMap<String, u32>,
    /// Set while `assign_numbers_expr` visits the `init` lambda of an array constructor (`IntArray(3) { .. }`),
    /// which is inlined and takes no `$lambda$N` ordinal.
    pub array_init_lambda: bool,
    /// Nesting depth of lambdas currently being checked (`0` = top level of current function).
    pub lambda_depth: u32,
    /// The id of the innermost lambda being checked (`0` = none, also in a member of an anonymous object). A local
    /// class that captures a local is constructed in the lambda that declares it (row 15u37d4e1a).
    pub lambda_id: u32,
    /// The last lambda id handed out by `enter_lambda`.
    pub lambda_ids: u32,
    /// The first local id declared in the innermost lambda being checked (`locals.len()` on entry). A local below it
    /// is captured by that lambda, and its value is not known there (`known_null`, `known_local_null`).
    pub lambda_local_base: usize,
    /// Nesting depth of `if` and `when` branches being checked, reset in a lambda's body: a `when`
    /// inside a branch does not take the expected type as its own (`when_expr`).
    pub branch_depth: u32,
    /// While numbering local classes, the names kotlinc puts between the enclosing scope and a class's
    /// number: the locals whose initializer holds it and the numbers of the lambdas around it.
    pub name_path: Vec<String>,
    /// The member function of an object expression whose body is checked: its locals and lambdas are
    /// numbered within it (`multi$1$optional$1`, numbered from 1 in each member).
    pub member_scope: Option<String>,
    /// While numbering local classes, how many lambda bodies enclose the expression being numbered.
    pub numbering_in_lambda: u32,
    /// Per enclosing lambda body being numbered (innermost last), the next 0-based ordinal of a lambda in it, inline
    /// ones included (`$this$main$lambda$0$1`: a receiver lambda after a `map` lambda in `main`'s lambda body).
    /// Derived from kotlinc output: probes `q1` and `q3`.
    pub lambda_body_ordinals: Vec<u32>,
    /// The getters of the local delegated properties checked so far, by the property's local: the getter
    /// function and the hidden `name$delegate` local it reads (row 15u35a).
    pub delegated_getters: HashMap<LocalId, (Rc<FunctionSymbol<'a>>, LocalId)>,
    /// The setters of the local delegated `var`s checked so far, by the `var`'s local: the setter function and
    /// the hidden `name$delegate` local it passes (row 15u35a1).
    /// The setter of each local delegated `var`, its delegate, and whether it is a `Map` setter (row 15u35a1aa).
    pub delegated_setters: HashMap<LocalId, (Rc<FunctionSymbol<'a>>, LocalId, bool)>,
    /// The local delegated properties checked so far, in order (their metadata, row 15u35a4).
    pub local_delegates: Vec<LocalDelegate>,
    /// The local delegated properties of the member functions of the class being checked, in order: they are
    /// in the class's metadata (`class_local_variable`), not the file facade's (row 15u35a2a). Saved and
    /// restored around each class, so a nested class's members do not land in its outer class's list.
    pub member_local_delegates: Vec<LocalDelegate>,
    /// The user delegates of the class being checked so far, its user-delegated properties and its member functions'
    /// user delegates in source order: the index of the next one in `$$delegatedProperties` (row 15u35a2bb). Saved
    /// and restored around each class, like `member_local_delegates`.
    pub class_user_delegates: usize,
    /// A local delegated property whose declaration was just checked: the block that holds it writes its
    /// getter after it (`Statement::DelegatedGetter`).
    pub delegate_pending: Option<DelegatePending<'a>>,
    /// The captures of each local function checked so far, by the checker's key.
    pub local_captures: HashMap<u32, Vec<Capture>>,
    /// The local classes checked so far, by id: the locals of the function that their members read
    /// (their captures, in order), and the function they are declared in (row 15u37d3).
    pub local_class_captures: HashMap<ClassId, LocalClassCaptures<'a>>,
    /// The local classes whose body is being checked, innermost last.
    pub local_classes_in_progress: Vec<ClassId>,
    /// The local classes constructed in their own body, whose captures are not known yet (row 15u37d3b).
    pub local_class_self_calls: std::collections::HashSet<ClassId>,
    /// The bodies of the local classes, checked at their declarations.
    pub local_bodies: usize,
    pub context: TypeContext,
    pub locals: Vec<Local>,
    /// Set for the left side of an elvis that is a safe access: its known receiver is folded by the elvis
    /// (`safe_receiver_local`), not by the access itself.
    pub keep_safe_access: bool,
    pub scopes: Vec<LocalScope<'a>>,
    pub tower: Vec<TowerElement>,
    pub flow: Vec<HashMap<FlowKey, Type>>,
    pub targets: Vec<ReturnTarget>,
    pub loops: Vec<(u32, Option<String>)>,
    /// The loops being checked, innermost last (see `LoopFlow`).
    pub loop_flows: std::cell::RefCell<Vec<LoopFlow>>,
    pub next_key: u32,
    pub errors: Vec<CheckError>,
    /// The keys of lambdas, whose bodies a plain `return` does not leave.
    pub lambda_keys: Vec<u32>,
    /// Set when a lambda's result did not fit the parameter type of the call being completed.
    pub lambda_mismatch: bool,
    /// The upper bound of the result variable of the lambda being checked, which its body is
    /// checked against (see `Checker::lambda`).
    pub lambda_result_bound: Option<Type>,
    /// The function whose argument the next lambda is (`Lambda::receiver_name`), taken by `lambda`.
    pub lambda_callee: Option<String>,
    /// The argument types of the `yield` calls checked so far, in order: the builder inference of `sequence { }`
    /// takes its element type from them (row 15u35f2h3).
    pub yield_types: Vec<Type>,
    /// The element type that the next `sequence { }` call takes as its type argument (set by its first pass).
    pub builder_type_arg: Option<Type>,
    /// Set when the next lambda is converted to a Java SAM (`Predicate<Int> { }`): its undeclared parameters are platform types.
    pub lambda_platform_sam: bool,
    /// Calls whose type variables were fixed without constraints: (callee address, line).
    pub unconstrained: std::collections::HashSet<(usize, u32)>,
    /// Set while a generic call that is an argument is checked against its parameter's type; the call's
    /// `complete` takes it (see `Inference::set_argument_position`).
    pub argument_call: bool,
    /// Generic calls whose arguments are all integer literals (`listOf(1, 2)`): their type is an integer literal
    /// type, approximated by the parameter they are passed for (see `Checker::integer_call`).
    pub integer_calls: std::collections::HashSet<(usize, u32)>,
    /// Constructor calls of generic classes (`W(x)` for `class W<T>`): their type arguments come from the
    /// arguments, so an argument that is one is checked again against the parameter's type (see `Checker::complete`).
    pub generic_constructor_calls: std::collections::HashSet<(usize, u32)>,
    /// The last number given to a call (`Checker::next_call_site`).
    pub call_sites: u32,
    /// How deep inference of implicit types has nested, to stop cycles.
    depth: usize,
}

/// The checked body of a declaration.
pub struct CheckedBody<'a> {
    pub owner: String,
    pub body: Body<'a>,
}

/// A top-level function with its checked body.
pub struct CheckedFunction<'a> {
    pub symbol: Rc<FunctionSymbol<'a>>,
    pub body: Body<'a>,
    /// The index of the function among the class body's members (0 for a top-level or local function).
    /// The back end writes the members in this order, which the line alone does not give on one line.
    pub order: u32,
    /// The typealias that each declared parameter type names, if any, and the one of the return
    /// type. The metadata records them; the types themselves are the expanded ones.
    pub parameter_aliases: Vec<Option<AliasUse>>,
    pub return_alias: Option<AliasUse>,
}

/// The captures of a local class: the locals of its function that its members read, in order, and
/// the function it is declared in (a constructor call must be made in that function's body).
#[derive(Clone)]
pub struct LocalClassCaptures<'a> {
    pub captures: Vec<Capture>,
    pub function: Option<Rc<FunctionSymbol<'a>>>,
    /// The lambda that declares the class (`Checker.lambda_id`), `0` for the function's body.
    pub lambda_id: u32,
    /// Whether the class takes locals only for its superclass (its captures end with the superclass's, row 15h258b).
    pub super_captured: bool,
}

/// What checking the module found, per file.
pub struct ModuleCheck<'a> {
    /// The internal names of the local classes declared in function bodies (`MainKt$countDown$Tick`).
    pub local_classes: std::collections::HashSet<String>,
    /// The local classes declared in a lambda body, by internal name, with the internal name of their
    /// enclosing class (`MainKt`) and their enclosing function (`main`): `InnerClasses` sorts them under the
    /// lambda (row 15u37d4e1).
    pub lambda_local_outers: std::collections::HashMap<String, (String, String)>,
    /// The typealiases of each file, by name, with the type they expand to.
    pub type_aliases: Vec<Vec<TypeAliasEntry>>,
    /// The local delegated properties of each file, in order (`LocalDelegate`).
    pub local_delegates: Vec<Vec<LocalDelegate>>,
    /// The errors of each file.
    pub errors: Vec<Vec<CheckError>>,
    /// The classes of each file, with their checked member functions.
    pub classes: Vec<Vec<CheckedClass<'a>>>,
    /// How many bodies each file had.
    pub bodies: Vec<usize>,
    /// The checked top-level functions of each file, in declaration order.
    pub functions: Vec<Vec<CheckedFunction<'a>>>,
    /// The checked top-level properties of each file, in declaration order.
    pub properties: Vec<Vec<CheckedProperty<'a>>>,
    /// The type parameters of the module, by id: their names, variances and bounds.
    pub type_params: Vec<crate::symbols::TypeParamData>,
    /// The own type parameter ids of each class the check loaded (sources and library), by internal name, in
    /// declaration order (`MutableMap` is `K`, `V`).
    pub class_type_params: HashMap<String, Vec<TypeParamId>>,
}

/// A typealias of a file: its name, its expansion, its line and its `@Deprecated` annotation.
pub struct TypeAliasEntry {
    pub name: String,
    pub expanded: Type,
    pub line: u32,
    pub deprecated: Result<Option<crate::deprecation::Deprecated>, String>,
    /// The type parameters of the alias, with their names.
    pub params: Vec<(crate::types::TypeParamId, String)>,
    /// The alias's visibility (`internal typealias`).
    pub visibility: crate::symbols::Visibility,
}

/// Whether a type is or has an unresolved part.
fn has_error(ty: &Type) -> bool {
    match ty {
        Type::Error => true,
        Type::Class { args, .. } => args.iter().any(|argument| match argument {
            TypeArg::Star => false,
            TypeArg::Type(_, argument) => has_error(argument),
        }),
        Type::Flexible(lower, upper) => has_error(lower) || has_error(upper),
        Type::Param { .. } => false,
    }
}

/// A typealias that a written type names, with the type arguments the written type gives it.
#[derive(Debug, Clone)]
pub struct AliasUse {
    pub name: String,
    /// The internal name of the alias with its package, such as `pkg/Box`.
    pub class_name: String,
    /// Whether the alias is declared in another file of the module than the use.
    pub cross_file: bool,
    pub args: Vec<TypeArg>,
}

/// The member operators of a class-property delegate written as `by expr` for a user class: its
/// `getValue`, the value type it returns, and its `setValue` for a `var`. A `Map` or `MutableMap`
/// delegate (`map` set) has no member operators: its accessors are the `MapsKt` extensions, so `get`
/// and `set` are `None` and `value` is the map's value type (row 15r44a1a3).
pub struct DelegateAccessors<'a> {
    pub get: Option<Rc<FunctionSymbol<'a>>>,
    pub value: Type,
    pub set: Option<Rc<FunctionSymbol<'a>>>,
    pub map: bool,
    /// A `ReadWriteProperty` of `Delegates.observable` or `vetoable`: its `getValue` and `setValue`
    /// are interface calls with the erased `Any?` value (row 15r44a1a2).
    pub interface: bool,
    /// A user interface's delegate (`val st: Rule = Store(); var top: Int by st`): its `getValue` and `setValue`
    /// are `invokeinterface` calls on the interface, not `invokevirtual` (row 15r44a1a7a2a). A top-level property only.
    pub owner_interface: bool,
}

/// A top-level property after checking: its symbol, its line and its initializer, which the file
/// facade runs in its static initializer.
pub struct CheckedProperty<'a> {
    pub symbol: Rc<PropertySymbol<'a>>,
    pub line: u32,
    /// The index of the property among the class body's members. The back end runs the initializers
    /// and `init` blocks in this order, which the line alone does not give on one line.
    pub order: u32,
    pub initializer: Option<Expr<'a>>,
    /// The expression of a getter written as `get() = expr`, which the getter returns.
    pub getter: Option<Expr<'a>>,
    /// The backing-field local (`field`) that the getter's expression reads.
    pub getter_field: Option<LocalId>,
    /// The expression of a delegate written as `by expr`, which the constructor stores.
    pub delegate: Option<Expr<'a>>,
    /// The block of a custom setter, which the setter method runs.
    pub setter: Option<CheckedSetter<'a>>,
    /// The locals of the initializer, its lambdas' parameters among them, by id.
    pub locals: Vec<Local>,
    /// The `getValue` and `setValue` of a delegate that is not `lazy` (`delegate` is its expression).
    pub delegate_accessors: Option<DelegateAccessors<'a>>,
    /// The property's index in the class's `$$delegatedProperties`, when it is a user delegate (row 15u35a2bb).
    pub delegate_index: usize,
}

/// The checked block of a custom setter (`set(v) { field = v }`). `field` is the backing field, a local
/// that the back end reads and stores as the field; `value` is the setter's parameter.
#[derive(Clone)]
pub struct CheckedSetter<'a> {
    pub body: Expr<'a>,
    pub value: LocalId,
    pub field: LocalId,
    /// Written as `set(v) = expr` (its block is synthetic), not as a `{ }` block.
    pub expression: bool,
}

/// Checks every body of the module.
/// Checks the module in two passes. The first infers the types of the declarations without a
/// written type, and the second builds the symbols with them, as the back end reads them.
pub fn check_inferred<'a>(
    module: &'a crate::SourceModule<'a>,
    classpath: &'a crate::Classpath,
) -> Result<ModuleCheck<'a>, String> {
    let (result, sessions) = check_inferred_keeping(module, classpath)?;
    // The sessions hold every library symbol that was loaded; the compiler exits soon after the
    // check, so they are not freed (dropping them took 9% of a small compile).
    std::mem::forget(sessions);
    result
}

/// `check_inferred`, with its two sessions handed back to be dropped by the caller: a batch
/// compile (`rmt -Xrmt-batch`) checks many modules in one process and frees each one's sessions.
pub fn check_inferred_keeping<'a>(
    module: &'a crate::SourceModule<'a>,
    classpath: &'a crate::Classpath,
) -> Result<CheckedSessions<'a>, String> {
    let first = Session::new(module, classpath);
    check_module(&first)?;
    let session = Session::new(module, classpath);
    let (types, params, declared) = first.inferred_types();
    session.preset_inferred(types, params, declared);
    let result = check_module(&session);
    Ok((result, [first, session]))
}

/// The result of the second check of `check_inferred_keeping`, and the two sessions it used.
pub type CheckedSessions<'a> = (Result<ModuleCheck<'a>, String>, [Session<'a>; 2]);

pub fn check_module<'a>(session: &Session<'a>) -> Result<ModuleCheck<'a>, String> {
    let mut result = ModuleCheck {
        local_classes: session
            .module
            .local_simple_names
            .keys()
            .map(|id| id.internal_name())
            .collect(),
        lambda_local_outers: session
            .module
            .lambda_scopes
            .iter()
            .map(|(id, scope)| {
                (
                    id.internal_name(),
                    (scope.owner.internal_name(), scope.method.clone()),
                )
            })
            .collect(),
        type_aliases: Vec::new(),
        local_delegates: Vec::new(),
        errors: Vec::new(),
        classes: Vec::new(),
        bodies: Vec::new(),
        functions: Vec::new(),
        properties: Vec::new(),
        type_params: Vec::new(),
        class_type_params: HashMap::new(),
    };
    for file in 0..session.module.files.len() {
        let mut checker = Checker::new(
            session,
            file,
            TypeContext {
                file,
                ..TypeContext::default()
            },
        );
        let (bodies, functions) = checker.check_file()?;
        let package = session.module.files[file].package();
        let mut aliases = Vec::new();
        for declaration in &session.module.files[file].file.declarations {
            if let Declaration::TypeAlias(alias) = declaration
                && let Some(expanded) = session.typealias_expansion(&package, &alias.name)?
            {
                // A problem with the annotation is reported when the back end needs it.
                let deprecated = crate::deprecation::deprecated(&alias.modifiers);
                let params = session.typealias_params(&package, &alias.name)?;
                aliases.push(TypeAliasEntry {
                    name: alias.name.clone(),
                    expanded,
                    line: alias.line,
                    deprecated,
                    params,
                    visibility: if alias.modifiers.has("private") {
                        crate::symbols::Visibility::Private
                    } else if alias.modifiers.has("internal") {
                        crate::symbols::Visibility::Internal
                    } else {
                        crate::symbols::Visibility::Public
                    },
                });
            }
        }
        result.type_aliases.push(aliases);
        result
            .local_delegates
            .push(std::mem::take(&mut checker.local_delegates));
        result.classes.push(std::mem::take(&mut checker.classes));
        result.errors.push(checker.errors);
        result.bodies.push(bodies);
        result.functions.push(functions);
        result
            .properties
            .push(std::mem::take(&mut checker.properties));
    }
    result.type_params = session.type_params_table();
    result.class_type_params = session.loaded_class_type_params();
    Ok(result)
}

impl<'s, 'a> Checker<'s, 'a> {
    pub fn new(session: &'s Session<'a>, file: usize, context: TypeContext) -> Self {
        let tower = IMPORT_KINDS
            .iter()
            .map(|kind| TowerElement::Importing(*kind))
            .collect();
        Checker {
            session,
            file,
            classes: Vec::new(),
            properties: Vec::new(),
            last_initializer: None,
            last_getter: None,
            last_getter_field: None,
            last_setter: None,
            last_delegate: None,
            last_delegate_accessors: None,
            enclosing: None,
            property_scope: None,
            keep_constructor_properties: false,
            in_anonymous_members: false,
            last_function_key: 0,
            anonymous_count: HashMap::new(),
            checked_lambda_numbers: HashMap::new(),
            lambda_numbers_by_ast: HashMap::new(),
            callable_numbers_by_ast: HashMap::new(),
            infix_arguments: HashMap::new(),
            lambda_ordinals: HashMap::new(),
            array_init_lambda: false,
            lambda_depth: 0,
            lambda_id: 0,
            lambda_ids: 0,
            lambda_local_base: 0,
            branch_depth: 0,
            name_path: Vec::new(),
            member_scope: None,
            numbering_in_lambda: 0,
            lambda_body_ordinals: Vec::new(),
            delegated_getters: HashMap::new(),
            delegated_setters: HashMap::new(),
            local_delegates: Vec::new(),
            member_local_delegates: Vec::new(),
            class_user_delegates: 0,
            delegate_pending: None,
            local_captures: HashMap::new(),
            local_class_captures: HashMap::new(),
            local_classes_in_progress: Vec::new(),
            local_class_self_calls: std::collections::HashSet::new(),
            local_bodies: 0,
            context,
            locals: Vec::new(),
            keep_safe_access: false,
            scopes: Vec::new(),
            tower,
            flow: vec![HashMap::new()],
            targets: Vec::new(),
            loops: Vec::new(),
            loop_flows: std::cell::RefCell::new(Vec::new()),
            next_key: 1,
            errors: Vec::new(),
            lambda_keys: Vec::new(),
            lambda_mismatch: false,
            lambda_result_bound: None,
            lambda_callee: None,
            yield_types: Vec::new(),
            builder_type_arg: None,
            lambda_platform_sam: false,
            unconstrained: std::collections::HashSet::new(),
            argument_call: false,
            integer_calls: std::collections::HashSet::new(),
            generic_constructor_calls: std::collections::HashSet::new(),
            call_sites: 0,
            depth: 0,
        }
    }

    /// The number of the file's `$$delegatedProperties` entries declared before the current declaration, in source
    /// order: the top-level `Delegates` and user-class delegates (`lazy` has none) and the local user delegates,
    /// checked so far (rows 15u35a1ba, 15r44a1a7a). The next entry takes this index.
    pub fn file_delegate_count_before(&self) -> usize {
        self.properties
            .iter()
            .filter(|property| property.delegate.is_some() && property.delegate_accessors.is_some())
            .count()
            + self
                .local_delegates
                .iter()
                .filter(|local| local.user)
                .count()
    }

    pub fn error(&mut self, line: u32, message: impl Into<String>) {
        self.errors.push(CheckError {
            file: self.file,
            line,
            message: message.into(),
        });
    }

    pub fn key(&mut self) -> u32 {
        let key = self.next_key;
        self.next_key += 1;
        key
    }

    /// Enters a lambda body with a new id: returns the id of the lambda that was current, to restore on exit.
    pub fn enter_lambda(&mut self) -> u32 {
        self.lambda_ids += 1;
        std::mem::replace(&mut self.lambda_id, self.lambda_ids)
    }

    pub fn declare_local(&mut self, name: &str, ty: Type, kind: LocalKind, line: u32) -> LocalId {
        let id = self.push_local(name, ty, kind, line);
        if name != "_"
            && let Some(scope) = self.scopes.last_mut()
        {
            scope.values.insert(name.to_owned(), id);
        }
        id
    }

    /// A local that no scope names (a delegate's hidden `name$delegate`), with its id.
    pub fn push_local(&mut self, name: &str, ty: Type, kind: LocalKind, line: u32) -> LocalId {
        let id = LocalId::try_from(self.locals.len()).expect("too many locals");
        self.note_store(id);
        self.locals.push(Local {
            name: name.to_owned(),
            ty,
            kind,
            line,
            shared: false,
            inline_referenced: false,
            known_null: None,
            start_null: false,
            lateinit: false,
        });
        id
    }

    /// The getter of the local delegated property `pending`, a static method of the file facade named
    /// after the enclosing function and the next lambda ordinal (`main$lambda$1`, after the `lazy` lambda
    /// `main$lambda$0`; derived from kotlinc output, row 15u35a). Its parameter is the `Lazy`.
    pub fn delegate_getter(&mut self, pending: &DelegatePending<'a>) -> Rc<FunctionSymbol<'a>> {
        self.delegate_function(pending, false)
    }

    /// The setter of the local delegated `var` `pending` (row 15u35a1): the next lambda ordinal after its getter
    /// (`main$lambda$2` after `main$lambda$1`, derived from kotlinc output, probe `w`). Its parameters are the
    /// delegate and the value (`<set-?>`), and it returns nothing.
    pub fn delegate_setter(&mut self, pending: &DelegatePending<'a>) -> Rc<FunctionSymbol<'a>> {
        self.delegate_function(pending, true)
    }

    fn delegate_function(
        &mut self,
        pending: &DelegatePending<'a>,
        setter: bool,
    ) -> Rc<FunctionSymbol<'a>> {
        let ordinal = self.next_lambda_ordinal();
        let (owner, enclosing) = match &self.enclosing {
            Some(enclosing) => (enclosing.owner.clone(), enclosing.name.clone()),
            None => (Owner::Local(0), String::new()),
        };
        // A member function's getter is a private static method of its class, named after the function
        // (`K.f$lambda$1(Lazy)I` for `class K { fun f() { val n by lazy { 42 } } }`, derived from kotlinc output,
        // probe `p1`). A user or `Map` delegate there reads the class's `$$delegatedProperties` (row 15u35a2b, derived
        // from kotlinc output, probe `memberdeleg15u35a2b`: `K.f$lambda$0(D)I` reads `GETSTATIC K.$$delegatedProperties`).
        let member_lazy = matches!(owner, Owner::Class(_));
        // In a lambda (row 15u35a2c), the getter of a top-level function's `lazy` local is named by the back end: the
        // lambda's inlined body numbers it after its own lambdas (`main$lambda$0$1`, after the `lazy` lambda
        // `main$lambda$0$0`), which only the back end knows. The back end refuses a non-inline lambda's getter.
        let in_lambda = self.lambda_depth > 0;
        let lambda_getter = in_lambda
            && !setter
            && matches!(owner, Owner::Package { .. })
            && pending.user.is_none()
            && pending.map.is_none();
        let supported = self.property_scope.is_none()
            && if in_lambda {
                lambda_getter
            } else {
                (matches!(owner, Owner::Package { .. }) || member_lazy) && ordinal.is_some()
            };
        if !supported {
            self.error(
                pending.line,
                format!(
                    "a local delegated property `{}` outside a top-level function is not lowered yet (row 15u35a2)",
                    pending.name
                ),
            );
        }
        let delegate_ty = self.locals[pending.delegate as usize].ty.clone();
        let parameter = |name: String, ty: Type| crate::symbols::ValueParam {
            name,
            ty,
            vararg_element: None,
            has_default: false,
            crossinline: false,
            noinline: false,
        };
        let mut params = vec![parameter(
            format!("${}$delegate", pending.name),
            delegate_ty,
        )];
        // The setter takes the value after the delegate, named `<set-?>` as kotlinc names a setter's parameter.
        if setter {
            params.push(parameter("<set-?>".to_owned(), pending.value.clone()));
        }
        // The placeholder of a lambda's getter: the back end writes its name, and a call of it is named by it
        // (`Module::method_name_of`). Derived from kotlinc output, probe `lambdalazy15u35a2c`.
        let placeholder = in_lambda.then(|| {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            format!(
                "{enclosing}$lambda$delegate${}",
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            )
        });
        Rc::new(FunctionSymbol {
            name: placeholder
                .clone()
                .unwrap_or_else(|| format!("{enclosing}$lambda${}", ordinal.unwrap_or(0))),
            jvm_name: placeholder,
            owner,
            type_params: Vec::new(),
            receiver: None,
            params,
            return_type: if setter {
                Type::unit()
            } else {
                pending.value.clone()
            },
            visibility: crate::symbols::Visibility::Private,
            modality: crate::symbols::Modality::Final,
            flags: crate::symbols::FunctionFlags {
                return_value_status: 0,
                is_static: true,
                ..crate::symbols::FunctionFlags::default()
            },
            jvm_descriptor: None,
            origin: Origin::Source { file: self.file },
            declaration: None,
            contract: Default::default(),
        })
    }

    /// The type of a written type in the current context; unresolved names are errors.
    pub fn written_type(&mut self, ty: &ast::TypeRef) -> Type {
        let before = self.session.diagnostics.borrow().len();
        // The local classes in scope name types too (`is Tick`, `val t: Tick`): the resolver reads the
        // last class of the context first, so the innermost local class wins over a same-named class.
        let saved_context = self.context.clone();
        for scope in &self.scopes {
            self.context.classes.extend(scope.classes.values().cloned());
        }
        let result = match self.session.type_of(ty, &self.context) {
            Ok(ty) => ty,
            Err(error) => {
                self.error(type_line(ty), error);
                Type::Error
            }
        };
        self.context = saved_context;
        let new: Vec<_> = self.session.diagnostics.borrow()[before..].to_vec();
        for diagnostic in new {
            self.error(diagnostic.line, diagnostic.message);
        }
        result
    }

    // ---- files and classes ----

    /// The typealias named by each declared parameter type and by the return type of a function,
    /// when the written type is a plain name of an alias of this file's package.
    fn declared_aliases(
        &self,
        function: &FunctionDeclaration,
        symbol: &FunctionSymbol<'a>,
    ) -> (Vec<Option<AliasUse>>, Option<AliasUse>) {
        let package = self.session.module.files[self.file].package();
        let context = TypeContext {
            file: self.file,
            params: function
                .type_parameters
                .iter()
                .zip(&symbol.type_params)
                .map(|(parameter, id)| (parameter.name.clone(), *id))
                .collect(),
            ..TypeContext::default()
        };
        let alias_of = |ty: Option<&TypeRef>| -> Option<AliasUse> {
            let TypeRef::Named {
                parts,
                nullable: false,
                ..
            } = ty?
            else {
                return None;
            };
            let [part] = parts.as_slice() else {
                return None;
            };
            let (file, _) = self
                .session
                .module
                .typealias_declarations
                .get(&(package.clone(), part.name.clone()))?;
            let args = part
                .arguments
                .iter()
                .map(|argument| match argument {
                    TypeArgument::Star => Some(TypeArg::Star),
                    TypeArgument::Type { variance, ty } => {
                        let variance = match variance.as_deref() {
                            None => Variance::Invariant,
                            Some("out") => Variance::Out,
                            Some("in") => Variance::In,
                            Some(_) => return None,
                        };
                        self.session
                            .type_of(ty, &context)
                            .ok()
                            .filter(|ty| !has_error(ty))
                            .map(|ty| TypeArg::Type(variance, ty))
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            let class_name = if package.is_empty() {
                part.name.clone()
            } else {
                format!("{}/{}", package.replace('.', "/"), part.name)
            };
            Some(AliasUse {
                name: part.name.clone(),
                class_name,
                cross_file: *file != self.file,
                args,
            })
        };
        (
            function
                .parameters
                .iter()
                .map(|parameter| alias_of(parameter.ty.as_ref()))
                .collect(),
            alias_of(function.return_type.as_ref()),
        )
    }

    fn check_file(&mut self) -> Result<(usize, Vec<CheckedFunction<'a>>), String> {
        let source = &self.session.module.files[self.file];
        let package = source.package();
        let scope = self.session.package(&package)?;
        let mut bodies = 0;
        let mut functions = Vec::new();
        for declaration in &source.file.declarations {
            match declaration {
                Declaration::Function(function) => {
                    let symbol = scope
                        .functions
                        .values()
                        .flatten()
                        .find(|f| {
                            f.declaration
                                .is_some_and(|d| std::ptr::eq(d, function.as_ref()))
                        })
                        .cloned();
                    if let Some(symbol) = symbol {
                        bodies += 1;
                        let (body, _) = self.check_function(&symbol)?;
                        let (parameter_aliases, return_alias) =
                            self.declared_aliases(function, &symbol);
                        functions.push(CheckedFunction {
                            symbol,
                            order: 0,
                            body,
                            parameter_aliases,
                            return_alias,
                        });
                    }
                }
                Declaration::Property(property) => {
                    let symbol = scope
                        .properties
                        .values()
                        .flatten()
                        .find(|p| {
                            p.declaration
                                .is_some_and(|d| std::ptr::eq(d, property.as_ref()))
                        })
                        .cloned();
                    if let Some(symbol) = symbol {
                        bodies += 1;
                        let owner = self.top_level_jvm_field_owner();
                        self.check_jvm_fields(owner, std::slice::from_ref(&symbol))?;
                        // A top-level property's initializer is scoped by the file facade and the property, as its
                        // objects and lambdas are named (`MainKt$lam$1$1`); derived from kotlinc output (probe `p11`).
                        let saved_prop = self.property_scope.replace({
                            let file = &self.session.module.files[self.file];
                            (
                                ClassId::new(file.package(), file.facade_simple_name()),
                                symbol.name.clone(),
                            )
                        });
                        let checked = self.check_property(&symbol);
                        self.property_scope = saved_prop;
                        checked?;
                        let initializer = self.last_initializer.take();
                        let getter = self.last_getter.take();
                        let getter_field = self.last_getter_field.take();
                        let delegate = self.last_delegate.take();
                        let locals = self.locals.clone();
                        let delegate_accessors = self.last_delegate_accessors.take();
                        // A `Delegates` property's index in the file's `$$delegatedProperties`: the earlier `Delegates`
                        // properties and the earlier local user delegates, in source order (row 15u35a1ba; derived from
                        // kotlinc output, probes `pa`, `pb`).
                        let delegate_index = self.file_delegate_count_before();
                        self.properties.push(CheckedProperty {
                            symbol,
                            line: property.line,
                            // A top-level property has no `init` blocks to order it against.
                            order: 0,
                            initializer,
                            getter,
                            getter_field,
                            delegate,
                            delegate_accessors,
                            delegate_index,
                            setter: self.last_setter.take(),
                            locals,
                        });
                    }
                }
                Declaration::Class(class) => {
                    let id = ClassId::new(package.clone(), class_name(class));
                    bodies += self.check_class(&id)?;
                }
                Declaration::TypeAlias(_) => {}
            }
        }
        Ok((bodies + self.local_bodies, functions))
    }

    /// Checks a local class at its declaration, in the body of its function: its members read the
    /// function's locals (captures), so the class is checked with them in scope (row 15u37d3).
    pub fn check_local_class(&mut self, id: &ClassId) -> Result<usize, String> {
        self.local_classes_in_progress.push(id.clone());
        let errors = self.errors.len();
        let result = self.check_class(id);
        // The initializers and the superclass call of a local class do not see the function's locals yet
        // (their captures are not lowered, row 15u37d3a): an error there names that row.
        for error in &mut self.errors[errors..] {
            error
                .message
                .push_str(" (in a local class of a function, row 15u37d3a)");
        }
        self.local_classes_in_progress.pop();
        result
    }

    /// The values a constructor call of a local class takes from its function: its captured locals, as
    /// reads of the function's locals (row 15u37d3). A call in the class's own body, or in a lambda or
    /// another class, is not lowered yet when the class captures a local.
    pub fn local_class_captured(
        &mut self,
        owner: &Owner,
        line: u32,
    ) -> Result<Vec<Expr<'a>>, String> {
        let Owner::Class(id) = owner else {
            return Ok(Vec::new());
        };
        if self.local_classes_in_progress.contains(id) {
            self.local_class_self_calls.insert(id.clone());
            return Ok(Vec::new());
        }
        let Some(known) = self.local_class_captures.get(id) else {
            return Ok(Vec::new());
        };
        if known.captures.is_empty() {
            return Ok(Vec::new());
        }
        let same_function = match (&self.enclosing, &known.function) {
            (Some(current), Some(declared)) => Rc::ptr_eq(current, declared),
            _ => false,
        };
        // Constructed in the function's body or in a lambda of it (an inline `map { Square(it) }` is copied into the
        // body; a non-inline lambda takes the locals as its captures, since the call reads them), not in a member of
        // an anonymous object (row 15u37d3b). A class with a superclass's captures is not constructed in the body
        // directly: kotlinc orders its constructor's parameters by the call's place, which is not lowered (row 15h258b).
        if !same_function {
            return Err(format!(
                "{}: a local class that captures a local is constructed only in the body of its function or of a lambda of it, not in a class (row 15u37d3b)",
                id.internal_name()
            ));
        }
        if known.super_captured && self.lambda_id == 0 {
            return Err(format!(
                "{}: a local class whose superclass captures a local, constructed in the function's body, is not lowered yet (row 15h258b1)",
                id.internal_name()
            ));
        }
        let captures = known.captures.clone();
        captures
            .iter()
            .map(|capture| match capture {
                Capture::Local { id, ty, .. } => Ok(Expr::GetLocal {
                    id: *id,
                    ty: ty.clone(),
                    line,
                }),
                _ => Err(format!(
                    "{}: a local class that captures a `this` is not lowered yet (row 15u37d3b)",
                    id.internal_name()
                )),
            })
            .collect()
    }

    /// The tower elements a class adds for its members, outermost first: the statics and
    /// companions of its superclasses, its companion, its static scope, and `this`.
    fn class_elements(
        &mut self,
        class: &ClassSymbol<'a>,
        with_this: bool,
    ) -> Result<Vec<TowerElement>, String> {
        let mut elements = Vec::new();
        // Superclasses (not interfaces), the nearest first, then reversed.
        let mut supers = Vec::new();
        let mut current = class.supertypes.clone();
        let mut guard = 0;
        while guard < 32 {
            guard += 1;
            let mut next = None;
            for supertype in &current {
                let Some(id) = supertype.class_id() else {
                    continue;
                };
                let Some(symbol) = self.session.class(id)? else {
                    continue;
                };
                if symbol.kind != ClassKind::Interface {
                    next = Some(symbol);
                    break;
                }
            }
            let Some(symbol) = next else {
                break;
            };
            supers.push(Rc::clone(&symbol));
            current = symbol.supertypes.clone();
        }
        for symbol in supers.iter().rev() {
            elements.push(TowerElement::Static(symbol.id.clone()));
            if let Some(companion) = &symbol.companion {
                elements.push(TowerElement::Receiver(Receiver {
                    ty: Type::simple(companion.clone()),
                    value: ReceiverValue::Object(companion.clone()),
                    label: None,
                }));
            }
        }
        if let Some(companion) = &class.companion {
            elements.push(TowerElement::Receiver(Receiver {
                ty: Type::simple(companion.clone()),
                value: ReceiverValue::Object(companion.clone()),
                label: None,
            }));
        }
        elements.push(TowerElement::Static(class.id.clone()));
        if with_this {
            let ty = Type::class(
                class.id.clone(),
                class
                    .type_params
                    .iter()
                    .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                    .collect(),
            );
            let value = if matches!(class.kind, ClassKind::Object | ClassKind::Companion) {
                ReceiverValue::Object(class.id.clone())
            } else {
                ReceiverValue::This(ThisTarget::Class(class.id.clone()))
            };
            elements.push(TowerElement::Receiver(Receiver {
                ty,
                value,
                label: Some(class.id.short_name().to_owned()),
            }));
        }
        Ok(elements)
    }

    /// The class's annotations in source order (`ClassAnnotation`). An annotation that does not resolve, or
    /// is a library class other than `ExposedCopyVisibility` and `DslMarker`, is not listed. A source annotation
    /// class is listed by its retention: `RUNTIME` (the default) visible, `BINARY` invisible, `SOURCE` not at all
    /// (derived from kotlinc output, probes `pd2`, `o1`; fixtures `annot15h254c`, `annot15h254c2b`). The
    /// standard library's `ExposedCopyVisibility` is `BINARY` (`// Kotlin: libraries/stdlib/src/kotlin/annotations/
    /// ExposedCopyVisibility.kt`, `@Retention(BINARY)`); `DslMarker` is `BINARY` by kotlinc output (probe `pd1`).
    fn class_annotations(
        &self,
        modifiers: &kt_parse::ast::Modifiers,
    ) -> Result<Vec<crate::meta_annotation::ClassAnnotation>, String> {
        use crate::meta_annotation::{ClassAnnotation, declared_retention, kotlin_meta};
        let mut list = Vec::new();
        for annotation in &modifiers.annotations {
            if let Some(meta) = kotlin_meta(annotation)? {
                list.push(ClassAnnotation::Meta(meta));
                continue;
            }
            if annotation.target.is_some() || !annotation.arguments.is_empty() {
                continue;
            }
            match annotation.simple_name() {
                Some("ExposedCopyVisibility") => {
                    list.push(ClassAnnotation::Binary(
                        "kotlin/ExposedCopyVisibility".to_owned(),
                    ));
                    continue;
                }
                Some("DslMarker") => {
                    list.push(ClassAnnotation::Binary("kotlin/DslMarker".to_owned()));
                    continue;
                }
                _ => {}
            }
            let Ok(Type::Class { id, .. }) = self.session.type_of(&annotation.ty, &self.context)
            else {
                continue;
            };
            let Some(source) = self.session.module.classes.get(&id) else {
                continue;
            };
            let declared = &source.declaration.modifiers;
            if !declared.has("annotation") {
                continue;
            }
            match declared_retention(declared)?.as_str() {
                "SOURCE" => {}
                "BINARY" => list.push(ClassAnnotation::Binary(id.internal_name())),
                _ => list.push(ClassAnnotation::Runtime(id.internal_name())),
            }
        }
        Ok(list)
    }

    fn check_class(&mut self, id: &ClassId) -> Result<usize, String> {
        let Some(class) = self.session.class(id)? else {
            return Ok(0);
        };
        self.check_class_jvm_fields(id, &class)?;
        let declaration: &'a ClassDeclaration = self.session.module.classes[id].declaration;
        let class_annotations = self.class_annotations(&declaration.modifiers)?;
        let saved_tower = self.tower.clone();
        let saved_context = self.context.clone();
        let saved_member_delegates = std::mem::take(&mut self.member_local_delegates);
        let saved_user_delegates = std::mem::take(&mut self.class_user_delegates);
        self.context = self.session.class_context(id)?;
        let mut bodies = 0;
        let mut secondary_index = 0;
        let mut secondary = Vec::new();
        let mut checked_functions = Vec::new();
        let mut property_initializers = Vec::new();
        let mut init_blocks = Vec::new();
        // The supertype list's constructor arguments and delegates see the class's header scope
        // with the primary constructor's parameters.
        let elements = self.class_elements(&class, false)?;
        self.tower.extend(elements);
        let mut super_call = None;
        let mut constructor_defaults = Vec::new();
        let mut super_locals = Vec::new();
        let mut delegates = Vec::new();
        let mut entry_calls: Vec<Option<Expr<'a>>> = Vec::new();
        let mut entry_locals: Vec<Local> = Vec::new();
        self.with_constructor_parameters_for(&class, declaration, false, true, |checker| {
            if let (Some(primary), Some(constructor)) =
                (&declaration.primary_constructor, class.constructors.first())
            {
                for (parameter, value) in primary.parameters.iter().zip(&constructor.params) {
                    constructor_defaults.push(match &parameter.default {
                        Some(default) => Some(checker.expr(default, Some(&value.ty))?),
                        None => None,
                    });
                }
                // The locals that the defaults declare (a lambda's `it`) are in the table too.
                super_locals = checker.locals.clone();
            }
            for (supertype, ty) in declaration.supertypes.iter().zip(&class.supertypes) {
                if let Some(arguments) = &supertype.arguments {
                    super_call = checker.check_super_call(ty, arguments, supertype.line)?;
                    // The table of the locals that the arguments declare (a lambda's `it`).
                    super_locals = checker.locals.clone();
                }
                if let Some(delegate) = &supertype.delegate {
                    let expr = checker.expr(delegate, Some(ty))?;
                    super_locals = checker.locals.clone();
                    let members = lookup::delegable_members(checker.session, ty)?;
                    delegates.push(CheckedDelegate {
                        interface: ty.clone(),
                        expr,
                        line: supertype.line,
                        members,
                    });
                }
            }
            if let Some(body) = &declaration.body {
                for entry in &body.enum_entries {
                    entry_calls.push(match &entry.arguments {
                        Some(arguments) => {
                            let class_type = Type::simple(id.clone());
                            checker.check_super_call(&class_type, arguments, entry.line)?
                        }
                        None => None,
                    });
                }
                entry_locals = checker.locals.clone();
            }
            Ok(())
        })?;
        self.tower = saved_tower.clone();
        let elements = self.class_elements(&class, true)?;
        self.tower.extend(elements);
        if let Some(body) = &declaration.body {
            // Property initializers and `init` blocks see the primary constructor's parameters.
            for (order, member) in body.members.iter().enumerate() {
                match member {
                    Member::Declaration(Declaration::Function(function)) => {
                        if let Some(symbol) = class
                            .functions
                            .iter()
                            .find(|f| {
                                f.declaration
                                    .is_some_and(|d| std::ptr::eq(d, function.as_ref()))
                            })
                            .cloned()
                        {
                            bodies += 1;
                            let (body, _) = self.check_function(&symbol)?;
                            let (parameter_aliases, return_alias) =
                                self.declared_aliases(function, &symbol);
                            checked_functions.push(CheckedFunction {
                                symbol,
                                order: order as u32,
                                body,
                                parameter_aliases,
                                return_alias,
                            });
                        }
                    }
                    Member::Declaration(Declaration::Property(property)) => {
                        if let Some(symbol) = class
                            .properties
                            .iter()
                            .find(|p| {
                                p.declaration
                                    .is_some_and(|d| std::ptr::eq(d, property.as_ref()))
                            })
                            .cloned()
                        {
                            bodies += 1;
                            let line = property.line;
                            self.with_constructor_parameters(
                                &class,
                                declaration,
                                true,
                                |checker| {
                                    checker.property_scope = match &symbol.owner {
                                        Owner::Class(id) => Some((id.clone(), symbol.name.clone())),
                                        _ => None,
                                    };
                                    let delegate_index = checker.class_user_delegates;
                                    let checked = checker.check_property(&symbol);
                                    checker.property_scope = None;
                                    checked?;
                                    let initializer = checker.last_initializer.take();
                                    let getter = checker.last_getter.take();
                                    let getter_field = checker.last_getter_field.take();
                                    let delegate = checker.last_delegate.take();
                                    let locals = checker.locals.clone();
                                    let delegate_accessors = checker.last_delegate_accessors.take();
                                    if delegate_accessors.is_some() {
                                        checker.class_user_delegates += 1;
                                    }
                                    property_initializers.push(CheckedProperty {
                                        symbol,
                                        line,
                                        order: order as u32,
                                        initializer,
                                        getter,
                                        getter_field,
                                        delegate,
                                        setter: checker.last_setter.take(),
                                        locals,
                                        delegate_accessors,
                                        delegate_index,
                                    });
                                    Ok(())
                                },
                            )?;
                        }
                    }
                    Member::Initializer(block) => {
                        bodies += 1;
                        // Derived from kotlinc output, probe p1 of row 15u39e10i10: the value class's `init` reads
                        // the constructor's parameter (a copy in `constructor-impl`), not `this.raw`.
                        self.keep_constructor_properties = class.is_value;
                        let body = self.with_constructor_parameters(
                            &class,
                            declaration,
                            false,
                            |checker| checker.check_initializer(block),
                        )?;
                        init_blocks.push((order as u32, block.line, body));
                    }
                    Member::SecondaryConstructor(constructor) => {
                        bodies += 1;
                        let offset = usize::from(declaration.primary_constructor.is_some());
                        let checked = self.check_secondary_constructor(
                            &class,
                            constructor,
                            offset + secondary_index,
                        )?;
                        secondary.push(CheckedConstructor {
                            order: order as u32,
                            ..checked
                        });
                        secondary_index += 1;
                    }
                    Member::Declaration(Declaration::Class(nested)) => {
                        let nested_id = id.nested(class_name(nested));
                        // A nested class that is not inner does not see the outer `this`.
                        let tower = self.tower.clone();
                        // A nested class that is not inner does not see the outer `this`, except
                        // that of an object (`newTowerDataContextForStaticNestedClasses`).
                        let singleton =
                            matches!(class.kind, ClassKind::Object | ClassKind::Companion);
                        if !nested.modifiers.has("inner") && !singleton {
                            self.tower = saved_tower.clone();
                            let outer = self.class_elements(&class, false)?;
                            self.tower.extend(outer);
                        }
                        bodies += self.check_class(&nested_id)?;
                        self.tower = tower;
                    }
                    Member::Declaration(Declaration::TypeAlias(_)) => {}
                }
            }
            for entry in &body.enum_entries {
                if let Some(entry_body) = &entry.body {
                    // An entry's class is named after the enum and the entry, as kotlinc names it (`Op$PLUS`).
                    let entry_id = ClassId::new(
                        id.package.clone(),
                        format!("{}${}", id.relative, entry.name),
                    );
                    bodies += self
                        .check_anonymous_members(
                            entry_id,
                            entry_body,
                            vec![Type::simple(id.clone())],
                            None,
                            Vec::new(),
                            Vec::new(),
                            entry.line,
                        )?
                        .1;
                }
            }
        }
        self.tower = saved_tower;
        self.context = saved_context;
        // A local class's captures: the function's locals that its members read (row 15u37d3).
        // A local superclass's captures are passed by the superclass call, so the class takes them too, after its
        // own (row 15h258b, derived from kotlinc output: probes `p3`, `p4`, `q1`, `r2`, `p5`).
        let super_captures: Vec<Capture> = class
            .supertypes
            .iter()
            .filter_map(|supertype| supertype.class_id())
            .filter_map(|super_id| self.local_class_captures.get(super_id))
            .flat_map(|known| known.captures.clone())
            .collect();
        let captures = if self.session.module.local_simple_names.contains_key(id) {
            self.local_class_captures_of(id, &checked_functions, super_captures)?
        } else {
            Vec::new()
        };
        let overrides = self.overrides(&class)?;
        let property_overrides = self.property_overrides(&class)?;
        let collection_stubs = lookup::collection_stubs(self.session, &class)?;
        let java_special_members = lookup::java_collection_special_members(self.session, &class)?;
        let abstract_list_members = lookup::abstract_list_members(self.session, &class)?;
        let local_delegates =
            std::mem::replace(&mut self.member_local_delegates, saved_member_delegates);
        self.class_user_delegates = saved_user_delegates;
        self.classes.push(CheckedClass {
            symbol: class,
            local_delegates,
            collection_stubs,
            java_special_members,
            abstract_list_members,
            overrides,
            property_overrides,
            property_owner: None,
            line: declaration.line,
            entry_line: declaration
                .body
                .as_ref()
                .and_then(|body| body.enum_entries.first())
                .map_or(declaration.line, |entry| entry.line),
            entry_lines: declaration.body.as_ref().map_or_else(Vec::new, |body| {
                body.enum_entries.iter().map(|entry| entry.line).collect()
            }),
            start_line: declaration
                .modifiers
                .annotations
                .first()
                .map_or(declaration.line, |annotation| annotation.line),
            constructor_end_line: declaration
                .primary_constructor
                .as_ref()
                .map_or(declaration.line, |primary| primary.end_line),
            constructor_line: declaration
                .primary_constructor
                .as_ref()
                .map_or(declaration.line, |primary| primary.line),
            deprecated: crate::deprecation::deprecated(&declaration.modifiers),
            binary_annotations: class_annotations
                .iter()
                .filter_map(|annotation| match annotation {
                    crate::meta_annotation::ClassAnnotation::Binary(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            runtime_annotations: class_annotations
                .iter()
                .filter_map(|annotation| match annotation {
                    crate::meta_annotation::ClassAnnotation::Runtime(name) => Some(name.clone()),
                    _ => None,
                })
                .collect(),
            class_annotations,
            enclosing: if self.session.module.local_simple_names.contains_key(id) {
                self.enclosing.clone()
            } else {
                None
            },
            super_call,
            delegates,
            super_locals,
            super_captures: Vec::new(),
            super_params: Vec::new(),
            functions: checked_functions,
            captures,
            constructor_defaults,
            property_initializers,
            init_blocks,
            secondary,
            entry_calls,
            entry_locals,
        });
        Ok(bodies)
    }

    /// The captures of a local class, from its member functions: the function's locals they read, in
    /// the order they are first read, each with a field (`(capture, needs_field)`). A `var` (a `Ref`
    /// cell) and a `this` are not lowered yet (rows 15u37d3b, 15u37d3c). The initializers do not see
    /// the function's locals (`with_constructor_parameters`), so they capture nothing.
    fn local_class_captures_of(
        &mut self,
        id: &ClassId,
        functions: &[CheckedFunction<'a>],
        super_captures: Vec<Capture>,
    ) -> Result<Vec<(Capture, bool)>, String> {
        let bodies: Vec<&Body<'a>> = functions.iter().map(|f| &f.body).collect();
        let captures = Captures::of_members(
            &self.locals,
            id.clone(),
            &bodies,
            0,
            &[],
            &self.local_captures,
        );
        refuse_shared_member_writes(
            &bodies,
            &captures,
            self.session.classpath,
            &|function, index| self.copies_crossinline(function, index),
        )?;
        for capture in &captures {
            match capture {
                Capture::Local {
                    id: local, shared, ..
                } => {
                    let var = self
                        .locals
                        .get(*local as usize)
                        .is_some_and(|l| l.kind == LocalKind::Var);
                    // A `var` is a `Ref` cell that the class takes (row 15u37d3c, probe `p3`); the body marks it shared.
                    let _ = (shared, var);
                }
                _ => {
                    return Err(format!(
                        "{}: a local class that captures a `this` or a receiver is not lowered yet (row 15u37d3b)",
                        id.internal_name()
                    ));
                }
            }
        }
        if !captures.is_empty() && self.local_class_self_calls.contains(id) {
            return Err(format!(
                "{}: a local class that captures a local is constructed in its own body, not lowered yet (row 15u37d3b)",
                id.internal_name()
            ));
        }
        // The superclass's captures that the members do not read are taken without a field (kotlinc's constructor
        // parameters `$base` only for `f`, probe `p5`: `(bumps, base, m)` with no `$base` field).
        let has_super_captures = !super_captures.is_empty();
        let own_count = captures.len();
        let mut all = captures;
        for capture in super_captures {
            let Capture::Local { id: local, .. } = &capture else {
                return Err(format!(
                    "{}: a local class whose superclass captures a `this` is not lowered yet (row 15h258b)",
                    id.internal_name()
                ));
            };
            let local = *local;
            if !all
                .iter()
                .any(|known| matches!(known, Capture::Local { id: other, .. } if *other == local))
            {
                all.push(capture);
            }
        }
        // Constructed in the body, kotlinc puts the superclass's captures first (probes `p3`, `p14`), so the call
        // site decides the order: a class with them is refused in the body (`local_class_captured`).
        let super_captured = has_super_captures;
        self.local_class_captures.insert(
            id.clone(),
            LocalClassCaptures {
                captures: all.clone(),
                function: self.enclosing.clone(),
                lambda_id: self.lambda_id,
                super_captured,
            },
        );
        // A superclass's capture that the members do not read is a constructor parameter with no field (probe `q3`:
        // `Square(Ref, int, int)` passes `base` to `Shape.<init>` and stores nothing for it).
        Ok(all
            .into_iter()
            .enumerate()
            .map(|(index, capture)| (capture, index < own_count))
            .collect())
    }

    /// Runs `f` with the primary constructor's parameters in a local scope.
    fn with_constructor_parameters<R>(
        &mut self,
        class: &ClassSymbol<'a>,
        declaration: &'a ClassDeclaration,
        hidden_in_lambdas: bool,
        f: impl FnOnce(&mut Self) -> Result<R, String>,
    ) -> Result<R, String> {
        self.with_constructor_parameters_for(class, declaration, hidden_in_lambdas, false, f)
    }

    /// Runs `f` with the primary constructor's parameters in a local scope; `arguments` is the
    /// supertype list and the defaults, where every parameter is the parameter.
    fn with_constructor_parameters_for<R>(
        &mut self,
        class: &ClassSymbol<'a>,
        declaration: &'a ClassDeclaration,
        hidden_in_lambdas: bool,
        arguments: bool,
        f: impl FnOnce(&mut Self) -> Result<R, String>,
    ) -> Result<R, String> {
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_scopes = std::mem::take(&mut self.scopes);
        let keep_properties = std::mem::take(&mut self.keep_constructor_properties);
        // Only a parameter that is also a property of the class (`val`, `var`) is hidden in the
        // lambdas and objects of an initializer, which read the property instead; a plain
        // parameter stays visible and is captured (derived from kotlinc output: `BiDiLensSpec`'s
        // `object` captures `location`, `LensSpec`'s reads `this.location`).
        self.scopes.push(LocalScope::default());
        self.scopes.push(LocalScope {
            hidden_in_lambdas,
            ..LocalScope::default()
        });
        if let (Some(primary), Some(constructor)) =
            (&declaration.primary_constructor, class.constructors.first())
        {
            for (parameter, value) in primary.parameters.iter().zip(&constructor.params) {
                let id = self.declare_local(
                    &parameter.name,
                    value.ty.clone(),
                    LocalKind::Parameter,
                    parameter.line,
                );
                if hidden_in_lambdas && parameter.property.is_none() {
                    let scopes = self.scopes.len();
                    if let Some(scope) = self.scopes.get_mut(scopes - 1) {
                        scope.values.remove(&parameter.name);
                    }
                    if let Some(scope) = self.scopes.get_mut(scopes - 2) {
                        scope.values.insert(parameter.name.clone(), id);
                    }
                }
                // In an initializer or an `init` block, a parameter that is a property is the
                // property (`init { d }` reads `this.d`, by its getter when it is open).
                if !arguments && !keep_properties && parameter.property.is_some() {
                    let scopes = self.scopes.len();
                    for scope in &mut self.scopes[scopes - 2..] {
                        scope.values.remove(&parameter.name);
                    }
                }
            }
        }
        let result = f(self);
        self.locals = saved_locals;
        self.scopes = saved_scopes;
        result
    }

    /// Checks the arguments of a superclass constructor call and returns the call, which is an
    /// `Expr::New` of the superclass's constructor.
    fn check_super_call(
        &mut self,
        ty: &Type,
        arguments: &'a [ast::Argument],
        line: u32,
    ) -> Result<Option<Expr<'a>>, String> {
        let Some(id) = ty.class_id().cloned() else {
            return Ok(None);
        };
        let Some(class) = self.session.class(&id)? else {
            return Ok(None);
        };
        let constructors = class.constructors.clone();
        Ok(Some(self.resolve_constructor_call(
            &constructors,
            ty,
            arguments,
            None,
            None,
            &[],
            line,
        )?))
    }

    fn check_initializer(&mut self, block: &'a ast::Block) -> Result<Body<'a>, String> {
        let saved_locals = self.locals.clone();
        let key = self.key();
        self.targets.push(ReturnTarget {
            key,
            label: None,
            expected: Some(Type::unit()),
            returned: Vec::new(),
        });
        let expr = self.block(block, None, true)?;
        self.targets.pop();
        let locals = std::mem::replace(&mut self.locals, saved_locals);
        let mut body = Body {
            locals,
            parameters: Vec::new(),
            defaults: Vec::new(),
            body: Some(expr),
            receiver_key: None,
            return_key: None,
        };
        refuse_shared_writes(&mut body, self.session.classpath, &|function, index| {
            self.copies_crossinline(function, index)
        })?;
        Ok(body)
    }

    fn check_secondary_constructor(
        &mut self,
        class: &ClassSymbol<'a>,
        constructor: &'a ast::SecondaryConstructor,
        index: usize,
    ) -> Result<CheckedConstructor<'a>, String> {
        let saved_locals = std::mem::take(&mut self.locals);
        let saved_scopes = std::mem::take(&mut self.scopes);
        // The smart casts of this constructor (`v.x as T` in its delegation or body) are its own:
        // flow facts are keyed by local ids, which restart here, so they must not outlive it
        // (`H`'s `v.x` read `as T` from `G`'s delegation otherwise; derived from kotlinc output,
        // probe 15u40j4a).
        let saved_flow = std::mem::replace(&mut self.flow, vec![HashMap::new()]);
        self.scopes.push(LocalScope::default());
        // Constructors are stored primary first, then the secondary ones in source order.
        let symbol = class.constructors.get(index).cloned().ok_or_else(|| {
            format!(
                "{}: a secondary constructor has no symbol",
                class.id.relative
            )
        })?;
        let mut parameters = Vec::new();
        let mut defaults = Vec::new();
        for (index, parameter) in constructor.parameters.iter().enumerate() {
            let ty = symbol
                .params
                .get(index)
                .map(|p| p.ty.clone())
                .unwrap_or(Type::Error);
            parameters.push(self.declare_local(
                &parameter.name,
                ty.clone(),
                LocalKind::Parameter,
                parameter.line,
            ));
            defaults.push(match &parameter.default {
                Some(default) => Some(self.expr(default, Some(&ty))?),
                None => None,
            });
        }
        let mut delegation = None;
        let mut delegation_end_line = constructor.line;
        if let Some(call) = &constructor.delegation {
            delegation_end_line = call.end_line;
            let target = if call.this {
                Some(Type::simple(class.id.clone()))
            } else {
                class.supertypes.first().cloned()
            };
            if let Some(target) = target {
                let constructors = match target.class_id() {
                    Some(id) => self
                        .session
                        .class(id)?
                        .map(|c| c.constructors.clone())
                        .unwrap_or_default(),
                    None => Vec::new(),
                };
                delegation = Some(self.resolve_constructor_call(
                    &constructors,
                    &target,
                    &call.arguments,
                    None,
                    None,
                    &[],
                    call.line,
                )?);
            }
        }
        let mut body = None;
        if let Some(block) = &constructor.body {
            let key = self.key();
            self.targets.push(ReturnTarget {
                key,
                label: None,
                expected: Some(Type::unit()),
                returned: Vec::new(),
            });
            let checked = self.block(block, None, true)?;
            refuse_shared_writes_expr(&checked, self.session.classpath, &|function, index| {
                self.copies_crossinline(function, index)
            })?;
            body = Some(checked);
            self.targets.pop();
        }
        let locals = std::mem::replace(&mut self.locals, saved_locals);
        self.scopes = saved_scopes;
        self.flow = saved_flow;
        Ok(CheckedConstructor {
            symbol,
            parameters,
            order: 0,
            locals,
            defaults,
            line: constructor.line,
            delegation,
            delegation_end_line,
            body,
        })
    }

    /// The anonymous class of an enum entry's body or an object expression: registered with its
    /// members, then its member bodies are checked with it as `this`.
    #[allow(clippy::too_many_arguments)]
    pub fn check_anonymous_members(
        &mut self,
        id: ClassId,
        body: &'a ast::ClassBody,
        supertypes: Vec<Type>,
        super_call: Option<Expr<'a>>,
        lifted: Vec<(LocalId, Type)>,
        delegates: Vec<CheckedDelegate<'a>>,
        line: u32,
    ) -> Result<(ClassId, usize, Vec<Capture>), String> {
        let property_owner = self.property_scope.as_ref().map(|(class, _)| class.clone());
        let saved_in_anonymous = std::mem::replace(&mut self.in_anonymous_members, true);
        let saved_lambda_depth = std::mem::replace(&mut self.lambda_depth, 0);
        let saved_lambda_id = std::mem::replace(&mut self.lambda_id, 0);
        let saved_branch_depth = std::mem::replace(&mut self.branch_depth, 0);
        // The members of an anonymous object are named from the object (`MainKt$main$a$1$1$f$h$1$1`), not from
        // the local or lambda the object is in (derived from kotlinc output, probe `p6`).
        let saved_name_path = std::mem::take(&mut self.name_path);
        let saved_member_delegates = std::mem::take(&mut self.member_local_delegates);
        let saved_user_delegates = std::mem::take(&mut self.class_user_delegates);
        let owner = Owner::Class(id.clone());
        let origin = Origin::Source { file: self.file };
        let mut functions = Vec::new();
        let mut properties = Vec::new();
        for member in &body.members {
            match member {
                Member::Declaration(Declaration::Function(function)) => {
                    functions.push(Rc::new(self.session.source_function(
                        function,
                        owner.clone(),
                        &self.context,
                        origin,
                    )?));
                }
                Member::Declaration(Declaration::Property(property)) => {
                    properties.push(Rc::new(self.session.source_property(
                        property,
                        owner.clone(),
                        &self.context,
                        origin,
                        ClassKind::Class,
                    )?));
                }
                _ => {}
            }
        }
        let class = self.session.register_class(ClassSymbol {
            id: id.clone(),
            kind: ClassKind::Class,
            modality: crate::symbols::Modality::Final,
            visibility: crate::symbols::Visibility::Local,
            is_data: false,
            is_inner: false,
            is_value: false,
            is_fun_interface: false,
            type_params: Vec::new(),
            type_param_names: Vec::new(),
            type_params_bounded: false,
            supertypes: if supertypes.is_empty() {
                vec![Type::any()]
            } else {
                supertypes
            },
            companion: None,
            nested: Vec::new(),
            enum_entries: Vec::new(),
            enum_entry_bodies: Vec::new(),
            constructors: Vec::new(),
            functions,
            properties,
            origin,
            jvm_name: String::new(),
        });
        let saved_tower = self.tower.clone();
        self.tower.push(TowerElement::Receiver(Receiver {
            ty: Type::simple(id.clone()),
            value: ReceiverValue::This(ThisTarget::Class(id.clone())),
            label: None,
        }));
        let mut bodies = 0;
        let mut checked_functions = Vec::new();
        let mut member_receivers: Vec<u32> = Vec::new();
        let mut property_initializers = Vec::new();
        let mut init_blocks = Vec::new();
        for (order, member) in body.members.iter().enumerate() {
            match member {
                Member::Declaration(Declaration::Function(function)) => {
                    if let Some(symbol) = class
                        .functions
                        .iter()
                        .find(|f| {
                            f.declaration
                                .is_some_and(|d| std::ptr::eq(d, function.as_ref()))
                        })
                        .cloned()
                    {
                        bodies += 1;
                        let saved_member = self.member_scope.replace(symbol.name.clone());
                        let checked = self.check_function(&symbol);
                        self.member_scope = saved_member;
                        let (body, _) = checked?;
                        if symbol.receiver.is_some() {
                            member_receivers.push(self.last_function_key);
                        }
                        checked_functions.push(CheckedFunction {
                            symbol,
                            order: order as u32,
                            body,
                            parameter_aliases: Vec::new(),
                            return_alias: None,
                        });
                    }
                }
                Member::Declaration(Declaration::Property(property)) => {
                    if let Some(symbol) = class
                        .properties
                        .iter()
                        .find(|p| {
                            p.declaration
                                .is_some_and(|d| std::ptr::eq(d, property.as_ref()))
                        })
                        .cloned()
                    {
                        bodies += 1;
                        let line = property.line;
                        let saved_prop = self
                            .property_scope
                            .replace((id.clone(), symbol.name.clone()));
                        let delegate_index = self.class_user_delegates;
                        self.check_jvm_fields(
                            Self::anonymous_jvm_field_owner(),
                            std::slice::from_ref(&symbol),
                        )?;
                        self.check_property(&symbol)?;
                        self.property_scope = saved_prop;
                        let delegate_accessors = self.last_delegate_accessors.take();
                        if delegate_accessors.is_some() {
                            self.class_user_delegates += 1;
                        }
                        property_initializers.push(CheckedProperty {
                            symbol,
                            line,
                            order: order as u32,
                            initializer: self.last_initializer.take(),
                            getter: self.last_getter.take(),
                            getter_field: self.last_getter_field.take(),
                            delegate: self.last_delegate.take(),
                            setter: self.last_setter.take(),
                            locals: self.locals.clone(),
                            delegate_accessors,
                            delegate_index,
                        });
                    }
                }
                Member::Initializer(block) => {
                    bodies += 1;
                    let body = self.check_initializer(block)?;
                    init_blocks.push((order as u32, block.line, body));
                }
                _ => {}
            }
        }
        self.tower = saved_tower;
        // Determine which captures need fields (used by member functions/getters, not just `<init>`)
        // and order both field-captures and constructor-only captures in source declaration order.
        let initializer_bodies: Vec<(u32, Body<'a>)> = property_initializers
            .iter()
            .filter_map(|initialized: &CheckedProperty<'a>| {
                // A delegated property's delegate is read by the constructor as its initializer is (`by lazy { base }`
                // captures `base` as the constructor's parameter, derived from kotlinc output, probe `pa5`).
                initialized
                    .initializer
                    .as_ref()
                    .or(initialized.delegate.as_ref())
                    .map(|initializer| {
                        (
                            initialized.line,
                            Body {
                                locals: Vec::new(),
                                parameters: Vec::new(),
                                defaults: Vec::new(),
                                body: Some(initializer.clone()),
                                receiver_key: None,
                                return_key: None,
                            },
                        )
                    })
            })
            .collect();
        let function_bodies: Vec<&Body<'a>> = checked_functions.iter().map(|f| &f.body).collect();
        // The accessors of the properties are member functions of the object: their captures are the
        // object's too. A getter's backing `field` and a setter's `value` and `field` are its own locals.
        let accessor_bodies: Vec<(u32, Body<'a>)> = property_initializers
            .iter()
            .flat_map(|property: &CheckedProperty<'a>| {
                let getter = property.getter.as_ref().map(|getter| {
                    (
                        property.line,
                        Body {
                            locals: Vec::new(),
                            parameters: property.getter_field.into_iter().collect(),
                            defaults: Vec::new(),
                            body: Some(getter.clone()),
                            receiver_key: None,
                            return_key: None,
                        },
                    )
                });
                let setter = property.setter.as_ref().map(|setter| {
                    (
                        property.line,
                        Body {
                            locals: Vec::new(),
                            parameters: vec![setter.value, setter.field],
                            defaults: Vec::new(),
                            body: Some(setter.body.clone()),
                            receiver_key: None,
                            return_key: None,
                        },
                    )
                });
                getter.into_iter().chain(setter)
            })
            .collect();
        // The accessors are methods too: a value they read is a field of the object.
        let method_bodies: Vec<&Body<'a>> = function_bodies
            .iter()
            .copied()
            .chain(accessor_bodies.iter().map(|(_, body)| body))
            .collect();
        let method_captures = Captures::of_members(
            &self.locals,
            id.clone(),
            &method_bodies,
            0,
            &member_receivers,
            &self.local_captures,
        );
        // The lifted arguments are not the object's: their captures belong to the enclosing code.
        let super_body = super_call.as_ref().map(|call| Body {
            locals: Vec::new(),
            parameters: Vec::new(),
            defaults: Vec::new(),
            body: Some(without_lifted(call, &lifted)),
            receiver_key: None,
            return_key: None,
        });
        let delegate_bodies: Vec<Body<'a>> = delegates
            .iter()
            .map(|delegate| Body {
                locals: Vec::new(),
                parameters: Vec::new(),
                defaults: Vec::new(),
                body: Some(delegate.expr.clone()),
                receiver_key: None,
                return_key: None,
            })
            .collect();
        // Order captures by tier: (0) the delegates of `I by expr`, which kotlinc computes first,
        // (1) property initializers & init blocks in source line order, (2) superclass constructor
        // call arguments, (3) member functions in source line order.
        let mut ordered_bodies: Vec<(u8, u32, &Body<'a>)> = Vec::new();
        for body in &delegate_bodies {
            ordered_bodies.push((0, 0, body));
        }
        for (line, body) in &initializer_bodies {
            ordered_bodies.push((1, *line, body));
        }
        for (_, line, body) in &init_blocks {
            ordered_bodies.push((1, *line, body));
        }
        if let Some(body) = &super_body {
            ordered_bodies.push((2, 0, body));
        }
        for func in &checked_functions {
            let line = func.symbol.declaration.map_or(u32::MAX, |d| d.line);
            ordered_bodies.push((3, line, &func.body));
        }
        for (line, body) in &accessor_bodies {
            ordered_bodies.push((3, *line, body));
        }
        ordered_bodies.sort_by_key(|(tier, line, _)| (*tier, *line));
        let direct = ordered_bodies
            .iter()
            .filter(|(tier, _, _)| *tier < 3)
            .count();
        let all_bodies: Vec<&Body<'a>> = ordered_bodies.into_iter().map(|(_, _, b)| b).collect();
        let all_captures = Captures::of_members(
            &self.locals,
            id.clone(),
            &all_bodies,
            direct,
            &member_receivers,
            &self.local_captures,
        );
        refuse_shared_member_writes(
            &all_bodies,
            &all_captures,
            self.session.classpath,
            &|function, index| self.copies_crossinline(function, index),
        )?;
        let captures: Vec<(Capture, bool)> = all_captures
            .into_iter()
            .map(|capture| {
                let needs_field = method_captures
                    .iter()
                    .any(|known| capture_key(known) == capture_key(&capture));
                (capture, needs_field)
            })
            .collect();
        let overrides = self.overrides(&class)?;
        let property_overrides = self.property_overrides(&class)?;
        let collection_stubs = lookup::collection_stubs(self.session, &class)?;
        let java_special_members = lookup::java_collection_special_members(self.session, &class)?;
        let abstract_list_members = lookup::abstract_list_members(self.session, &class)?;
        let local_delegates =
            std::mem::replace(&mut self.member_local_delegates, saved_member_delegates);
        self.class_user_delegates = saved_user_delegates;
        self.classes.push(CheckedClass {
            symbol: Rc::clone(&class),
            local_delegates,
            collection_stubs,
            java_special_members,
            abstract_list_members,
            overrides,
            property_overrides,
            property_owner,
            line,
            entry_line: line,
            entry_lines: Vec::new(),
            start_line: line,
            constructor_line: line,
            constructor_end_line: line,
            runtime_annotations: Vec::new(),
            class_annotations: Vec::new(),
            deprecated: Ok(None),
            binary_annotations: Vec::new(),
            enclosing: self.enclosing.clone(),
            super_call,
            delegates,
            super_locals: Vec::new(),
            super_captures: Vec::new(),
            super_params: lifted,
            functions: checked_functions,
            captures: captures.clone(),
            constructor_defaults: Vec::new(),
            property_initializers,
            init_blocks,
            secondary: Vec::new(),
            entry_calls: Vec::new(),
            entry_locals: Vec::new(),
        });
        self.lambda_depth = saved_lambda_depth;
        self.lambda_id = saved_lambda_id;
        self.branch_depth = saved_branch_depth;
        self.in_anonymous_members = saved_in_anonymous;
        self.name_path = saved_name_path;
        let passed = captures.into_iter().map(|(capture, _)| capture).collect();
        Ok((id, bodies, passed))
    }

    /// The member functions of a class that override a supertype function, with that function.
    fn overrides(&self, class: &ClassSymbol<'a>) -> Result<OverridePairs<'a>, String> {
        let mut pairs = Vec::new();
        for function in class
            .functions
            .iter()
            .filter(|f| !f.flags.is_static && f.visibility != crate::symbols::Visibility::Private)
        {
            for overridden in lookup::overridden_functions(self.session, class, function)? {
                pairs.push((Rc::clone(function), overridden));
            }
        }
        Ok(pairs)
    }

    fn property_overrides(
        &self,
        class: &ClassSymbol<'a>,
    ) -> Result<PropertyOverridePairs<'a>, String> {
        let mut pairs = Vec::new();
        for property in class
            .properties
            .iter()
            .filter(|p| !p.is_static && p.visibility != crate::symbols::Visibility::Private)
        {
            for overridden in lookup::overridden_properties(self.session, class, property)? {
                pairs.push((Rc::clone(property), overridden));
            }
        }
        Ok(pairs)
    }

    /// The `(package, outer, name)` prefix for synthetic local classes and lambdas in the current
    /// enclosing function or property initializer.
    fn scope_prefix(&self) -> Option<(String, String, String)> {
        // A member property initializer's scope (`Spec$multi$1`, `lensForStore$1$X_HTTP4K_CONTEXT$1`)
        // takes priority over any outer enclosing function.
        if let Some((class, name)) = &self.property_scope {
            return Some((class.package.clone(), class.relative.clone(), name.clone()));
        }
        let enclosing = self.enclosing.as_ref()?;
        let (package, outer) = match &enclosing.owner {
            Owner::Class(class) => (class.package.clone(), class.relative.clone()),
            _ => {
                let file = &self.session.module.files[self.file];
                (file.package(), file.facade_simple_name())
            }
        };
        Some((package, outer, enclosing.name.clone()))
    }

    /// Next 1-based local-class number in the current enclosing function/property scope (shared
    /// across anonymous objects, lambdas, and callable references in source order), counted per
    /// enclosing name as kotlinc counts them: the scope, then the locals and lambdas of `name_path`.
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:appendName
    pub fn next_local_number(&mut self) -> u32 {
        if self.lambda_depth > 0 {
            return 0;
        }
        self.scope_local_number()
    }

    /// The next 1-based local number in the scope and `name_path` of the code being checked, at any
    /// lambda depth (a lambda in a lambda is numbered in the outer lambda's scope).
    pub fn scope_local_number(&mut self) -> u32 {
        let Some((package, outer, name)) = self.scope_prefix() else {
            return 0;
        };
        let mut prefix = format!("{package}/{outer}${name}");
        if let Some(member) = &self.member_scope {
            prefix.push('$');
            prefix.push_str(member);
        }
        for part in &self.name_path {
            prefix.push('$');
            prefix.push_str(part);
        }
        let count = self.anonymous_count.entry(prefix).or_insert(0);
        *count += 1;
        *count
    }

    /// Reserves the first number of the current scope, as kotlinc does for a delegated property (in
    /// case a property reference class is needed), so that its delegate's classes start at `$2`.
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitDeclaration
    fn reserve_local_number(&mut self) {
        if let Some((package, outer, name)) = self.scope_prefix() {
            let count = self
                .anonymous_count
                .entry(format!("{package}/{outer}${name}"))
                .or_insert(0);
            *count = (*count).max(1);
        }
    }

    /// Numbers the classes of a property's initializer or delegate (`val X by lazyOf(...)`): the
    /// property is their scope (a top-level one is in the file facade), and for a delegate its first
    /// number is reserved.
    pub fn assign_property_numbers(
        &mut self,
        symbol: &PropertySymbol<'a>,
        value: &mut Expr<'a>,
        delegated: bool,
    ) {
        let saved = self.property_scope.clone();
        if saved.is_none() && self.enclosing.is_none() {
            let file = &self.session.module.files[self.file];
            self.property_scope = Some((
                ClassId::new(file.package(), file.facade_simple_name()),
                symbol.name.clone(),
            ));
        }
        if delegated && self.property_scope.is_some() {
            self.reserve_local_number();
        }
        self.assign_numbers_expr(value);
        self.property_scope = saved;
    }

    /// Next 0-based lambda ordinal in the current enclosing function (assigned defaults-first then
    /// body, matching kotlinc's `JvmInventNamesForLocalClasses`).
    pub fn next_lambda_ordinal(&mut self) -> Option<u32> {
        if self.lambda_depth > 0 || self.numbering_in_lambda > 0 {
            return None;
        }
        // A member property's initializer numbers its lambdas with the functions of the same name
        // (`val Catch = Catch { }` takes `Catch$lambda$0` before `fun Catch`'s).
        let anonymous = |c: &ClassId| {
            c.relative.contains('$')
                && c.relative
                    .chars()
                    .last()
                    .is_some_and(|ch| ch.is_ascii_digit())
        };
        match (&self.property_scope, &self.enclosing) {
            (Some((class, _)), _) if anonymous(class) => return None,
            (Some(_), _) => {}
            // Anonymous object methods share one per-class lambda counter handled in the backend.
            (None, Some(enclosing)) => {
                if matches!(&enclosing.owner, Owner::Class(c) if anonymous(c)) {
                    return None;
                }
            }
            (None, None) => return None,
        }
        let (package, outer, name) = self.scope_prefix()?;
        let prefix = format!("{package}/{outer}${name}");
        let entry = self.lambda_ordinals.entry(prefix).or_insert(0);
        let current = *entry;
        *entry += 1;
        Some(current)
    }

    /// The local number of the lambda with this AST node, taken at its first check or call (`lambda_numbers_by_ast`).
    pub fn lambda_number(&mut self, ast_id: usize) -> u32 {
        match self.lambda_numbers_by_ast.get(&ast_id) {
            Some(number) => *number,
            None => {
                let number = self.scope_local_number();
                self.lambda_numbers_by_ast.insert(ast_id, number);
                number
            }
        }
    }

    /// Numbers a lambda or callable reference that is an argument, before the arguments are checked.
    pub fn pre_number_argument(&mut self, value: &ast::Expr) {
        match value {
            ast::Expr::Lambda(lambda) => {
                let lambda: &ast::Lambda = lambda;
                self.lambda_number(lambda as *const ast::Lambda as usize);
            }
            ast::Expr::CallableReference { .. } => {
                let number = match self
                    .callable_numbers_by_ast
                    .get(&(value as *const ast::Expr as usize))
                {
                    Some(number) => *number,
                    None => {
                        let number = self.scope_local_number();
                        self.callable_numbers_by_ast
                            .insert(value as *const ast::Expr as usize, number);
                        number
                    }
                };
                let _ = number;
            }
            _ => {}
        }
    }

    /// Gives a checked callable reference its local number, taken at the first check of its AST node
    /// (`scope_local_number`), as lambdas are numbered (`lambda_numbers_by_ast`).
    pub fn number_callable_reference(&mut self, mut expr: Expr<'a>, ast_id: usize) -> Expr<'a> {
        if let Expr::CallableReference {
            local_number,
            local_path,
            ..
        } = &mut expr
        {
            let number = match self.callable_numbers_by_ast.get(&ast_id) {
                Some(number) => *number,
                None => {
                    let number = self.scope_local_number();
                    self.callable_numbers_by_ast.insert(ast_id, number);
                    number
                }
            };
            *local_number = number;
            *local_path = self.name_path.join("$");
        }
        expr
    }

    /// Walks a finished checked expression in exact source order (left-to-right), assigning
    /// 1-based `local_number` and 0-based `lambda_ordinal` to top-level lambdas and callable
    /// references without being affected by speculative overload or multi-pass checking.
    pub fn assign_numbers_expr(&mut self, expr: &mut Expr<'a>) {
        if self.lambda_depth > 0 {
            return;
        }
        match expr {
            Expr::Lambda(rc) => {
                if rc.local_number == 0 {
                    let local_number = match self.checked_lambda_numbers.get(&rc.key) {
                        Some(number) => *number,
                        None => self.next_local_number(),
                    };
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/ArrayConstructorLowering.kt:ArrayConstructorTransformer.visitConstructorCall
                    // The `init` of `IntArray(n) { .. }` is inlined into a loop, so it takes no ordinal
                    // (derived from kotlinc output: the `countWhere` lambdas after it are `$lambda$0`, row 15u44e).
                    let array_init = std::mem::take(&mut self.array_init_lambda);
                    let lambda_ordinal = if array_init {
                        None
                    } else if self.numbering_in_lambda > 0 {
                        // A lambda in a lambda body takes the body's next ordinal (its `$lambda$0$N` name is the
                        // receiver local's, see `inline.rs`); the enclosing function's counter is not touched.
                        self.lambda_body_ordinals.last_mut().map(|next| {
                            *next += 1;
                            *next - 1
                        })
                    } else {
                        self.next_lambda_ordinal()
                    };
                    let mut cloned = (**rc).clone();
                    cloned.local_number = local_number;
                    cloned.lambda_ordinal = lambda_ordinal;
                    cloned.local_path = self.name_path.join("$");
                    // The classes of the body are named after the lambda's own class name
                    // (`MainKt$f$1$1`), as kotlinc names them before lambdas become methods.
                    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitFunctionExpression
                    if local_number != 0 {
                        self.name_path.push(local_number.to_string());
                        self.numbering_in_lambda += 1;
                        self.lambda_body_ordinals.push(0);
                        self.assign_numbers_expr(&mut cloned.body);
                        self.lambda_body_ordinals.pop();
                        self.numbering_in_lambda -= 1;
                        self.name_path.pop();
                    }
                    *rc = Rc::new(cloned);
                }
            }
            Expr::CallableReference {
                bound,
                local_number,
                local_path,
                ..
            } => {
                if let Some(b) = bound {
                    self.assign_numbers_expr(b);
                }
                if *local_number == 0 {
                    *local_number = self.next_local_number();
                    *local_path = self.name_path.join("$");
                }
            }
            Expr::Call {
                dispatch,
                extension,
                args,
                ..
            } => {
                if let Some(d) = dispatch {
                    self.assign_numbers_expr(d);
                }
                if let Some(e) = extension {
                    self.assign_numbers_expr(e);
                }
                for arg in args {
                    match arg {
                        crate::fir::Argument::Value(v) => self.assign_numbers_expr(v),
                        crate::fir::Argument::Vararg(elems, _) => {
                            for (_, e) in elems {
                                self.assign_numbers_expr(e);
                            }
                        }
                        crate::fir::Argument::Default => {}
                    }
                }
            }
            Expr::New {
                constructor, args, ..
            } => {
                let array = is_array_init_constructor(constructor);
                for (position, arg) in args.iter_mut().enumerate() {
                    match arg {
                        crate::fir::Argument::Value(v @ Expr::Lambda(_))
                            if array && position == 1 =>
                        {
                            self.array_init_lambda = true;
                            self.assign_numbers_expr(v);
                            self.array_init_lambda = false;
                        }
                        crate::fir::Argument::Value(v) => self.assign_numbers_expr(v),
                        crate::fir::Argument::Vararg(elems, _) => {
                            for (_, e) in elems {
                                self.assign_numbers_expr(e);
                            }
                        }
                        crate::fir::Argument::Default => {}
                    }
                }
            }
            Expr::GetProperty {
                dispatch,
                extension,
                ..
            } => {
                if let Some(d) = dispatch {
                    self.assign_numbers_expr(d);
                }
                if let Some(e) = extension {
                    self.assign_numbers_expr(e);
                }
            }
            Expr::SetProperty {
                dispatch,
                extension,
                value,
                ..
            } => {
                if let Some(d) = dispatch {
                    self.assign_numbers_expr(d);
                }
                if let Some(e) = extension {
                    self.assign_numbers_expr(e);
                }
                self.assign_numbers_expr(value);
            }
            Expr::SafeCompound {
                receiver, value, ..
            } => {
                self.assign_numbers_expr(receiver);
                self.assign_numbers_expr(value);
            }
            Expr::SetLocal { value, .. }
            | Expr::Throw { value, .. }
            | Expr::TypeOp { operand: value, .. } => self.assign_numbers_expr(value),
            Expr::ProvideDelegate { delegate, .. } => self.assign_numbers_expr(delegate),
            Expr::Return { value: Some(v), .. } => self.assign_numbers_expr(v),
            Expr::Template { parts, .. } => {
                for part in parts {
                    self.assign_numbers_expr(part);
                }
            }
            Expr::And { left, right, .. }
            | Expr::Or { left, right, .. }
            | Expr::Equality { left, right, .. }
            | Expr::Comparison { left, right, .. }
            | Expr::Elvis { left, right, .. } => {
                self.assign_numbers_expr(left);
                self.assign_numbers_expr(right);
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.assign_numbers_expr(condition);
                self.assign_numbers_expr(then);
                if let Some(o) = otherwise {
                    self.assign_numbers_expr(o);
                }
            }
            Expr::When {
                subject, branches, ..
            } => {
                if let Some((_, s)) = subject {
                    self.assign_numbers_expr(s);
                }
                for branch in branches {
                    for c in &mut branch.conditions {
                        self.assign_numbers_expr(c);
                    }
                    self.assign_numbers_expr(&mut branch.body);
                }
            }
            Expr::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.assign_numbers_expr(body);
                for catch in catches {
                    self.assign_numbers_expr(&mut catch.body);
                }
                if let Some(f) = finally {
                    self.assign_numbers_expr(f);
                }
            }
            Expr::Block { statements, .. } => {
                for stmt in statements {
                    self.assign_numbers_stmt(stmt);
                }
            }
            Expr::ClassLiteral { bound: Some(b), .. } => self.assign_numbers_expr(b),
            _ => {}
        }
    }

    pub fn assign_numbers_stmt(&mut self, stmt: &mut crate::fir::Statement<'a>) {
        if self.lambda_depth > 0 {
            return;
        }
        match stmt {
            // A local's initializer is named after the local (`MainKt$f$g$1` for `val g = ...`).
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitVariable
            crate::fir::Statement::Local {
                id, value: Some(v), ..
            } => {
                let name = self
                    .locals
                    .get(*id as usize)
                    .filter(|local| matches!(local.kind, LocalKind::Val | LocalKind::Var))
                    // A local delegated property's hidden `name$delegate` is named after the property (`numbers`,
                    // in `$i$a$-map-MainKt$main$numbers$2$1`; derived from kotlinc output, probe `d1`).
                    .map(|local| {
                        local
                            .name
                            .strip_suffix("$delegate")
                            .unwrap_or(&local.name)
                            .to_owned()
                    })
                    .filter(|name| {
                        name.chars()
                            .next()
                            .is_some_and(|c| c.is_alphabetic() || c == '_')
                    });
                match name {
                    Some(name) => {
                        self.name_path.push(name);
                        // A local delegated property reserves the first number of its own scope, as a property
                        // of a class does (`$numbers$2$1`: the `lazy` lambda is `$2`; derived from kotlinc output, probe `d1`).
                        if self.lambda_depth == 0
                            && let Some(local) = self.locals.get(*id as usize)
                            && local.name.ends_with("$delegate")
                            && let Some((package, outer, scope)) = self.scope_prefix()
                        {
                            let mut prefix = format!("{package}/{outer}${scope}");
                            for part in &self.name_path {
                                prefix.push('$');
                                prefix.push_str(part);
                            }
                            let count = self.anonymous_count.entry(prefix).or_insert(0);
                            *count = (*count).max(1);
                        }
                        self.assign_numbers_expr(v);
                        self.name_path.pop();
                    }
                    None => self.assign_numbers_expr(v),
                }
            }
            crate::fir::Statement::Destructuring {
                value, components, ..
            } => {
                self.assign_numbers_expr(value);
                for (_, c) in components {
                    self.assign_numbers_expr(c);
                }
            }
            crate::fir::Statement::Expr(e) => self.assign_numbers_expr(e),
            // A local function's lambdas take their numbers from the enclosing function's counter,
            // in source order (`invoke$g$lambda$1` after `invoke$lambda$0`); its classes are
            // numbered on their own.
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitFunction
            crate::fir::Statement::Function { function, body, .. } => {
                if let Some(value) = &mut body.body {
                    let scope = match &self.member_scope {
                        Some(member) => format!("{member}${}", function.name),
                        None => function.name.clone(),
                    };
                    let saved = self.member_scope.replace(scope);
                    self.assign_numbers_expr(value);
                    self.member_scope = saved;
                }
            }
            crate::fir::Statement::While {
                condition, body, ..
            }
            | crate::fir::Statement::DoWhile {
                condition, body, ..
            } => {
                self.assign_numbers_expr(condition);
                self.assign_numbers_expr(body);
            }
            crate::fir::Statement::For { iterable, body, .. } => {
                self.assign_numbers_expr(iterable);
                self.assign_numbers_expr(body);
            }
            _ => {}
        }
    }

    /// The class of an anonymous object declared in the function being checked, named as kotlinc
    /// names it: the enclosing class (the file facade for a top-level function), the function, and
    /// the number of the object in that function, as `MainKt$makeNamed$1`.
    pub fn anonymous_class_id(&mut self) -> ClassId {
        let Some((package, outer, name)) = self.scope_prefix() else {
            let key = self.key();
            return ClassId::new("<anonymous>", key.to_string());
        };
        let mut scope = format!("{outer}${name}");
        for part in &self.name_path {
            scope.push('$');
            scope.push_str(part);
        }
        let prefix = format!("{package}/{scope}");
        let count = self.anonymous_count.entry(prefix).or_insert(0);
        *count += 1;
        ClassId::new(package, format!("{scope}${count}"))
    }

    // ---- functions and properties ----

    /// Checks a function's body, and returns the checked body and its inferred return type.
    pub fn check_function(
        &mut self,
        symbol: &Rc<FunctionSymbol<'a>>,
    ) -> Result<(Body<'a>, Type), String> {
        let saved = self.enclosing.replace(Rc::clone(symbol));
        let saved_lambda_depth = std::mem::replace(&mut self.lambda_depth, 0);
        let saved_branch_depth = std::mem::replace(&mut self.branch_depth, 0);
        let result = self.check_function_body(symbol);
        self.enclosing = saved;
        self.lambda_depth = saved_lambda_depth;
        self.branch_depth = saved_branch_depth;
        result
    }

    fn check_function_body(
        &mut self,
        symbol: &Rc<FunctionSymbol<'a>>,
    ) -> Result<(Body<'a>, Type), String> {
        let Some(declaration) = symbol.declaration else {
            return Ok((
                Body {
                    locals: Vec::new(),
                    parameters: Vec::new(),
                    defaults: Vec::new(),
                    body: None,
                    receiver_key: None,
                    return_key: None,
                },
                symbol.return_type.clone(),
            ));
        };
        // Members of anonymous and local classes see the enclosing function's locals.
        let nested_in_body = self.is_in_body(&symbol.owner);
        let saved_locals = if nested_in_body {
            self.locals.clone()
        } else {
            std::mem::take(&mut self.locals)
        };
        let saved_scopes = if nested_in_body {
            self.scopes.clone()
        } else {
            std::mem::take(&mut self.scopes)
        };
        // The local delegated properties of another function are not in scope here: their ids are per function,
        // so a getter kept from an earlier function would answer for an unrelated local (row 15u35a1cb).
        let saved_delegates = if nested_in_body {
            None
        } else {
            Some((
                std::mem::take(&mut self.delegated_getters),
                std::mem::take(&mut self.delegated_setters),
            ))
        };
        let saved_tower = self.tower.clone();
        let saved_context = self.context.clone();
        let saved_flow = std::mem::replace(&mut self.flow, vec![HashMap::new()]);
        for (parameter, id) in declaration.type_parameters.iter().zip(&symbol.type_params) {
            self.context.params.push((parameter.name.clone(), *id));
        }
        self.scopes.push(LocalScope::default());
        let key = self.key();
        self.last_function_key = key;
        let mut parameters = Vec::new();
        for (parameter, value) in declaration.parameters.iter().zip(&symbol.params) {
            parameters.push(self.declare_local(
                &parameter.name,
                value.ty.clone(),
                LocalKind::Parameter,
                parameter.line,
            ));
        }
        if let Some(receiver) = &symbol.receiver {
            self.tower.push(TowerElement::Receiver(Receiver {
                ty: receiver.clone(),
                value: ReceiverValue::This(ThisTarget::Receiver(key)),
                label: symbol.name.clone().into(),
            }));
        }
        let mut defaults = Vec::new();
        for (parameter, value) in declaration.parameters.iter().zip(&symbol.params) {
            defaults.push(match &parameter.default {
                Some(default) => {
                    let mut checked = self.expr(default, Some(&value.ty))?;
                    self.assign_numbers_expr(&mut checked);
                    Some(checked)
                }
                None => None,
            });
        }
        let implicit = declaration.return_type.is_none()
            && matches!(declaration.body, Some(FunctionBody::Expression(_)));
        let expected = if implicit {
            None
        } else {
            Some(symbol.return_type.clone())
        };
        self.targets.push(ReturnTarget {
            key,
            label: declaration.name.clone(),
            expected: expected.clone(),
            returned: Vec::new(),
        });
        let (body, ty) = match &declaration.body {
            Some(FunctionBody::Expression(value)) => {
                let mut checked = self.expr(value, expected.as_ref())?;
                self.assign_numbers_expr(&mut checked);
                let ty = if implicit {
                    // A member of an anonymous or local class, or a local function, keeps a local
                    // type (its container's visibility is `Local`).
                    // Kotlin: compiler/fir/providers/src/org/jetbrains/kotlin/fir/types/TypeUtils.kt:visibilityForApproximation
                    // Kotlin: compiler/fir/providers/src/org/jetbrains/kotlin/fir/types/TypeUtils.kt:shouldApproximateLocalTypesOfNonLocalDeclaration
                    let visibility = if self.is_in_body(&symbol.owner) {
                        crate::symbols::Visibility::Private
                    } else {
                        symbol.visibility
                    };
                    // A public, protected or internal function's inferred type is approximated to its lower
                    // bound, whether or not it overrides (`fun g(i: I) = i.get(0)` is `Int`, not `Int!`).
                    // Kotlin: compiler/fir/providers/src/org/jetbrains/kotlin/fir/types/TypeUtils.kt:visibilityForApproximation
                    // Derived from kotlinc 2.4.21 output (probe `target/probe-15u42a6b6a/p.kt`, `pGet`, `pSet`).
                    let flat = crate::session::Session::flatten_flexible(checked.ty());
                    let flat = if matches!(
                        visibility,
                        crate::symbols::Visibility::Public
                            | crate::symbols::Visibility::Protected
                            | crate::symbols::Visibility::Internal
                    ) && is_generic_platform_call(&checked)
                    {
                        approximate_flexible(flat)
                    } else {
                        flat
                    };
                    self.approximate_anonymous(
                        flat,
                        visibility,
                        &checked,
                        symbol.flags.is_override,
                    )?
                } else {
                    symbol.return_type.clone()
                };
                (Some(checked), ty)
            }
            Some(FunctionBody::Block(block)) => {
                let checked = self.block(block, None, true)?;
                (Some(checked), symbol.return_type.clone())
            }
            None => (None, symbol.return_type.clone()),
        };
        self.targets.pop();
        let mut result = Body {
            locals: std::mem::take(&mut self.locals),
            parameters,
            defaults,
            body,
            receiver_key: symbol.receiver.as_ref().map(|_| key),
            return_key: Some(key),
        };
        refuse_shared_writes(&mut result, self.session.classpath, &|function, index| {
            self.copies_crossinline(function, index)
        })?;
        self.locals = saved_locals;
        self.scopes = saved_scopes;
        if let Some((getters, setters)) = saved_delegates {
            self.delegated_getters = getters;
            self.delegated_setters = setters;
        }
        self.tower = saved_tower;
        self.context = saved_context;
        self.flow = saved_flow;
        if implicit {
            self.session
                .set_inferred_type(declaration as *const _ as usize, ty.clone());
        }
        if std::env::var_os("RMT_DEBUG_TYPES").is_some() {
            eprintln!("type fun {} : {}", symbol.name, self.describe(&ty));
        }
        Ok((result, ty))
    }

    pub fn check_property(&mut self, symbol: &Rc<PropertySymbol<'a>>) -> Result<Type, String> {
        let Some(declaration) = symbol.declaration else {
            return Ok(symbol.ty.clone());
        };
        // A `lateinit` property is a `var` with no initializer, delegate or accessor body (fixture
        // `lateinit15r19m`); other shapes are refused, not written (row 15r19m).
        if symbol.is_lateinit
            && (!symbol.is_var
                || declaration.initializer.is_some()
                || declaration.delegate.is_some()
                || declaration
                    .getter
                    .as_ref()
                    .is_some_and(|g| g.body.is_some())
                || declaration
                    .setter
                    .as_ref()
                    .is_some_and(|s| s.body.is_some()))
        {
            return Err(format!(
                "{}: this lateinit property is not lowered yet (row 15r19m)",
                symbol.name
            ));
        }
        let saved_context = self.context.clone();
        let saved_tower = self.tower.clone();
        for (parameter, id) in declaration.type_parameters.iter().zip(&symbol.type_params) {
            self.context.params.push((parameter.name.clone(), *id));
        }
        let key = self.key();
        if let Some(receiver) = &symbol.receiver {
            self.tower.push(TowerElement::Receiver(Receiver {
                ty: receiver.clone(),
                value: ReceiverValue::This(ThisTarget::Receiver(key)),
                label: Some(symbol.name.clone()),
            }));
        }
        let declared = declaration.ty.is_some();
        let expected = declared.then(|| symbol.ty.clone());
        let mut ty = symbol.ty.clone();
        self.last_initializer = None;
        self.last_getter = None;
        self.last_getter_field = None;
        self.last_setter = None;
        self.last_delegate = None;
        self.last_delegate_accessors = None;
        self.scopes.push(LocalScope::default());
        if let Some(value) = &declaration.initializer {
            self.targets.push(ReturnTarget {
                key,
                label: None,
                expected: None,
                returned: Vec::new(),
            });
            let mut checked = self.expr(value, expected.as_ref())?;
            self.assign_property_numbers(symbol, &mut checked, false);
            self.targets.pop();
            if !declared {
                ty = self.approximate_anonymous(
                    checked.ty(),
                    symbol.visibility,
                    &checked,
                    declaration.modifiers.has("override"),
                )?;
            }
            self.last_initializer = Some(checked);
        }
        if let Some(delegate) = &declaration.delegate {
            // A delegated property reserves the first number of its scope, so its delegate's lambdas start at `$2`
            // (`$x$2$1` for `val x by lazy { .. }`). Derived from kotlinc output (fixture `tri15g6gu`).
            if self.property_scope.is_some() {
                self.reserve_local_number();
            }
            // `Delegates.observable(null)` of a declared `var` takes its type argument from the property's type
            // (`String?`, not `Nothing?`): kotlinc infers it from the expected `ReadWriteProperty<*, T>` (row
            // 15r44a1a2e; `ReadWriteProperty<in T, V>`, `observable` returns `ReadWriteProperty<Any?, V>`).
            // A top-level `val` takes the same expected type (derived from kotlinc output, probe `q3`: `val s: String?
            // by observable(null)` is an `ObservableProperty<String>`), and so does `Delegates.notNull()` (row 15r44a1a2d2a).
            let expected_delegate = (declared
                && (is_observable_call(delegate) || is_not_null_call(delegate)))
            .then(|| Type::Class {
                id: ClassId::new("kotlin.properties", "ReadWriteProperty"),
                args: vec![
                    TypeArg::Star,
                    TypeArg::Type(Variance::Invariant, symbol.ty.clone()),
                ],
                nullable: false,
                extension: false,
                meta: Default::default(),
            })
            // `val s: String? by lazy { null }`: the declared type is the `Lazy`'s type argument (row 15u35a5).
            .or_else(|| {
                (declared && is_lazy_call(delegate)).then(|| Type::Class {
                    id: ClassId::new("kotlin", "Lazy"),
                    args: vec![TypeArg::Type(Variance::Out, symbol.ty.clone())],
                    nullable: false,
                    extension: false,
                    meta: Default::default(),
                })
            });
            let mut checked = self.expr(delegate, expected_delegate.as_ref())?;
            self.assign_property_numbers(symbol, &mut checked, true);
            let (index, this_ref) = self.property_provide_target(&symbol.owner)?;
            let checked = self.provide_delegate_wrap(checked, index, this_ref, declaration.line)?;
            let delegate_type = checked.ty();
            let inline_delegate = is_delegates_inline(&checked);
            let not_null = is_delegates_not_null(&checked);
            let top_level = matches!(symbol.owner, Owner::Package { .. });
            let (value, accessors) = self.member_delegate(
                &delegate_type,
                symbol.is_var,
                declaration.line,
                inline_delegate,
                not_null,
                top_level,
            )?;
            if !declared {
                ty = value;
            }
            self.last_delegate = Some(checked);
            self.last_delegate_accessors = accessors;
        }
        for accessor in [&declaration.getter, &declaration.setter]
            .into_iter()
            .flatten()
        {
            if let Some(written) = &accessor.body {
                let is_getter = declaration
                    .getter
                    .as_ref()
                    .is_some_and(|g| std::ptr::eq(g, accessor));
                // A getter whose block is one `return value` is the expression getter (kotlinc writes the
                // same bytes, fixture `getblock15r19k`). A setter written as an expression is a block of
                // that one expression (fixture `setexpr15r19k`). Any other block getter is refused: the
                // back end would write the plain accessor for it (row 15r19k).
                // A getter whose block is one `return value` is the expression getter: kotlinc writes the same
                // bytes (fixture `getblock15r19k`). Any other block getter is refused: the back end would write
                // the plain accessor for it (row 15r19k).
                let returned: Option<&'a ast::Expr> = match written {
                    FunctionBody::Block(block) if is_getter => match block.statements.as_slice() {
                        [
                            ast::Statement::Expression(ast::Expr::Return {
                                label: None,
                                value: Some(value),
                                ..
                            }),
                        ] => Some(value),
                        _ => None,
                    },
                    _ => None,
                };
                // A getter whose block has more statements is a function body of its own (own return
                // target, own locals, `field` the backing field, fixture `getmulti15r19l`). Without a
                // declared type or an initializer its type is not known: refused.
                if is_getter
                    && returned.is_none()
                    && matches!(written, FunctionBody::Block(_))
                    && !declared
                    && declaration.initializer.is_none()
                {
                    return Err(format!(
                        "{}: a custom getter body is not lowered yet (row 15r19l)",
                        symbol.name
                    ));
                }
                let expression = match written {
                    FunctionBody::Expression(value) => Some(value),
                    FunctionBody::Block(_) => returned,
                };
                // An accessor sees the property, not the constructor parameters around it. An accessor of an
                // anonymous object sees the locals around it, which the object captures.
                let outer_scopes = if self.in_anonymous_members {
                    self.scopes.clone()
                } else {
                    std::mem::take(&mut self.scopes)
                };
                self.scopes.push(LocalScope::default());
                let mut value_local = None;
                if let Some(parameter) = &accessor.parameter {
                    value_local = Some(self.declare_local(
                        &parameter.name,
                        ty.clone(),
                        LocalKind::Parameter,
                        parameter.line,
                    ));
                } else if accessor.parameter.is_none()
                    && std::ptr::eq(accessor, declaration.setter.as_ref().unwrap_or(accessor))
                    && declaration.setter.is_some()
                    && declaration
                        .getter
                        .as_ref()
                        .is_none_or(|g| !std::ptr::eq(g, accessor))
                {
                    value_local = Some(self.declare_local(
                        "value",
                        ty.clone(),
                        LocalKind::Parameter,
                        accessor.line,
                    ));
                }
                let getter = declaration
                    .getter
                    .as_ref()
                    .is_some_and(|g| std::ptr::eq(g, accessor));
                let accessor_key = self.key();
                self.targets.push(ReturnTarget {
                    key: accessor_key,
                    // An accessor's label is not an identifier, so a function named `get` or `set` (its label is
                    // its name) is not taken for a getter or setter by `return` (row 15r19l).
                    label: Some(if getter {
                        "<get>".to_owned()
                    } else {
                        "<set>".to_owned()
                    }),
                    expected: if getter {
                        (declared).then(|| ty.clone())
                    } else {
                        Some(Type::unit())
                    },
                    returned: Vec::new(),
                });
                let field = self.declare_local("field", ty.clone(), LocalKind::Var, accessor.line);
                let expected_block = (getter && declared).then(|| ty.clone());
                if let Some(value) = expression {
                    let expected = if getter && declared {
                        Some(ty.clone())
                    } else {
                        None
                    };
                    let checked = self.expr(value, expected.as_ref())?;
                    let mut locals = std::mem::take(&mut self.locals);
                    let result = refuse_shared_writes_accessor(
                        &mut locals,
                        &checked,
                        self.session.classpath,
                        &|function, index| self.copies_crossinline(function, index),
                    );
                    self.locals = locals;
                    result?;
                    if getter && !declared && declaration.initializer.is_none() {
                        ty = checked.ty();
                    }
                    if getter {
                        self.last_getter = Some(checked);
                        // Only a property with an initializer has a backing field for the getter to read; a
                        // computed getter's `field` is no local of the code (it would match another local's id).
                        if declaration.initializer.is_some() {
                            self.last_getter_field = Some(field);
                        }
                    } else if let Some(value_local) = value_local {
                        // A setter written as an expression is the block of that one expression (fixture `setexpr15r19k`).
                        let line = value.line();
                        self.last_setter = Some(CheckedSetter {
                            body: Expr::Block {
                                statements: vec![crate::fir::Statement::Expr(checked)],
                                ty: Type::unit(),
                                line,
                                end_line: line,
                            },
                            value: value_local,
                            field,
                            expression: true,
                        });
                    }
                } else if let FunctionBody::Block(block) = written
                    && getter
                {
                    // A getter block with its own statements: its `return` is the getter's target.
                    let checked = self.block(block, expected_block.as_ref(), true)?;
                    let mut locals = std::mem::take(&mut self.locals);
                    let result = refuse_shared_writes_accessor(
                        &mut locals,
                        &checked,
                        self.session.classpath,
                        &|function, index| self.copies_crossinline(function, index),
                    );
                    self.locals = locals;
                    result?;
                    let Expr::Block { statements, .. } = &checked else {
                        return Err(
                            "a getter block does not check to a block (row 15r44c7f)".to_owned()
                        );
                    };
                    // The last statement must not fall through: a `return`, a `throw`, or an `if`/`when`
                    // whose branches all return (type `Nothing`). Any other value is refused.
                    let ends = matches!(statements.last(), Some(fir::Statement::Expr(last)) if crate::relations::is_nothing(&last.ty()));
                    if !ends {
                        return Err(format!(
                            "{}: a custom getter body is not lowered yet (row 15r19l)",
                            symbol.name
                        ));
                    }
                    if declaration.initializer.is_some() {
                        self.last_getter_field = Some(field);
                    }
                    self.last_getter = Some(checked);
                } else if let FunctionBody::Block(block) = written {
                    // Only a setter gets here: a block getter is refused above.
                    let checked = self.block(block, None, true)?;
                    let mut locals = std::mem::take(&mut self.locals);
                    let result = refuse_shared_writes_accessor(
                        &mut locals,
                        &checked,
                        self.session.classpath,
                        &|function, index| self.copies_crossinline(function, index),
                    );
                    self.locals = locals;
                    result?;
                    if let Some(value) = value_local {
                        self.last_setter = Some(CheckedSetter {
                            body: checked,
                            value,
                            field,
                            expression: false,
                        });
                    }
                }
                self.targets.pop();
                self.scopes = outer_scopes;
            }
        }
        self.scopes.pop();
        self.tower = saved_tower;
        self.context = saved_context;
        if !declared {
            self.session
                .set_inferred_type(declaration as *const _ as usize, ty.clone());
        }
        if std::env::var_os("RMT_DEBUG_TYPES").is_some() {
            eprintln!("type val {} : {}", symbol.name, self.describe(&ty));
        }
        Ok(ty)
    }

    /// The type of a property whose initializer is an anonymous object: a property that is not private
    /// has the object's supertype, as kotlinc approximates it, since the anonymous class is not visible
    /// outside its declaration.
    fn approximate_anonymous(
        &self,
        ty: Type,
        visibility: crate::symbols::Visibility,
        value: &Expr<'a>,
        overrides: bool,
    ) -> Result<Type, String> {
        // A Java `toString()` result is enhanced not-null whatever the visibility.
        if ends_in_java_to_string(value) {
            // The declared type is a plain `String`: the enhancement of the Java `toString()` does not
            // reach a type argument inferred from this declaration (`Uri::toString`, derived from kotlinc).
            let mut ty = approximate_flexible(ty);
            if let Type::Class { meta, .. } = &mut ty {
                meta.set_enhanced(false);
            }
            return Ok(ty);
        }
        if visibility == crate::symbols::Visibility::Private {
            return Ok(ty);
        }
        // The inferred type of a public or protected declaration is not a platform type: kotlinc
        // approximates it to its lower bound (`val authority = StringBuilder()...toString()` is a
        // `String`, checked where it is stored), as it approximates public declarations' types.
        // An `internal` one too (`internal fun Throwable.asString() = StringWriter().use { .. }` is a
        // `String` with the platform check at its return, measured on `BiDiMappingKt`).
        let ty = if matches!(
            visibility,
            crate::symbols::Visibility::Public
                | crate::symbols::Visibility::Protected
                | crate::symbols::Visibility::Internal
        ) && overrides
        {
            approximate_flexible(ty)
        } else {
            ty
        };
        let Some(id) = ty.class_id() else {
            return Ok(ty);
        };
        let Some(class) = self.session.class(id)? else {
            return Ok(ty);
        };
        // Only an anonymous object is approximated; a local class of a function is named as declared.
        if class.visibility != crate::symbols::Visibility::Local
            || self.session.module.local_simple_names.contains_key(id)
        {
            return Ok(ty);
        }
        Ok(class
            .supertypes
            .iter()
            .find(|supertype| {
                supertype
                    .class_id()
                    .is_some_and(|id| id.internal_name() != "kotlin/Any")
            })
            .cloned()
            .unwrap_or_else(|| Type::simple(crate::types::kotlin("Any").clone())))
    }

    /// The type of a delegated property's value: the result of the delegate's `getValue`.
    /// The value type of a class property's delegate and, for a user class, its member operators.
    /// `lazy` is kept as it is (no accessors); any other delegate must have a member `getValue`
    /// (and `setValue` for a `var`) declared in its own class, as kotlinc resolves them.
    fn member_delegate(
        &mut self,
        delegate: &Type,
        is_var: bool,
        line: u32,
        inline_delegate: bool,
        not_null: bool,
        top_level: bool,
    ) -> Result<(Type, Option<DelegateAccessors<'a>>), String> {
        if delegate
            .class_id()
            .is_some_and(|id| id.package == "kotlin" && id.relative == "Lazy")
        {
            return Ok((self.delegate_value_type(delegate, line)?, None));
        }
        let Some(id) = delegate.class_id().cloned() else {
            self.error(
                line,
                "a property delegate other than `lazy` is not lowered yet (row 15r44a1a3b)",
            );
            return Ok((Type::Error, None));
        };
        // A `Map` delegate (`by map`, a `MutableMap` for a `var`): kotlinc calls the `MapsKt` extension
        // `getOrImplicitDefaultNullable` for a read and `Map.put` for a write, with the property's name
        // as the key (derived from kotlinc output, fixture `delegprop15r44a1a3`). A `var` needs a
        // `MutableMap`, which kotlinc's `setValue` extension takes.
        if id.package == "kotlin.collections"
            && (id.relative == "Map" || id.relative == "MutableMap")
        {
            let value = match delegate.args().get(1) {
                Some(TypeArg::Type(_, value)) if !is_var || id.relative == "MutableMap" => {
                    value.clone()
                }
                _ => {
                    self.error(
                        line,
                        "a property delegate other than `lazy` is not lowered yet (row 15r44a1a3b)",
                    );
                    return Ok((Type::Error, None));
                }
            };
            return Ok((
                value.clone(),
                Some(DelegateAccessors {
                    get: None,
                    value,
                    set: None,
                    map: true,
                    interface: false,
                    owner_interface: false,
                }),
            ));
        }
        // `Delegates.observable` and `vetoable` (inline functions whose object is copied into the class,
        // derived from kotlinc output, fixture `observable15r44a1a2`): a `var` whose value is the second
        // type argument of the `ReadWriteProperty`. A top-level property (`var` or `val`) also takes
        // `Delegates.notNull()` (not inline, no copy: derived from kotlinc output, probes `p1` to `p4`,
        // `q1`, `q2`; row 15r44a1a2d2a) and a top-level `val` takes `observable` (probe `q1`, row 15r44a1a2d2b).
        // A class member's `val` (`observable`) and `notNull` are lowered too, `var` or `val`, as a field
        // `x$delegate` in the class, a static one in an object or companion (derived from kotlinc output, probes `r1`,
        // `q4`, `r3`, `r4`, `q5`, `q6`; rows 15r44a1a2d2a1, 15r44a1a2d2b1). `notNull` is not inline: no copy class.
        let lowered = inline_delegate || not_null;
        if lowered
            && id.package == "kotlin.properties"
            && id.relative == "ReadWriteProperty"
            && let Some(TypeArg::Type(_, value)) = delegate.args().get(1)
        {
            return Ok((
                value.clone(),
                Some(DelegateAccessors {
                    get: None,
                    value: value.clone(),
                    set: None,
                    map: false,
                    interface: true,
                    owner_interface: false,
                }),
            ));
        }
        // A `kotlin.properties` interface (`Delegates.observable`, a `ReadWriteProperty`) has an interface
        // `getValue`, which kotlinc calls through `invokeinterface` and which is not lowered (row 15r44a1a2).
        // A delegate whose `getValue` is an extension of another type is row 15r44a1a3b (`by map` is 15r44a1a3).
        let is_class = matches!(
            self.session.class(&id)?,
            Some(class) if class.kind != ClassKind::Interface
        );
        // A user interface's delegate (`val st: Rule = Store(); var top: Int by st`) of a top-level property is called
        // through `invokeinterface`, as kotlinc does (derived from kotlinc output, probes `pif`, `pifval`, `pctor`,
        // `pfun`: `Rule.getValue` and `Rule.setValue` are `invokeinterface` on the field or property read). A class
        // member's is not lowered yet, and a `kotlin.properties` interface is row 15r44a1a2.
        let user_interface = !is_class && top_level && id.package != "kotlin.properties";
        let refuse = if !is_class && id.package == "kotlin.properties" {
            "a property delegate that is a `kotlin.properties` interface (`Delegates.observable`, `vetoable`) is not lowered yet (row 15r44a1a2)"
        } else {
            "a property delegate other than `lazy` is not lowered yet (row 15r44a1a3b)"
        };
        let operator =
            |name: &str, params: usize| -> Result<Option<Rc<FunctionSymbol<'a>>>, String> {
                let found = lookup::member_functions(self.session, delegate, name)?;
                Ok(found
                    .into_iter()
                    .map(|member| member.symbol)
                    .find(|function| {
                        function.flags.operator
                            && function.params.len() == params
                            && matches!(&function.owner, Owner::Class(owner) if *owner == id)
                    }))
            };
        let found = is_class || user_interface;
        let get = if found {
            operator("getValue", 2)?
        } else {
            None
        };
        let set = if found && is_var {
            operator("setValue", 3)?
        } else {
            None
        };
        match get {
            Some(get) if !is_var || set.is_some() => {
                // The delegate's type arguments are substituted into `getValue`'s return type: `Slot<Int>`
                // makes `getValue(): T` an `Int` (derived from kotlinc output, probe `pe3`: `val size by
                // slot(0)` with `inner class Slot<T>` is `Int`, row 15h254d). Without it the value is the
                // class's own `T`, and `size + 1` is refused as `unresolved call plus on T`.
                let substitution = self.member_substitution(delegate, &get)?;
                let value = substitute(&self.function_return_type(&get)?, &substitution);
                if matches!(value, Type::Error) {
                    self.error(line, refuse);
                    return Ok((Type::Error, None));
                }
                Ok((
                    value.clone(),
                    Some(DelegateAccessors {
                        get: Some(get),
                        value,
                        set,
                        map: false,
                        interface: false,
                        owner_interface: user_interface,
                    }),
                ))
            }
            _ => {
                self.error(line, refuse);
                Ok((Type::Error, None))
            }
        }
    }

    /// Passes a delegate through its `provideDelegate` operator (row 15h254d3) when its type has one: a member of the
    /// delegate's class, else an extension in scope (a member wins). kotlinc calls it with `thisRef` and
    /// `$$delegatedProperties[index]`, and resolves `getValue` and `setValue` on the result. Derived from kotlinc output
    /// (probe `p1`: `Tracker.provideDelegate(Object, KProperty)` for a member, `MainKt.provideDelegate(Plain, Object,
    /// KProperty)` for an extension, `aconst_null` for a top-level or local property, `aload_0` for a class's).
    pub fn provide_delegate_wrap(
        &mut self,
        delegate: Expr<'a>,
        index: usize,
        this_ref: fir::ProvideThis,
        line: u32,
    ) -> Result<Expr<'a>, String> {
        let ty = delegate.ty();
        let Some(id) = ty.class_id().cloned() else {
            return Ok(delegate);
        };
        if id.package == "kotlin" && id.relative == "Lazy" {
            return Ok(delegate);
        }
        let member = lookup::member_functions(self.session, &ty, "provideDelegate")?
            .into_iter()
            .find(|member| {
                member.symbol.flags.operator
                    && member.symbol.params.len() == 2
                    && matches!(&member.symbol.owner, Owner::Class(_))
            });
        let (function, result) = if let Some(member) = member {
            let substitution = self.member_substitution(&ty, &member.symbol)?;
            let result = substitute(&self.function_return_type(&member.symbol)?, &substitution);
            (member.symbol, result)
        } else {
            let mut found = None;
            'kinds: for kind in IMPORT_KINDS.iter() {
                let scope = lookup::importing_scope_callables(
                    self.session,
                    self.file,
                    *kind,
                    "provideDelegate",
                )?;
                for function in scope.functions {
                    if function.flags.operator
                        && function.params.len() == 2
                        && let Some(receiver) = &function.receiver
                        && self.session.is_subtype(&ty, receiver)?
                    {
                        found = Some(function);
                        break 'kinds;
                    }
                }
            }
            let Some(function) = found else {
                return Ok(delegate);
            };
            let result = self.function_return_type(&function)?;
            (function, result)
        };
        if let Owner::Class(owner) = &function.owner
            && self
                .session
                .class(owner)?
                .is_some_and(|class| class.kind == ClassKind::Interface)
        {
            self.error(
                line,
                "a `provideDelegate` of an interface is not lowered yet (row 15h254d4)",
            );
            return Ok(delegate);
        }
        if !function.type_params.is_empty() || matches!(result, Type::Error) {
            self.error(
                line,
                "a generic `provideDelegate` is not lowered yet (row 15h254d4)",
            );
            return Ok(delegate);
        }
        Ok(Expr::ProvideDelegate {
            delegate: Box::new(delegate),
            function,
            index,
            this_ref,
            ty: result,
            line,
        })
    }

    /// The `$$delegatedProperties` index and the `thisRef` of a property's `provideDelegate` (row 15h254d3): a file's
    /// property takes the facade's next index and `null`; a class's its class's next index, with `this` for a class or an
    /// anonymous object, `INSTANCE` for an object, and the outer class's `Companion` for a companion's property (whose
    /// array is the companion's own).
    pub fn property_provide_target(
        &mut self,
        owner: &Owner,
    ) -> Result<(usize, fir::ProvideThis), String> {
        match owner {
            Owner::Package { .. } => {
                Ok((self.file_delegate_count_before(), fir::ProvideThis::Null))
            }
            Owner::Class(id) => {
                let kind = self.session.class(id)?.map(|class| class.kind);
                let this_ref = match kind {
                    Some(ClassKind::Object) => fir::ProvideThis::Object,
                    Some(ClassKind::Companion) => fir::ProvideThis::Companion(id.internal_name()),
                    _ => fir::ProvideThis::This,
                };
                Ok((self.class_user_delegates, this_ref))
            }
            Owner::Local(_) => Ok((self.class_user_delegates, fir::ProvideThis::This)),
        }
    }

    fn delegate_value_type(&mut self, delegate: &Type, line: u32) -> Result<Type, String> {
        // `lazy { ... }` is a `Lazy<T>` whose `getValue` extension returns `T`.
        if let Some(id) = delegate.class_id()
            && id.package == "kotlin"
            && id.relative == "Lazy"
            && let Some(TypeArg::Type(_, value)) = delegate.args().first()
        {
            return Ok(value.clone());
        }
        self.error(
            line,
            "a property delegate other than `lazy` is not lowered yet (row 15r44a1a)",
        );
        Ok(Type::Error)
    }

    /// The return type of a function, inferring it from its body when it has no written type.
    pub fn function_return_type(
        &mut self,
        symbol: &Rc<FunctionSymbol<'a>>,
    ) -> Result<Type, String> {
        if !matches!(symbol.return_type, Type::Error) {
            return Ok(symbol.return_type.clone());
        }
        let Some(declaration) = symbol.declaration else {
            return Ok(Type::Error);
        };
        let key = declaration as *const _ as usize;
        if let Some(ty) = self.session.inferred_type(key) {
            return Ok(ty);
        }
        if self.depth > 24 {
            return Ok(Type::Error);
        }
        self.session.set_inferred_type(key, Type::Error);
        // The body is checked in the overriding function's own class, not in the supertype that
        // declares inherited defaults (`symbol.owner`), whose `this` would lose the subclass's
        // overloads: `BiDiLensSpec.defaulted(..) = defaulted(..)` must infer `BiDiLens`.
        let owner = symbol
            .flags
            .body_owner
            .clone()
            .unwrap_or_else(|| symbol.owner.clone());
        let mut checker = self.checker_for(&owner, symbol.origin)?;
        checker.depth = self.depth + 1;
        if let Some(scope) = self.local_owner_scope(symbol) {
            checker.scopes = scope;
            checker.tower = self.tower.clone();
            checker.context = self.context.clone();
            checker.locals = self.locals.clone();
        }
        let (_, ty) = checker.check_function(symbol)?;
        self.session.set_inferred_type(key, ty.clone());
        Ok(ty)
    }

    /// Whether a declaration lives inside a body (a local function, or a member of an anonymous or
    /// local class): it sees the enclosing function's scopes and type parameters.
    fn is_in_body(&self, owner: &Owner) -> bool {
        match owner {
            Owner::Local(_) => true,
            Owner::Class(id) => {
                id.package == "<anonymous>"
                    || self
                        .session
                        .class(id)
                        .ok()
                        .flatten()
                        .is_some_and(|class| class.visibility == crate::symbols::Visibility::Local)
            }
            Owner::Package { .. } => false,
        }
    }

    /// For a local function, the scopes it sees.
    fn local_owner_scope(&self, symbol: &FunctionSymbol<'a>) -> Option<Vec<LocalScope<'a>>> {
        self.is_in_body(&symbol.owner).then(|| self.scopes.clone())
    }

    /// The type of a property, inferring it from its initializer or getter when it has no
    /// written type.
    pub fn property_type(&mut self, symbol: &Rc<PropertySymbol<'a>>) -> Result<Type, String> {
        if !matches!(symbol.ty, Type::Error) {
            return Ok(symbol.ty.clone());
        }
        let Some(declaration) = symbol.declaration else {
            return Ok(Type::Error);
        };
        let key = declaration as *const _ as usize;
        if let Some(ty) = self.session.inferred_type(key) {
            return Ok(ty);
        }
        if self.depth > 24 {
            return Ok(Type::Error);
        }
        self.session.set_inferred_type(key, Type::Error);
        let mut checker = self.checker_for(&symbol.owner, symbol.origin)?;
        checker.depth = self.depth + 1;
        if self.is_in_body(&symbol.owner) {
            checker.scopes = self.scopes.clone();
            checker.tower = self.tower.clone();
            checker.context = self.context.clone();
            checker.locals = self.locals.clone();
        }
        let ty = checker.check_property(symbol)?;
        self.session.set_inferred_type(key, ty.clone());
        Ok(ty)
    }

    /// A checker positioned to check a declaration of this owner.
    /// Whether the user inline function `function` copies its crossinline parameter `index` into a closure of
    /// its body (`Runnable { action() }`), so the copy of the lambda argument holds the captured locals
    /// (row 15h243a1). Read from the function's checked body, which is checked here if it is not yet.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt (derived from kotlinc output, probes p1 to p7)
    fn copies_crossinline(&self, function: &Rc<FunctionSymbol<'a>>, index: usize) -> bool {
        let Some(declaration) = function.declaration else {
            return false;
        };
        if !function.flags.inline
            || function.flags.body_class.is_some()
            || !function
                .params
                .get(index)
                .is_some_and(|param| param.crossinline)
        {
            return false;
        }
        let key = (declaration as *const _ as usize, index);
        if let Some(known) = self.session.copies_known(key) {
            return known;
        }
        // A recursive call reads no copy until the body is checked.
        self.session.set_copies(key, false);
        let Ok(mut checker) = self.checker_for(&function.owner, function.origin) else {
            return false;
        };
        let Ok((body, _)) = checker.check_function(function) else {
            return false;
        };
        let captured = closure_captured(&body, self.session.classpath, &|inner, i| {
            self.copies_crossinline(inner, i)
        });
        let copies = body
            .parameters
            .get(index)
            .is_some_and(|param| captured.contains(param));
        self.session.set_copies(key, copies);
        copies
    }

    fn checker_for(&self, owner: &Owner, origin: Origin) -> Result<Checker<'s, 'a>, String> {
        let file = match origin {
            Origin::Source { file } => file,
            _ => self.file,
        };
        let mut checker = Checker::new(
            self.session,
            file,
            TypeContext {
                file,
                ..TypeContext::default()
            },
        );
        checker.next_key = self.next_key + 100_000;
        if let Owner::Class(id) = owner
            && self.session.module.classes.contains_key(id)
        {
            checker.context = self.session.class_context(id)?;
            // The tower of the class and its outer classes.
            let mut chain = checker.context.classes.clone();
            let last = chain.pop();
            for outer in chain {
                if let Some(class) = self.session.class(&outer)? {
                    let inner = self
                        .session
                        .module
                        .classes
                        .get(&outer)
                        .is_some_and(|c| c.declaration.modifiers.has("inner"));
                    let elements = checker.class_elements(&class, inner || true)?;
                    checker.tower.extend(elements);
                }
            }
            if let Some(last) = last
                && let Some(class) = self.session.class(&last)?
            {
                let elements = checker.class_elements(&class, true)?;
                checker.tower.extend(elements);
            }
        }
        Ok(checker)
    }
}

fn type_line(ty: &ast::TypeRef) -> u32 {
    match ty {
        ast::TypeRef::Named { line, .. } | ast::TypeRef::Function { line, .. } => *line,
    }
}

/// Whether a class declaration is an interface (for the modality of its members).
pub fn is_interface(declaration: &ClassDeclaration) -> bool {
    declaration.kind == AstClassKind::Interface
}

pub use fir::Expr as CheckedExpr;

impl<'a> Checker<'_, 'a> {
    /// A placeholder expression of a type, for an expression that could not be checked.
    pub fn error_expr(line: u32) -> Expr<'a> {
        Expr::Const {
            value: fir::Constant::Null,
            ty: Type::Error,
            line,
        }
    }
}

/// The kind and the id of a capture, which identify it.
fn capture_key(capture: &Capture) -> (u8, u32) {
    match capture {
        Capture::Local { id, .. } => (0, *id),
        Capture::Receiver { key, .. } => (1, *key),
        Capture::This => (2, 0),
    }
}

/// Whether a value is the result of a Java `toString()` (directly, as a block's last value, or as the
/// result of an inline call's lambda): kotlinc types it `String`, enhanced not-null, since the Java
/// method overrides `kotlin.Any.toString(): String`; any other Java result keeps its platform type in
/// a public declaration (`val u = String.valueOf(1)` is `String!`, `ThreadLocal.withInitial { .. }` is
/// `ThreadLocal<String!>!`: derived from kotlinc output, probe `p2`).
fn ends_in_java_to_string(value: &Expr<'_>) -> bool {
    match value {
        Expr::Call { function, args, .. } => {
            if function.name == "toString"
                && function.params.is_empty()
                && matches!(function.origin, crate::symbols::Origin::Java)
            {
                return true;
            }
            function.flags.inline
                && args.iter().any(|argument| {
                    matches!(argument, crate::fir::Argument::Value(Expr::Lambda(lambda))
                        if ends_in_java_to_string(&lambda.body))
                })
        }
        Expr::Block { statements, .. } => matches!(
            statements.last(),
            Some(crate::fir::Statement::Expr(last)) if ends_in_java_to_string(last)
        ),
        _ => false,
    }
}

/// A call of a Java `java.util` member that overrides a mapped `List` member with a non-null type-parameter
/// result (`ArrayList.get`, `ArrayList.set`): its declared result is a type parameter whose platform type is the
/// substituted argument's, and kotlinc takes the Kotlin signature (non-null `E`), so an inferred type from it is
/// approximated to the lower bound (`fun g(i: I) = i.get(0)` is `Int`). A member with no Kotlin counterpart keeps
/// its platform type (`ArrayDeque.poll`, `ArrayDeque.peek`, `TreeMap.firstKey`), and so does a nullable one
/// (`HashMap.get`, `V?`). A boxed Java result declared as such (`Integer.valueOf`) keeps its platform type too.
// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JvmBuiltInsSignatures.kt
// (`VISIBLE_METHOD_SIGNATURES`), compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/scopes/JavaClassUseSiteMemberScope.kt
// (a Java member that overrides a Kotlin member takes its signature). The table is the JVM members of the
// mapped `List` with a non-null result; derived from kotlinc 2.4.21 output (probes `target/probe-15u42a6b6a1`:
// `fD`, `fP`, `fPop`, `fTF`, `fHG`, `fAG`).
pub(crate) fn is_generic_platform_call(expr: &Expr<'_>) -> bool {
    // `name` + JVM descriptor of the Java members that override a mapped `List` member with a non-null `E`
    // (`List.get`, `List.set`). The Kotlin-declared `Iterator.next` and `Map.getOrDefault` are not Java calls here.
    const KOTLIN_MEMBERS: &[&str] = &[
        "get(I)Ljava/lang/Object;",
        "set(ILjava/lang/Object;)Ljava/lang/Object;",
    ];
    matches!(
        expr,
        Expr::Call { function, .. }
            if matches!(function.origin, crate::symbols::Origin::Java)
                && matches!(&function.owner, crate::symbols::Owner::Class(id) if id.package == "java.util")
                && function.jvm_descriptor.as_deref().is_some_and(|descriptor| {
                    KOTLIN_MEMBERS.contains(&format!("{}{descriptor}", function.name).as_str())
                })
                && (matches!(&function.return_type, Type::Param { .. })
                    || matches!(&function.return_type, Type::Flexible(lower, _)
                        if matches!(lower.as_ref(), Type::Param { .. })))
    )
}

/// A type without platform types: each flexible type is its lower bound.
// Derived from kotlinc 2.4.21 output (the approximation's source was not followed here): a public
// `val` or function whose inferred type is a platform type has a `@NotNull` type and its value is
// checked; an `internal` or `private` one keeps the platform type (`jvm15g9f`, `Recording`).
fn approximate_flexible(ty: Type) -> Type {
    // Only the type itself: its arguments stay platform types (`MutableIterator<String!>`, which the
    // metadata writes with `kotlin.jvm.PlatformType`).
    match ty {
        Type::Flexible(lower, _) => *lower,
        other => other,
    }
}

/// A loop being checked. `depth` is the number of flow levels below the loop: a flow in a lower level comes from before
/// the loop. `stored` are the locals the loop stores (or declares), so far; `early` are the locals read with a flow from
/// before the loop, before they were stored. A loop's back edge merges a local's value at its head, so a local that is
/// in both is read with a value the loop changes, which kotlinc does not fold or smart cast (row 15u36b).
#[derive(Debug, Default)]
pub struct LoopFlow {
    pub depth: usize,
    pub stored: std::collections::HashSet<LocalId>,
    pub early: Vec<LocalId>,
}

/// Whether a delegate is `Delegates.observable(x)` or `vetoable(x)` with one initial value, whose type argument
/// is inferred from the property's declared type, not from the value (rows 15r44a1a2e, 15r44a1a2b1: `observable(1)`
/// of a `Byte` is a `Byte`, `observable("x")` of an `Any` is an `ObservableProperty<Object>`).
pub(crate) fn is_observable_call(delegate: &kt_parse::ast::Expr) -> bool {
    use kt_parse::ast::Expr as Ast;
    let Ast::Call {
        callee, arguments, ..
    } = delegate
    else {
        return false;
    };
    let Ast::Member { receiver, name, .. } = &**callee else {
        return false;
    };
    matches!(&**receiver, Ast::Name { name: owner, .. } if owner == "Delegates")
        && (name == "observable" || name == "vetoable")
        && matches!(arguments.as_slice(), [argument] if argument.name.is_none())
}

/// Whether a delegate is `Delegates.notNull()` with no argument: its type argument is inferred from the property's
/// declared type, as `observable`'s is (row 15r44a1a2d2a).
pub(crate) fn is_not_null_call(delegate: &kt_parse::ast::Expr) -> bool {
    use kt_parse::ast::Expr as Ast;
    let Ast::Call {
        callee, arguments, ..
    } = delegate
    else {
        return false;
    };
    let Ast::Member { receiver, name, .. } = &**callee else {
        return false;
    };
    matches!(&**receiver, Ast::Name { name: owner, .. } if owner == "Delegates")
        && name == "notNull"
        && arguments.is_empty()
}

/// Whether a delegate expression is a call of `lazy` (row 15u35a5: its declared type is the `Lazy`'s type argument).
pub(crate) fn is_lazy_call(delegate: &kt_parse::ast::Expr) -> bool {
    matches!(delegate, kt_parse::ast::Expr::Call { callee, .. }
        if matches!(&**callee, kt_parse::ast::Expr::Name { name, .. } if name == "lazy"))
}

/// Whether a delegate expression is a call of `Delegates.observable` or `Delegates.vetoable`, the inline
/// functions that kotlinc copies into the class (row 15r44a1a2).
pub(crate) fn is_delegates_inline(delegate: &Expr<'_>) -> bool {
    matches!(
        delegate,
        Expr::Call { function, .. }
            if (function.name == "observable" || function.name == "vetoable")
                && matches!(&function.owner, Owner::Class(owner)
                    if owner.package == "kotlin.properties" && owner.relative == "Delegates")
    )
}

/// Whether a delegate expression is a call of `Delegates.notNull`, which is not inline: its `ReadWriteProperty` is
/// a plain object (row 15r44a1a2d2a).
pub(crate) fn is_delegates_not_null(delegate: &Expr<'_>) -> bool {
    matches!(
        delegate,
        Expr::Call { function, .. }
            if function.name == "notNull"
                && matches!(&function.owner, Owner::Class(owner)
                    if owner.package == "kotlin.properties" && owner.relative == "Delegates")
    )
}

/// Whether `constructor` is the constructor of `Array` or of a primitive array, whose `init` argument
/// is inlined into a loop (`IntArray(3) { .. }`).
fn is_array_init_constructor(constructor: &FunctionSymbol<'_>) -> bool {
    let Owner::Class(class) = &constructor.owner else {
        return false;
    };
    matches!(
        class.internal_name().as_str(),
        "kotlin/Array"
            | "kotlin/IntArray"
            | "kotlin/LongArray"
            | "kotlin/ShortArray"
            | "kotlin/ByteArray"
            | "kotlin/CharArray"
            | "kotlin/BooleanArray"
            | "kotlin/FloatArray"
            | "kotlin/DoubleArray"
    )
}
