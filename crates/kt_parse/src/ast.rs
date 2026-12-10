//! The syntax tree of a Kotlin file: every construct that the parser accepts.
//!
//! Each node keeps the line it starts on, which line numbers in the class files come from.

/// A source file.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub annotations: Vec<Annotation>,
    /// The package, in parts (`org.http4k.core` is `["org", "http4k", "core"]`). Empty for none.
    pub package: Vec<String>,
    pub imports: Vec<Import>,
    pub declarations: Vec<Declaration>,
}

/// An `import` line: a path, `*` for every member of the path, or an `as` alias.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub path: Vec<String>,
    pub star: bool,
    pub alias: Option<String>,
    pub line: u32,
}

/// The modifiers and annotations in front of a declaration, a parameter or a type.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Modifiers {
    /// Modifier keywords in source order, such as `private`, `data`, `override`, `vararg`.
    pub keywords: Vec<String>,
    pub annotations: Vec<Annotation>,
}

impl Modifiers {
    pub fn has(&self, keyword: &str) -> bool {
        self.keywords.iter().any(|k| k == keyword)
    }
}

/// An annotation such as `@JvmName("x")` or `@get:JvmStatic`.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    /// The use-site target, such as `get` in `@get:JvmName`.
    pub target: Option<String>,
    pub ty: TypeRef,
    pub arguments: Vec<Argument>,
    pub line: u32,
}

