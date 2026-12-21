//! The typed tree: the result of checking a body. Every call is bound to its symbol, every
//! expression has its type, and implicit receivers and smart casts are explicit. It plays the role
//! of FIR after body resolution; `fir2ir`'s shapes (temporaries for safe calls, `for` loops over
//! iterators, ...) are built from it in the next layer.

use std::rc::Rc;

use crate::names::ClassId;
use crate::symbols::{FunctionSymbol, PropertySymbol};
use crate::types::Type;

/// A local variable, parameter or temporary, by index in its function's table.
pub type LocalId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Val,
    Var,
    Parameter,
    /// The value of a `when` subject, `val` in `when (val x = ...)`, or a temporary.
    Temporary,
    CatchParameter,
    LoopVariable,
}

#[derive(Debug, Clone)]
pub struct Local {
    pub name: String,
    pub ty: Type,
    pub kind: LocalKind,
    pub line: u32,
    /// A `var` that a non-inline closure captures and that is kept in a `kotlin/jvm/internal/Ref`
    /// cell (row 15r44g). Set by `captures::refuse_shared_writes`.
    pub shared: bool,
    /// A `var` read or written inside an inlined lambda (its body is part of the code around it), declared
    /// outside it. kotlinc zero-initializes it before its initializer, and writes its `Ref` class in the
    /// `InnerClasses` (row 15r44c1). Set by `captures::refuse_shared_writes`.
    pub inline_referenced: bool,
    /// The value a `val` is known to hold from its initializer: `Some(true)` for the `null` literal, `Some(false)`
    /// for a `String` literal (not null). A safe access on it is folded (row 15u14a5a1). Not set for a `var`.
    pub known_null: Option<bool>,
    /// Whether a `var` is initialized with the `null` literal: its representation is boxed, from its start, whatever
    /// the flow says later (a loop forgets the flow of the locals it assigns; row 15u36b).
    pub start_null: bool,
    /// A `lateinit var` local (row 15u40k): its reads are checked against `null` as kotlinc's
    /// `LateinitLowering` does, and its flow decides which read keeps the check (`code.rs`, `load_local`).
    pub lateinit: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Int(i32),
    Long(i64),
    Short(i16),
    Byte(i8),
    Double(f64),
    Float(f32),
    Char(u16),
    String(String),
    Boolean(bool),
    Null,
}

/// What `this` refers to: the instance of a class, or the extension receiver of a function or
/// lambda (by its key in the checker).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ThisTarget {
    Class(ClassId),
    /// The extension receiver of the function or lambda with this key.
    Receiver(u32),
}

/// A property access target.
#[derive(Clone)]
pub enum PropertyTarget<'a> {
    Property(Rc<PropertySymbol<'a>>),
    /// A Java getter seen as a property (`uri.path` for `getPath()`), with its setter if any.
    JavaAccessor {
        getter: Rc<FunctionSymbol<'a>>,
        setter: Option<Rc<FunctionSymbol<'a>>>,
    },
}

