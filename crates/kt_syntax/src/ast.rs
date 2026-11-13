/// A parsed file: its top-level functions in declaration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// The package named by the `package` line, in dotted form. Empty for the default package.
    pub package: String,
    pub imports: Vec<Import>,
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub type_aliases: Vec<TypeAlias>,
}

/// A top-level `typealias name = target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAlias {
    pub name: String,
    pub target: String,
    pub line: u32,
}

/// An `import` line. `name` is `None` for a star import, which brings every declaration of the
/// package into scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub package: String,
    pub name: Option<String>,
    pub line: u32,
}

/// A class with a primary constructor and member functions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub name: String,
    /// Declared with `interface`: its member functions are abstract, unless they have a body.
    pub interface: bool,
    /// Declared `abstract`: not instantiable, with members that may have no body.
    pub abstract_class: bool,
    /// Declared with `object`: a class with one instance, which is `INSTANCE`.
    pub object: bool,
    /// The `companion object` of the class, which is a class of its own named `Outer$Companion`.
    pub companion_object: Option<Box<Class>>,
    /// Declared as a `companion object`, whose name is `Outer$Companion`.
    pub companion: bool,
    /// The entries of an `enum class`, in order. `None` for other classes.
    pub enum_entries: Option<Vec<String>>,
    /// Declared with `open`, so that other classes may extend it.
    pub open: bool,
    /// Declared with `data`, which generates `componentN`, `copy`, `toString`, `hashCode` and
    /// `equals` from the primary constructor's properties.
    pub data: bool,
    /// Declared with `sealed`: it cannot be instantiated, and its subclasses are known to the metadata.
    pub sealed: bool,
    /// Parameters of the primary constructor, in declaration order.
    pub parameters: Vec<Parameter>,
    /// The superclass and the arguments of its constructor call, if the class extends one.
    pub superclass: Option<SuperCall>,
    pub methods: Vec<Function>,
    /// Line of the `class` keyword.
    pub line: u32,
    /// Line of the closing brace.
    pub end_line: u32,
}

/// The superclass named after `:` in a class header, with the arguments of its constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuperCall {
    pub name: String,
    pub args: Vec<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    /// The type parameters of a generic function, such as `T` in `fun <T> first(...)`.
    pub type_params: Vec<String>,
    /// Declared with `open`.
    pub open: bool,
    /// Declared with `override`.
    pub overrides: bool,
    /// Declared with `inline`, so that calls with a lambda literal are expanded in place.
    pub inline: bool,
    /// Declared `private` or `internal`, or neither, which is public.
    pub visibility: Visibility,
    /// A member of an interface without a body, which is abstract.
    pub abstract_member: bool,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<String>,
    /// The typealias that the declared return type names, if any. `return_type` is then its target.
    pub return_alias: Option<String>,
    pub body: Vec<Statement>,
    /// Line of the `fun` keyword.
    pub line: u32,
    /// Line of the closing brace.
    pub end_line: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Public,
    Internal,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub type_name: String,
    /// The typealias that the declared type names, if any. `type_name` is then its target.
    pub alias: Option<String>,
    /// Declared `vararg`: the parameter is an array of the declared type, which is `String` here.
    pub vararg: bool,
    /// A `val` parameter of a primary constructor, which is also a property.
    pub property: bool,
    /// The literal after `=` that the parameter takes when a call leaves it out.
    pub default: Option<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    /// An expression evaluated for its effect, such as a call.
    Expr { expr: Expr, line: u32 },
    /// `return` with an optional value.
    /// `line` is where the value starts. `end_line` is the line of the `return` instruction, which
    /// is the line of the last token of the value.
    Return {
        value: Option<Expr>,
        line: u32,
        end_line: u32,
    },
    /// `if (condition) { ... } else { ... }`; the else block is optional.
    If {
        condition: Condition,
        then_body: Vec<Statement>,
        else_body: Option<Vec<Statement>>,
        line: u32,
    },
    /// `val name = value` or `var name = value`.
    Local {
        name: String,
        mutable: bool,
        value: Expr,
        line: u32,
    },
    /// `name = value` for a `var`.
    Assign {
        name: String,
        value: Expr,
        line: u32,
    },
    /// `while (condition) { ... }`.
    While {
        condition: Condition,
        body: Vec<Statement>,
        line: u32,
    },
    /// `for (name in from..to) { ... }`, with inclusive bounds. The end is an integer literal or a
    /// name.
    For {
        name: String,
        from: Expr,
        to: Expr,
        body: Vec<Statement>,
        line: u32,
    },
    /// `when (subject) { ... }` as a statement.
    When(When),
    /// `break` out of the innermost loop.
    Break { line: u32 },
    /// `continue` with the next iteration of the innermost loop.
    Continue { line: u32 },
}