impl Annotation {
    /// The simple name of the annotation class (`JvmName` for `@kotlin.jvm.JvmName("x")`).
    pub fn simple_name(&self) -> Option<&str> {
        match &self.ty {
            TypeRef::Named { parts, .. } => parts.last().map(|part| part.name.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Declaration {
    Class(Box<ClassDeclaration>),
    Function(Box<FunctionDeclaration>),
    Property(Box<PropertyDeclaration>),
    TypeAlias(Box<TypeAliasDeclaration>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    /// An `object` declaration, or a `companion object` (which has the `companion` modifier).
    Object,
}

/// A class, interface or object declaration. `enum`, `data`, `sealed`, `fun` (for `fun interface`)
/// and the other kinds are modifiers.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassDeclaration {
    pub modifiers: Modifiers,
    pub kind: ClassKind,
    /// `None` for an unnamed `companion object`.
    pub name: Option<String>,
    pub type_parameters: Vec<TypeParameter>,
    pub primary_constructor: Option<PrimaryConstructor>,
    pub supertypes: Vec<Supertype>,
    pub constraints: Vec<TypeConstraint>,
    pub body: Option<ClassBody>,
    pub line: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrimaryConstructor {
    pub modifiers: Modifiers,
    pub parameters: Vec<Parameter>,
    pub line: u32,
    pub end_line: u32,
}

/// An entry of a class's supertype list: a type, with constructor arguments for a superclass, or
/// with `by` and the delegate for an interface implemented by delegation.
#[derive(Debug, Clone, PartialEq)]
pub struct Supertype {
    pub ty: TypeRef,
    pub arguments: Option<Vec<Argument>>,
    pub delegate: Option<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassBody {
    pub enum_entries: Vec<EnumEntry>,
    pub members: Vec<Member>,
    /// The line of the closing `}`.
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumEntry {
    pub annotations: Vec<Annotation>,
    pub name: String,
    pub arguments: Option<Vec<Argument>>,
    pub body: Option<ClassBody>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Member {
    Declaration(Declaration),
    /// An `init { ... }` block.
    Initializer(Block),
    SecondaryConstructor(Box<SecondaryConstructor>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryConstructor {
    pub modifiers: Modifiers,
    pub parameters: Vec<Parameter>,
    /// The delegation call: `this(...)` or `super(...)`, when written.
    pub delegation: Option<ConstructorDelegation>,
    pub body: Option<Block>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstructorDelegation {
    /// `true` for `this(...)`, `false` for `super(...)`.
    pub this: bool,
    pub arguments: Vec<Argument>,
    pub line: u32,
    /// The line of the closing parenthesis, where the constructor returns.
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeParameter {
    pub modifiers: Modifiers,
    pub name: String,
    pub bound: Option<TypeRef>,
    pub line: u32,
}

/// A `where T : Bound` constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeConstraint {
    pub name: String,
    pub bound: TypeRef,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDeclaration {
    pub modifiers: Modifiers,
    pub type_parameters: Vec<TypeParameter>,
    pub receiver: Option<TypeRef>,
    /// `None` for an anonymous function (`fun(x: Int) = x`).
    pub name: Option<String>,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<TypeRef>,
    pub constraints: Vec<TypeConstraint>,
    pub body: Option<FunctionBody>,
    pub line: u32,
    /// The index of the `fun` token in the file's tokens: declarations on one line are ordered by it.
    pub order: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FunctionBody {
    Block(Block),
    Expression(Expr),
}

/// A value parameter of a function or constructor. `val`/`var` make a constructor parameter a
/// property.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub modifiers: Modifiers,
    /// `Some(false)` for `val`, `Some(true)` for `var`, `None` for neither.
    pub property: Option<bool>,
    pub name: String,
    pub ty: Option<TypeRef>,
    pub default: Option<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyDeclaration {
    pub modifiers: Modifiers,
    /// `true` for `var`.
    pub mutable: bool,
    pub type_parameters: Vec<TypeParameter>,
    pub receiver: Option<TypeRef>,
    pub name: String,
    pub ty: Option<TypeRef>,
    pub constraints: Vec<TypeConstraint>,
    pub initializer: Option<Expr>,
    pub delegate: Option<Expr>,
    pub getter: Option<Accessor>,
    pub setter: Option<Accessor>,
    pub line: u32,
    /// The index of the `val` or `var` token in the file's tokens: declarations on one line are ordered by it.
    pub order: u32,
    pub end_line: u32,
}

/// A property's `get` or `set`, with or without a body.
#[derive(Debug, Clone, PartialEq)]
pub struct Accessor {
    pub modifiers: Modifiers,
    /// The parameter of a setter, such as `value` in `set(value) { ... }`.
    pub parameter: Option<Parameter>,
    pub return_type: Option<TypeRef>,
    pub body: Option<FunctionBody>,
    pub line: u32,
    /// The line of the last token of the accessor (the end of an expression body).
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeAliasDeclaration {
    pub modifiers: Modifiers,
    pub name: String,
    pub type_parameters: Vec<TypeParameter>,
    pub ty: TypeRef,
    pub line: u32,
}

/// A type as written.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeRef {
    /// A class or type parameter name with its qualifier parts, such as `Map.Entry<K, V>`: each part
    /// has its own type arguments.
    Named {
        parts: Vec<TypePart>,
        nullable: bool,
        line: u32,
    },
    /// A function type, such as `Request.(String) -> Response?`.
    Function {
        modifiers: Modifiers,
        receiver: Option<Box<TypeRef>>,
        parameters: Vec<FunctionTypeParameter>,
        result: Box<TypeRef>,
        nullable: bool,
        line: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypePart {
    pub name: String,
    pub arguments: Vec<TypeArgument>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeArgument {
    Star,
    Type {
        /// `in`, `out` or neither.
        variance: Option<String>,
        ty: TypeRef,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionTypeParameter {
    pub name: Option<String>,
    pub ty: TypeRef,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub line: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Declaration(Declaration),
    /// `val (a, b) = pair`.
    Destructuring {
        mutable: bool,
        names: Vec<Option<String>>,
        value: Expr,
        line: u32,
    },
    Expression(Expr),
    Assignment {
        /// `=`, `+=`, `-=`, `*=`, `/=` or `%=`.
        operator: String,
        target: Expr,
        value: Expr,
        line: u32,
    },
    For {
        label: Option<String>,
        /// The loop variable, or the names of a destructuring loop variable.
        variable: LoopVariable,
        iterable: Expr,
        body: Box<Expr>,
        line: u32,
    },
    While {
        label: Option<String>,
        condition: Expr,
        body: Box<Expr>,
        line: u32,
    },
    DoWhile {
        label: Option<String>,
        body: Box<Expr>,
        condition: Expr,
        line: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoopVariable {
    Name { name: String, ty: Option<TypeRef> },
    Destructuring(Vec<Option<String>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    pub name: Option<String>,
    /// `*` in front of an array passed to a `vararg` parameter.
    pub spread: bool,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StringPart {
    Text(String),
    /// `$name` or `${expr}`.
    Expression(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    pub label: Option<String>,
    pub parameters: Vec<LambdaParameter>,
    /// Whether the lambda declares its parameters with `->`, possibly none (`{ -> }`).
    pub has_arrow: bool,
    pub body: Block,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LambdaParameter {
    Name { name: String, ty: Option<TypeRef> },
    Destructuring(Vec<Option<String>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WhenEntry {
    /// The conditions; empty for `else`.
    pub conditions: Vec<WhenCondition>,
    pub body: Expr,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WhenCondition {
    Expression(Expr),
    In { negated: bool, range: Expr },
    Is { negated: bool, ty: TypeRef },
}

#[derive(Debug, Clone, PartialEq)]
pub enum WhenSubject {
    Expression(Expr),
    /// `when (val x = f())`.
    Variable {
        name: String,
        ty: Option<TypeRef>,
        value: Expr,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Catch {
    pub name: String,
    pub ty: TypeRef,
    pub body: Block,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Integer {
        text: String,
        line: u32,
    },
    Real {
        text: String,
        line: u32,
    },
    /// A `Char`: one UTF-16 code unit.
    Char {
        value: u16,
        line: u32,
    },
    Boolean {
        value: bool,
        line: u32,
    },
    Null {
        line: u32,
    },
    String {
        parts: Vec<StringPart>,
        raw: bool,
        line: u32,
    },
    Name {
        name: String,
        line: u32,
    },
    This {
        label: Option<String>,
        line: u32,
    },
    Super {
        label: Option<String>,
        ty: Option<TypeRef>,
        line: u32,
    },
    Parenthesized(Box<Expr>),
    Call {
        callee: Box<Expr>,
        type_arguments: Vec<TypeArgument>,
        arguments: Vec<Argument>,
        /// The lambda written after the parentheses, or instead of them.
        trailing_lambda: Option<Box<Lambda>>,
        /// Whether the call has parentheses: `Foo<Bar>` alone (as in `Foo<Bar>::class`) has none.
        parenthesized: bool,
        line: u32,
        end_line: u32,
    },
    Index {
        receiver: Box<Expr>,
        indices: Vec<Expr>,
        line: u32,
    },
    /// `a.b` or `a?.b`. A call `a.b(x)` is a `Call` whose callee is a `Member`.
    Member {
        receiver: Box<Expr>,
        name: String,
        safe: bool,
        line: u32,
    },
    Prefix {
        /// `-`, `+`, `!`, `++` or `--`.
        operator: String,
        operand: Box<Expr>,
        line: u32,
    },
    Postfix {
        /// `++`, `--` or `!!`.
        operator: String,
        operand: Box<Expr>,
        line: u32,
    },
    Binary {
        /// The operator as written, such as `+`, `==`, `&&`, `?:`, `..`, `in`, `!in`, or the name of
        /// an infix function (`to`, `and`).
        operator: String,
        left: Box<Expr>,
        right: Box<Expr>,
        line: u32,
    },
    Is {
        value: Box<Expr>,
        negated: bool,
        ty: TypeRef,
        line: u32,
    },
    As {
        value: Box<Expr>,
        safe: bool,
        ty: TypeRef,
        line: u32,
    },
    Lambda(Box<Lambda>),
    AnonymousFunction(Box<FunctionDeclaration>),
    Object {
        supertypes: Vec<Supertype>,
        body: Option<ClassBody>,
        line: u32,
    },
    If {
        condition: Box<Expr>,
        then: Box<Expr>,
        otherwise: Option<Box<Expr>>,
        line: u32,
    },
    When {
        subject: Option<Box<WhenSubject>>,
        entries: Vec<WhenEntry>,
        line: u32,
        end_line: u32,
    },
    Try {
        body: Block,
        catches: Vec<Catch>,
        finally: Option<Block>,
        line: u32,
    },
    Throw {
        value: Box<Expr>,
        line: u32,
    },
    Return {
        label: Option<String>,
        value: Option<Box<Expr>>,
        line: u32,
    },
    Break {
        label: Option<String>,
        line: u32,
    },
    Continue {
        label: Option<String>,
        line: u32,
    },
    /// `::f`, `Type::f`, `value::f`.
    CallableReference {
        receiver: Option<Box<Expr>>,
        name: String,
        line: u32,
    },
    /// `Type::class`, `value::class`.
    ClassLiteral {
        receiver: Box<Expr>,
        line: u32,
    },
    /// A label definition in front of an expression, such as `loop@ for (...)`.
    Labeled {
        label: String,
        value: Box<Expr>,
        line: u32,
    },
    Annotated {
        annotations: Vec<Annotation>,
        value: Box<Expr>,
    },
    /// A block used as an expression: a branch of `if` or `when`, or a loop body.
    Block(Block),
    /// A statement used where an expression is expected, such as an assignment in a `when` branch
    /// or a loop as a branch body.
    Statement(Box<Statement>),
}

impl Expr {
    /// The line the expression starts on.
    pub fn line(&self) -> u32 {
        match self {
            Expr::Integer { line, .. }
            | Expr::Real { line, .. }
            | Expr::Char { line, .. }
            | Expr::Boolean { line, .. }
            | Expr::Null { line }
            | Expr::String { line, .. }
            | Expr::Name { line, .. }
            | Expr::This { line, .. }
            | Expr::Super { line, .. }
            | Expr::Call { line, .. }
            | Expr::Index { line, .. }
            | Expr::Member { line, .. }
            | Expr::Prefix { line, .. }
            | Expr::Postfix { line, .. }
            | Expr::Binary { line, .. }
            | Expr::Is { line, .. }
            | Expr::As { line, .. }
            | Expr::Object { line, .. }
            | Expr::If { line, .. }
            | Expr::When { line, .. }
            | Expr::Try { line, .. }
            | Expr::Throw { line, .. }
            | Expr::Return { line, .. }
            | Expr::Break { line, .. }
            | Expr::Continue { line, .. }
            | Expr::CallableReference { line, .. }
            | Expr::ClassLiteral { line, .. }
            | Expr::Labeled { line, .. } => *line,
            Expr::Parenthesized(inner) => inner.line(),
            Expr::Lambda(lambda) => lambda.line,
            Expr::AnonymousFunction(function) => function.line,
            Expr::Annotated { value, .. } => value.line(),
            Expr::Block(block) => block.line,
            Expr::Statement(statement) => match statement.as_ref() {
                Statement::Expression(expr) => expr.line(),
                Statement::Declaration(_) => 0,
                Statement::Destructuring { line, .. }
                | Statement::Assignment { line, .. }
                | Statement::For { line, .. }
                | Statement::While { line, .. }
                | Statement::DoWhile { line, .. } => *line,
            },
        }
    }
}