#[derive(Clone)]
pub enum Argument<'a> {
    Value(Expr<'a>),
    /// The arguments of a `vararg` parameter; spread arguments are marked.
    /// The elements of a `vararg`, and the element type that the call inferred for it.
    Vararg(Vec<(bool, Expr<'a>)>, Option<Type>),
    /// A parameter left to its default value.
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeOperator {
    Is,
    NotIs,
    As,
    SafeAs,
    /// A smart cast: the value is known to have the type.
    SmartCast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqualityOperator {
    Equals,
    NotEquals,
    Identity,
    NotIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonOperator {
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

#[derive(Clone)]
pub struct WhenBranch<'a> {
    /// The conditions as Boolean expressions (a subject's `is`/`in`/value conditions are already
    /// expressed on the subject's temporary). Empty for `else`.
    pub conditions: Vec<Expr<'a>>,
    pub body: Expr<'a>,
    pub line: u32,
}

#[derive(Clone)]
pub struct Catch<'a> {
    pub parameter: LocalId,
    pub ty: Type,
    pub body: Expr<'a>,
    pub line: u32,
}

/// A function body, lambda or anonymous function after checking.
#[derive(Clone)]
pub struct Body<'a> {
    pub locals: Vec<Local>,
    pub parameters: Vec<LocalId>,
    /// The default value of each parameter, in order, for the parameters that have one.
    pub defaults: Vec<Option<Expr<'a>>>,
    pub body: Option<Expr<'a>>,
    /// The key of the function's extension receiver, which its `this` refers to (`ThisTarget::Receiver`).
    pub receiver_key: Option<u32>,
    /// The key of the function's return target: a `return` of the function, or of a lambda inside it that
    /// returns from it, names it.
    pub return_key: Option<u32>,
}

/// A value that a lambda or an anonymous object takes from the code around it: a local, by value,
/// or the `this` of the enclosing class.
#[derive(Clone)]
pub enum Capture {
    Local {
        id: LocalId,
        name: String,
        ty: Type,
        /// The local is a `var` kept in a `Ref` cell that the closure takes, not its value (row 15r44g3):
        /// a `var` of a kind with a cell (`captures::ref_cell`), captured by a non-inline closure.
        shared: bool,
    },
    This,
    /// The extension receiver of the function or lambda with this key, which the body names as
    /// `this@name`.
    Receiver {
        key: u32,
        ty: Type,
    },
}

#[derive(Clone)]
pub struct Lambda<'a> {
    /// The key that `ThisTarget::Receiver` and returns to this lambda refer to.
    pub key: u32,
    pub parameters: Vec<LocalId>,
    pub receiver: Option<Type>,
    pub return_type: Type,
    /// The function type of the lambda.
    pub ty: Type,
    pub body: Box<Expr<'a>>,
    pub line: u32,
    pub captures: Vec<Capture>,
    /// The local functions the body calls, by key (see `captures::Captures`): the lowering takes the
    /// values of a recursive one's closure from the function, which is checked after the lambda.
    pub local_calls: Vec<u32>,
    /// The classes whose `this` the body uses, in the order met (`None` for a use through a closure
    /// whose class is not known: a local function's or an anonymous object's).
    pub this_classes: Vec<Option<ClassId>>,
    /// Whether the lambda stands for a reference to a function (`f::g`), which has no lines of its own.
    pub from_reference: bool,
    /// The abstract method of the functional interface that the lambda is converted to, when it is
    /// not a function type (`Filter { ... }`).
    pub sam: Option<(ClassId, Rc<FunctionSymbol<'a>>)>,
    /// The SAM conversion goes through a function value: the lambda is a `FunctionN`, which a
    /// wrapper method adapts to the interface (a lambda given to a JDK member of a mapped collection
    /// class, `keys.removeIf { }`).
    pub sam_via_function: bool,
    /// The SAM is a Java interface whose type has an `in` projection (`Comparator<in T>`), as `sortedWith`'s
    /// (`check/call.rs`).
    pub sam_in_projection: bool,
    /// The checker's number for this lambda's SAM conversion (`Checker::next_call_site`), keying its marks
    /// (`check/call.rs:call_key`); 0 for a lambda that is not converted there.
    pub site: u32,
    /// Source-order 1-based local-class number within the enclosing function (`$1`, `$2`, ...),
    /// shared with anonymous objects and callable references (`0` when nested or outside a function).
    pub local_number: u32,
    /// Source-order 0-based lambda ordinal within the enclosing function (`$lambda$0`, ...),
    /// assigned defaults-first then body (`None` when nested or outside a function).
    pub lambda_ordinal: Option<u32>,
    /// The names between the enclosing scope and `local_number` in the class name kotlinc invents for
    /// the lambda (`g` in `MainKt$f$g$1` for `val g = { ... }`, `1` for a lambda in the body of
    /// lambda `$1`), joined with `$`; empty when the lambda is directly in its scope.
    pub local_path: String,
    /// The function that the lambda is an argument of, which names its receiver parameter (`$this$apply`);
    /// `None` for a lambda that is not an argument of a call (`<this>`).
    pub receiver_name: Option<String>,
}

#[derive(Clone)]
pub enum CallableTarget<'a> {
    Function(Rc<FunctionSymbol<'a>>),
    Property(Rc<PropertySymbol<'a>>),
    Constructor(Rc<FunctionSymbol<'a>>),
}

#[derive(Clone)]
pub enum Expr<'a> {
    Const {
        value: Constant,
        ty: Type,
        line: u32,
    },
    /// A string template: the parts in order (text parts are string constants).
    Template {
        parts: Vec<Expr<'a>>,
        line: u32,
    },
    GetLocal {
        id: LocalId,
        ty: Type,
        line: u32,
    },
    SetLocal {
        id: LocalId,
        value: Box<Expr<'a>>,
        line: u32,
    },
    This {
        target: ThisTarget,
        ty: Type,
        line: u32,
    },
    /// `super` as a dispatch receiver: `this` seen as the supertype, called non-virtually.
    Super {
        class: ClassId,
        ty: Type,
        line: u32,
    },
    /// The instance of an `object` or companion object. A companion is read from the `Companion`
    /// field of its outer class, which is `companion_of`.
    Object {
        class: ClassId,
        companion_of: Option<ClassId>,
        /// True when produced by an implicit enclosing object receiver (`square(n)` inside `object Shapes`),
        /// false when named explicitly (`BasicAuth(...)`).
        implicit: bool,
        ty: Type,
        line: u32,
    },
    EnumEntry {
        class: ClassId,
        name: String,
        ty: Type,
        line: u32,
    },
    Call {
        function: Rc<FunctionSymbol<'a>>,
        dispatch: Option<Box<Expr<'a>>>,
        extension: Option<Box<Expr<'a>>>,
        type_args: Vec<Type>,
        args: Vec<Argument<'a>>,
        /// `?.`: the call is skipped when the explicit receiver is `null`.
        safe: bool,
        /// The `contains` of an `in` or `!in` operator (kotlinc's origin `IN`/`NOT_IN`); an explicit `.contains(x)` is not.
        in_operator: bool,
        ty: Type,
        line: u32,
        end_line: u32,
        /// The checker's number for this call (`Checker::next_call_site`), unique among the calls of one
        /// checker: the checker's marks of a call are keyed by it. 0 for a call the checker does not mark.
        site: u32,
    },
    New {
        constructor: Rc<FunctionSymbol<'a>>,
        type_args: Vec<Type>,
        args: Vec<Argument<'a>>,
        ty: Type,
        line: u32,
        end_line: u32,
        /// The checker's number for this constructor call (see `Call::site`).
        site: u32,
        /// The outer instance of an inner class (`Outer(4).In()`, `In()` inside `Outer`), passed
        /// before the arguments (row 15u20).
        outer: Option<Box<Expr<'a>>>,
        /// The values a local class takes from its function (its captured locals, in the class's
        /// capture order), passed before the arguments (row 15u37d3). Empty for other classes.
        captured: Vec<Expr<'a>>,
    },
    GetProperty {
        property: PropertyTarget<'a>,
        dispatch: Option<Box<Expr<'a>>>,
        extension: Option<Box<Expr<'a>>>,
        safe: bool,
        ty: Type,
        line: u32,
    },
    /// `::name.isInitialized` (or `this::name.isInitialized`) of a `lateinit` property (row 15r19p).
    /// kotlinc reads the backing field and tests it against `null`, without the getter's exception.
    /// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/LateinitLowering.kt:LateinitLowering
    IsInitialized {
        property: PropertyTarget<'a>,
        dispatch: Option<Box<Expr<'a>>>,
        ty: Type,
        line: u32,
    },
    SetProperty {
        property: PropertyTarget<'a>,
        dispatch: Option<Box<Expr<'a>>>,
        extension: Option<Box<Expr<'a>>>,
        value: Box<Expr<'a>>,
        line: u32,
        /// `a?.p = v`: the receiver is tested for `null` first, and a `null` receiver stores nothing (row 15u41e3).
        safe: bool,
    },
    /// `a?.p op= v` (row 15u41e6): the receiver is tested for `null`, copied to the temporary `temp`, and the
    /// setter's receiver and the getter inside `value` both read `temp`. A `null` receiver stores nothing.
    SafeCompound {
        property: PropertyTarget<'a>,
        receiver: Box<Expr<'a>>,
        temp: LocalId,
        value: Box<Expr<'a>>,
        line: u32,
    },
    TypeOp {
        operator: TypeOperator,
        operand: Box<Expr<'a>>,
        target: Type,
        ty: Type,
        line: u32,
    },
    NotNull {
        operand: Box<Expr<'a>>,
        ty: Type,
        line: u32,
    },
    Elvis {
        left: Box<Expr<'a>>,
        right: Box<Expr<'a>>,
        ty: Type,
        line: u32,
    },
    Equality {
        operator: EqualityOperator,
        left: Box<Expr<'a>>,
        right: Box<Expr<'a>>,
        line: u32,
    },
    /// `a < b`: the `compareTo` call (or the operands of a primitive comparison) and the operator.
    Comparison {
        operator: ComparisonOperator,
        left: Box<Expr<'a>>,
        right: Box<Expr<'a>>,
        /// The `compareTo` function, when the operands are not primitives of the same type.
        compare_to: Option<Rc<FunctionSymbol<'a>>>,
        line: u32,
    },
    And {
        left: Box<Expr<'a>>,
        right: Box<Expr<'a>>,
        line: u32,
    },
    Or {
        left: Box<Expr<'a>>,
        right: Box<Expr<'a>>,
        line: u32,
    },
    If {
        condition: Box<Expr<'a>>,
        then: Box<Expr<'a>>,
        otherwise: Option<Box<Expr<'a>>>,
        ty: Type,
        line: u32,
    },
    When {
        /// The subject's temporary and its value.
        subject: Option<(LocalId, Box<Expr<'a>>)>,
        branches: Vec<WhenBranch<'a>>,
        ty: Type,
        /// Whether all cases are covered without `else` (sealed classes, enums, `Boolean`).
        exhaustive: bool,
        line: u32,
        /// The line of the closing brace.
        end_line: u32,
    },
    Try {
        body: Box<Expr<'a>>,
        catches: Vec<Catch<'a>>,
        finally: Option<Box<Expr<'a>>>,
        ty: Type,
        line: u32,
        /// The line of the closing `}` of the last block.
        end_line: u32,
    },
    Throw {
        value: Box<Expr<'a>>,
        line: u32,
    },
    /// A return from the function or lambda with this key.
    Return {
        target: u32,
        value: Option<Box<Expr<'a>>>,
        line: u32,
    },
    Break {
        loop_key: u32,
        line: u32,
    },
    Continue {
        loop_key: u32,
        line: u32,
    },
    Block {
        statements: Vec<Statement<'a>>,
        ty: Type,
        line: u32,
        end_line: u32,
    },
    Lambda(Rc<Lambda<'a>>),
    CallableReference {
        target: CallableTarget<'a>,
        bound: Option<Box<Expr<'a>>>,
        ty: Type,
        line: u32,
        /// Source-order 1-based local-class number within the enclosing function (`$1`, `$2`, ...),
        /// shared with anonymous objects and lambdas (`0` when nested or outside a function).
        local_number: u32,
        /// The names between the enclosing scope and `local_number` (`Lambda::local_path`).
        local_path: String,
        /// The Java functional interface and its abstract method, when the reference is given to a Java SAM
        /// parameter (`Thread(::run2)`), and whether the parameter type has an `in` projection (`Predicate<? super T>`).
        sam: Option<(ClassId, Rc<FunctionSymbol<'a>>, bool)>,
        /// Whether the reference given to that interface is a function value that a wrapper adapts (a
        /// mapped JDK member such as `Map.merge`), as a lambda is (`Lambda::sam_via_function`).
        via_function: bool,
    },
    /// `T::class`: the class, or the class of a bound value. `reified` is the name of a reified type
    /// parameter, whose class is the type argument of the call.
    ClassLiteral {
        class: Type,
        bound: Option<Box<Expr<'a>>>,
        reified: Option<String>,
        ty: Type,
        line: u32,
    },
    /// An object expression: an anonymous class and its instance.
    AnonymousObject {
        class: ClassId,
        ty: Type,
        line: u32,
        /// The line of the closing `}` of the object's body.
        end_line: u32,
        captures: Vec<Capture>,
        /// The superclass call arguments lifted out of the object (kotlinc's
        /// `AnonymousObjectSuperConstructorLowering`): each is a temporary of the enclosing block,
        /// passed to the constructor after the captured values, in order.
        super_params: Vec<(LocalId, Type)>,
    },
    /// `x++`, `--x`: the variable or property, the `inc`/`dec` function, and whether it is a prefix. A local
    /// delegated `var` (`var x by D()`) has a getter call as its target, and `setter` is its setter (row 15u35a1c).
    IncDec {
        target: Box<Expr<'a>>,
        function: Rc<FunctionSymbol<'a>>,
        prefix: bool,
        ty: Type,
        line: u32,
        setter: Option<Rc<FunctionSymbol<'a>>>,
    },
    /// `c?.n++`, `++c?.n`, `c?.n--`, `--c?.n` on an `Int` or `Long` property (row 15r44a2a): `target` is the safe
    /// property read, whose receiver is tested for `null` and copied to the temporary `temp`; the increment reads
    /// and writes the property on `temp`. `function` is the property type's `inc` or `dec`, `ty` the nullable value.
    SafeIncDec {
        target: Box<Expr<'a>>,
        temp: LocalId,
        function: Rc<FunctionSymbol<'a>>,
        prefix: bool,
        ty: Type,
        line: u32,
    },
    /// A delegate passed through its `provideDelegate` operator before its `getValue` (row 15h254d3): kotlinc stores the
    /// result in the `name$delegate` field or local. `function` is the operator (a member of the delegate's class, or an
    /// extension in scope), called with `this_ref` as `thisRef` and `$$delegatedProperties[index]` as the property.
    /// `ty` is the operator's return type, the type of the delegate that `getValue` is resolved on.
    ProvideDelegate {
        delegate: Box<Expr<'a>>,
        function: Rc<FunctionSymbol<'a>>,
        index: usize,
        this_ref: ProvideThis,
        ty: Type,
        line: u32,
    },
}

/// The `thisRef` argument of a `provideDelegate` call (row 15h254d3). Derived from kotlinc output: a property of a class
/// is `this`, an object's is its `INSTANCE`, a companion's is the outer class's `Companion` (the companion's own
/// `$$delegatedProperties`), a top-level property's and a local delegate's are `null`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProvideThis {
    Null,
    This,
    /// The object's `INSTANCE` (the code's class is the object).
    Object,
    /// The companion's `Companion` field of the code's class, with the companion's internal name.
    Companion(String),
}

/// The `getValue` or `setValue` of a user delegate of a local delegated property, with the index of the
/// property in the file facade's `$$delegatedProperties` (row 15u35a1).
#[derive(Clone)]
pub struct LocalAccessor<'a> {
    pub accessor: Rc<FunctionSymbol<'a>>,
    pub index: usize,
}

#[derive(Clone)]
pub enum Statement<'a> {
    Expr(Expr<'a>),
    /// A local class declaration: its class is checked before the function, and the declaration
    /// itself emits no code.
    LocalClass,
    /// `val`/`var` with its initializer.
    Local {
        id: LocalId,
        value: Option<Expr<'a>>,
        /// The declaration's line, which kotlinc marks again at the store of the value.
        line: u32,
    },
    /// The getter of a local delegated property (`val numbers by lazy { .. }`), written after the
    /// declaration of its hidden `numbers$delegate` local: a private static method that takes the
    /// `Lazy` and returns its value, which each read calls (row 15u35a). Its body is the back end's.
    DelegatedGetter {
        function: Rc<FunctionSymbol<'a>>,
        line: u32,
        /// The delegate's `getValue` of a user class (`var n by D()`), called with the property reference
        /// (row 15u35a1); `None` for `lazy`, whose getter calls the `Lazy`'s `getValue`.
        user: Option<LocalAccessor<'a>>,
        /// A `val` `Map` delegate: the getter reads the map through `MapsKt.getOrImplicitDefaultNullable`, with
        /// the property reference at this `$$delegatedProperties` index (row 15u35a1a).
        map: Option<usize>,
        /// A `Delegates.observable` `ReadWriteProperty` (row 15u35a1ab): the getter calls `getValue` through the
        /// interface, at this `$$delegatedProperties` index.
        interface: Option<usize>,
    },
    /// The setter of a local delegated `var` (row 15u35a1): a private static method that takes the delegate
    /// and the value, and calls the delegate's `setValue` with the property reference.
    DelegatedSetter {
        function: Rc<FunctionSymbol<'a>>,
        line: u32,
        /// The delegate's `setValue` of a user class (row 15u35a1); `None` for a `MutableMap` delegate.
        user: Option<LocalAccessor<'a>>,
        /// A `var` `MutableMap` delegate: the setter calls `Map.put` with the property's name, at this
        /// `$$delegatedProperties` index (row 15u35a1aa).
        map: Option<usize>,
        /// A `Delegates.observable` `ReadWriteProperty` (row 15u35a1ab): the setter calls `setValue` through the
        /// interface, at this `$$delegatedProperties` index.
        interface: Option<usize>,
    },
    /// `val (a, b) = value`: the temporary holding the value and the `componentN` calls on it.
    Destructuring {
        temporary: LocalId,
        value: Expr<'a>,
        components: Vec<(LocalId, Expr<'a>)>,
    },
    While {
        loop_key: u32,
        condition: Expr<'a>,
        body: Expr<'a>,
        line: u32,
    },
    DoWhile {
        loop_key: u32,
        body: Expr<'a>,
        condition: Expr<'a>,
        line: u32,
    },
    /// `for (x in iterable)`: the loop variable(s), and the `iterator`, `hasNext` and `next` calls.
    For {
        loop_key: u32,
        variable: LocalId,
        destructured: Vec<(LocalId, Expr<'a>)>,
        /// `for ((_, _) in ..)`: no component is read, the element is cast and popped (row 15u11d).
        discard: bool,
        iterable: Expr<'a>,
        iterator: Rc<FunctionSymbol<'a>>,
        has_next: Rc<FunctionSymbol<'a>>,
        next: Rc<FunctionSymbol<'a>>,
        body: Expr<'a>,
        line: u32,
    },
    /// A local function, with the values of the code around it that its body takes.
    Function {
        id: LocalId,
        function: Rc<FunctionSymbol<'a>>,
        body: Body<'a>,
        captures: Vec<Capture>,
    },
}

impl Expr<'_> {
    /// The line the expression starts on.
    pub fn line(&self) -> u32 {
        match self {
            Expr::Const { line, .. }
            | Expr::Template { line, .. }
            | Expr::GetLocal { line, .. }
            | Expr::SetLocal { line, .. }
            | Expr::This { line, .. }
            | Expr::Super { line, .. }
            | Expr::Object { line, .. }
            | Expr::EnumEntry { line, .. }
            | Expr::Call { line, .. }
            | Expr::New { line, .. }
            | Expr::GetProperty { line, .. }
            | Expr::IsInitialized { line, .. }
            | Expr::SetProperty { line, .. }
            | Expr::SafeCompound { line, .. }
            | Expr::TypeOp { line, .. }
            | Expr::NotNull { line, .. }
            | Expr::Elvis { line, .. }
            | Expr::Equality { line, .. }
            | Expr::Comparison { line, .. }
            | Expr::And { line, .. }
            | Expr::Or { line, .. }
            | Expr::If { line, .. }
            | Expr::When { line, .. }
            | Expr::Try { line, .. }
            | Expr::Throw { line, .. }
            | Expr::Return { line, .. }
            | Expr::Break { line, .. }
            | Expr::Continue { line, .. }
            | Expr::Block { line, .. }
            | Expr::CallableReference { line, .. }
            | Expr::ClassLiteral { line, .. }
            | Expr::AnonymousObject { line, .. }
            | Expr::IncDec { line, .. }
            | Expr::SafeIncDec { line, .. }
            | Expr::ProvideDelegate { line, .. } => *line,
            Expr::Lambda(lambda) => lambda.line,
        }
    }

    /// The type of the expression.
    pub fn ty(&self) -> Type {
        match self {
            Expr::Const { ty, .. }
            | Expr::GetLocal { ty, .. }
            | Expr::This { ty, .. }
            | Expr::Super { ty, .. }
            | Expr::Object { ty, .. }
            | Expr::EnumEntry { ty, .. }
            | Expr::Call { ty, .. }
            | Expr::New { ty, .. }
            | Expr::GetProperty { ty, .. }
            | Expr::IsInitialized { ty, .. }
            | Expr::TypeOp { ty, .. }
            | Expr::NotNull { ty, .. }
            | Expr::Elvis { ty, .. }
            | Expr::If { ty, .. }
            | Expr::When { ty, .. }
            | Expr::Try { ty, .. }
            | Expr::Block { ty, .. }
            | Expr::CallableReference { ty, .. }
            | Expr::ClassLiteral { ty, .. }
            | Expr::AnonymousObject { ty, .. }
            | Expr::IncDec { ty, .. }
            | Expr::SafeIncDec { ty, .. }
            | Expr::ProvideDelegate { ty, .. } => ty.clone(),
            Expr::Template { .. } => Type::string(),
            Expr::SetLocal { .. } | Expr::SetProperty { .. } | Expr::SafeCompound { .. } => {
                Type::unit()
            }
            Expr::Equality { .. }
            | Expr::Comparison { .. }
            | Expr::And { .. }
            | Expr::Or { .. } => Type::boolean(),
            Expr::Throw { .. }
            | Expr::Return { .. }
            | Expr::Break { .. }
            | Expr::Continue { .. } => Type::nothing(),
            Expr::Lambda(lambda) => lambda.ty.clone(),
        }
    }
}