/// A `when` over an `Int` subject: a name, compared with constants in the branches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct When {
    pub subject: String,
    pub branches: Vec<WhenBranch>,
    /// The `else` branch. It has no conditions.
    pub else_branch: Option<WhenBranch>,
    pub line: u32,
    /// Line of the closing brace.
    pub end_line: u32,
}

/// A branch of a `when`: the constants it matches, and its body. A body that is a single
/// expression is its `value`; a block or a statement such as `return` is its `body`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhenBranch {
    pub conditions: Vec<Expr>,
    pub body: Vec<Statement>,
    pub value: Option<Expr>,
    pub line: u32,
}

/// A condition of an `if` or `while`: comparisons of `Int` values and `Boolean` values, combined
/// with `!`, `&&` and `||`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    Compare(Comparison),
    /// A `Boolean` value, such as a parameter or `true`.
    Truth {
        value: Expr,
        line: u32,
    },
    Not(Box<Condition>),
    And(Box<Condition>, Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
}

/// A comparison of two `Int` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub op: CompareOp,
    pub left: Expr,
    pub right: Expr,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// A string literal without templates.
    String(String),
    /// A string literal with `$name` templates; it has at least one name part.
    Template(Vec<Part>),
    /// An integer literal.
    Int(i32),
    /// A `Boolean` literal, `true` or `false`.
    Bool(bool),
    /// A `Char` literal.
    Char(char),
    /// A reference to a parameter of the enclosing function.
    Name(String),
    /// The `null` literal.
    Null,
    /// `receiver.name`, a property without arguments.
    Property {
        receiver: Box<Expr>,
        name: String,
        line: u32,
    },
    /// `receiver.name(args)`.
    Member {
        receiver: Box<Expr>,
        name: String,
        args: Vec<Expr>,
        line: u32,
    },
    /// `left ?: right`.
    Elvis {
        left: Box<Expr>,
        right: Box<Expr>,
        line: u32,
    },
    /// `expr!!`.
    NotNull { expr: Box<Expr>, line: u32 },
    /// `when (subject) { ... }` as an expression, whose branches all have values.
    When(Box<When>),
    /// `super.name(args)`, a call of the superclass's member function on `this`.
    SuperCall {
        name: String,
        args: Vec<Expr>,
        line: u32,
    },
    /// A call to a function of the same file or to `println`.
    Call(Call),
    /// A comparison or `!`, `&&`, `||` used as a value: a `Boolean` made from a condition.
    Test(Box<Condition>),
    /// `is Class`, which is only a condition of a `when` branch: it tests the subject's class.
    Is { class: String, line: u32 },
    /// A lambda literal, such as `{ println("hi") }` or `{ it + 1 }`. Its `parameter` is the name of
    /// its one parameter, if it has one.
    Lambda {
        parameter: Option<String>,
        body: Vec<Statement>,
        line: u32,
        end_line: u32,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        line: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub callee: String,
    /// The explicit type arguments of the call, such as `String` in `emptyList<String>()`.
    pub type_args: Vec<String>,
    pub args: Vec<Expr>,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// A piece of a string literal: literal text, or a `$name` reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Name(String),
}
