//! Lowers the parsed Kotlin AST to the JVM class file and metadata that kotlinc 2.4.21 writes for a
//! file facade.

use std::cell::RefCell;
use std::fmt;

use std::collections::HashSet;
use std::rc::Rc;

use kt_classfile::{
    AnnotationValue, Bootstrap, BootstrapArgument, ClassInfo, ClassWriter, Instruction, IntCompare,
    IntOp, Label, LocalVariable, MethodCode, MethodWriter, Op, VerificationType,
    kotlin_stratum_ranges, read_method_code, read_source_debug_extension, read_source_file,
};
use kt_library::{Jdk, Library};
use kt_metadata::{
    ABSTRACT_MODALITY, COMPANION_KIND, ConstructorSignature, DATA_CLASS, DEFAULT_FLAGS,
    ENUM_HAS_ENTRIES, ENUM_KIND, FUNCTION_FLAG_INLINE, FunctionSignature, INTERFACE_JVM_FLAGS,
    INTERFACE_KIND, LibraryType, METADATA_VERSION, OBJECT_KIND, OPEN_MODALITY, OPERATOR_FUNCTION,
    PARAMETER_DECLARES_DEFAULT, PRIVATE_VISIBILITY, PROTECTED_VISIBILITY, PropertySignature,
    RETURN_VALUE_STATUS, SEALED_MODALITY, SYNTHESIZED_MEMBER, TypeAliasSignature, ValueParameter,
    encode_class, encode_file_facade, serialize_module,
};
use kt_syntax::{
    BinaryOp, Call, Class, CompareOp, Comparison, Condition, Expr, File, Function, Import,
    Parameter, Part, Statement, SuperCall, Visibility, When, WhenBranch,
};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_PRIVATE: u16 = 0x0002;
const ACC_STATIC: u16 = 0x0008;
const ACC_FINAL: u16 = 0x0010;
const ACC_SUPER: u16 = 0x0020;
const ACC_SYNTHETIC: u16 = 0x1000;
const ACC_ABSTRACT: u16 = 0x0400;
const ACC_INTERFACE: u16 = 0x0200;
const DEFAULT_CONSTRUCTOR_MARKER: &str = "kotlin/jvm/internal/DefaultConstructorMarker";
const SEALED_CONSTRUCTOR_DESCRIPTOR: &str = "(Lkotlin/jvm/internal/DefaultConstructorMarker;)V";

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
const JAVA_8_MAJOR_VERSION: u16 = 52;
/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;
/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;
/// `k` of `kotlin.Metadata`: 1 marks a class.
const CLASS_KIND: i32 = 1;
/// The module name kotlinc uses when none is given. Metadata names only other modules.
const DEFAULT_MODULE_NAME: &str = "main";

/// The simple name of a companion object, which its class and the `Companion` field are named by.
const COMPANION_NAME: &str = "Companion";

const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";
const NOT_NULL_ANNOTATION: &str = "Lorg/jetbrains/annotations/NotNull;";
const NULLABLE_ANNOTATION: &str = "Lorg/jetbrains/annotations/Nullable;";
const STRING_BUILDER: &str = "java/lang/StringBuilder";
const STRING_CLASS: &str = "java/lang/String";
const OBJECT_CLASS: &str = "java/lang/Object";
const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";
const CHAR_SEQUENCE_CLASS: &str = "java/lang/CharSequence";
/// The package of the Java classes that a file sees without an import.
const JAVA_DEFAULT_PACKAGE: &str = "java/lang";
/// The packages whose functions a file sees without an import, in the order kotlinc searches them.
const DEFAULT_IMPORTS: &[&str] = &[
    "kotlin",
    "kotlin/collections",
    "kotlin/io",
    "kotlin/ranges",
    "kotlin/sequences",
    "kotlin/text",
];
const STRING_DESCRIPTOR: &str = "Ljava/lang/String;";
/// The descriptor of the constructor of an enum class: the name and the ordinal, which `Enum` takes.
const ENUM_CONSTRUCTOR_DESCRIPTOR: &str = "(Ljava/lang/String;I)V";
const ACC_ENUM: u16 = 0x4000;
const ACC_VARARGS: u16 = 0x0080;
const FUNCTION0_CLASS: &str = "kotlin/jvm/functions/Function0";
const FUNCTION0_DESCRIPTOR: &str = "Lkotlin/jvm/functions/Function0;";
const FUNCTION0_SIGNATURE: &str = "Lkotlin/jvm/functions/Function0<Lkotlin/Unit;>;";
const FUNCTION0_INVOKE_DESCRIPTOR: &str = "()Ljava/lang/Object;";
const FUNCTION1_CLASS: &str = "kotlin/jvm/functions/Function1";
const FUNCTION1_DESCRIPTOR: &str = "Lkotlin/jvm/functions/Function1;";
const FUNCTION1_SIGNATURE: &str =
    "Lkotlin/jvm/functions/Function1<-Ljava/lang/Integer;Ljava/lang/Integer;>;";
const FUNCTION1_INVOKE_DESCRIPTOR: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const LIST_CLASS: &str = "java/util/List";
const LIST_DESCRIPTOR: &str = "Ljava/util/List;";
const LIST_STRING_SIGNATURE: &str = "Ljava/util/List<Ljava/lang/String;>;";
const LIST_INT_SIGNATURE: &str = "Ljava/util/List<Ljava/lang/Integer;>;";
const INTEGER_LAMBDA_DESCRIPTOR: &str = "(Ljava/lang/Integer;)Ljava/lang/Integer;";
const INT_LAMBDA_METHOD_DESCRIPTOR: &str = "(I)I";
const NO_WHEN_BRANCH_MATCHED: &str = "kotlin/NoWhenBranchMatchedException";
const UNIT_CLASS: &str = "kotlin/Unit";
const UNIT_DESCRIPTOR: &str = "Lkotlin/Unit;";
const LAMBDA_METHOD_DESCRIPTOR: &str = "()Lkotlin/Unit;";
const LAMBDA_METAFACTORY: &str = "java/lang/invoke/LambdaMetafactory";
const METAFACTORY_DESCRIPTOR: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
const REF_INVOKE_STATIC: u8 = 6;
const PRINT_STREAM: &str = "java/io/PrintStream";
const SYSTEM_OUT: (&str, &str, &str) = ("java/lang/System", "out", "Ljava/io/PrintStream;");

#[derive(Debug, Clone)]
pub struct Options {
    /// Module name, which names the `.kotlin_module` file. kotlinc uses `main` by default.
    pub module_name: String,
}

/// A source file of the compilation: its name, such as `main.kt`, and its syntax.
pub struct SourceFile {
    pub name: String,
    pub file: File,
    /// The number of lines of the source as the source map counts them: its newlines plus one.
    pub lines: u32,
}

/// A generated file, relative to the output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodegenError {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for CodegenError {}

/// A class declared in the file, as a type. Its names are leaked once per compilation, which keeps
/// `Ty` `Copy`.
#[derive(Debug, PartialEq, Eq)]
struct ClassType {
    /// Index in `Context::classes`.
    index: usize,
    /// The JVM internal name, which is the class name in the default package.
    name: String,
    descriptor: String,
    /// Indices of the superclasses, nearest first. A value of this class is also a value of each.
    ancestors: Vec<usize>,
}

/// The types the subset knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    Unit,
    Int,
    Boolean,
    /// A `Char`, which the JVM holds in an `int` as a `char`.
    Char,
    String,
    NullableString,
    /// A `String` passed as a `CharSequence` is cast to it, as kotlinc does.
    CharSequence,
    /// An instance of a class of the file.
    Class(&'static ClassType),
    /// A type parameter of the generic function being lowered, by its index among the function's
    /// type parameters. It is erased to `Object`.
    Generic(usize),
    /// The result of a generic call whose type argument is a reference. It is erased to `Object`,
    /// so the only use kotlinc makes of it without a cast, printing, is the only use allowed.
    Erased,
    /// A function of no parameters that returns `Unit`, `() -> Unit`, which is a `Function0`.
    Function0,
    /// A function of one `Int` that returns an `Int`, `(Int) -> Int`, which is a `Function1`.
    Function1Int,
    /// A `List<String>`, which is a `java.util.List` whose type argument is `String`.
    StringList,
    /// A `List<Int>`, which is a `java.util.List` whose type argument is `Int`.
    IntList,
    /// The `Object[]` that a `vararg` parameter of a generic library function takes.
    ObjectArray,
    /// The `String[]` that a `vararg` parameter of `String` takes, which is `Array<out String>`.
    StringArray,
}

impl Ty {
    fn from_name(name: &str) -> Option<Ty> {
        match name {
            "Unit" => Some(Ty::Unit),
            "Int" => Some(Ty::Int),
            "Boolean" => Some(Ty::Boolean),
            "Char" => Some(Ty::Char),
            "CharSequence" => Some(Ty::CharSequence),
            "String" => Some(Ty::String),
            "String?" => Some(Ty::NullableString),
            "() -> Unit" => Some(Ty::Function0),
            "(Int) -> Int" => Some(Ty::Function1Int),
            "List<String>" => Some(Ty::StringList),
            "List<Int>" => Some(Ty::IntList),
            _ => None,
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            Ty::Unit => "V",
            Ty::Int => "I",
            Ty::Boolean => "Z",
            Ty::Char => "C",
            Ty::CharSequence => "Ljava/lang/CharSequence;",
            Ty::String | Ty::NullableString => STRING_DESCRIPTOR,
            Ty::Function0 => FUNCTION0_DESCRIPTOR,
            Ty::Function1Int => FUNCTION1_DESCRIPTOR,
            Ty::StringList => LIST_DESCRIPTOR,
            Ty::IntList => LIST_DESCRIPTOR,
            Ty::ObjectArray => "[Ljava/lang/Object;",
            Ty::StringArray => "[Ljava/lang/String;",
            Ty::Generic(_) | Ty::Erased => OBJECT_DESCRIPTOR,
            Ty::Class(class) => &class.descriptor,
        }
    }

    /// The JVM internal name of the class that a reference of this type is stored as.
    fn reference_class(self) -> &'static str {
        match self {
            Ty::String | Ty::NullableString => STRING_CLASS,
            Ty::CharSequence => CHAR_SEQUENCE_CLASS,
            Ty::Function0 => FUNCTION0_CLASS,
            Ty::Function1Int => FUNCTION1_CLASS,
            Ty::StringList => LIST_CLASS,
            Ty::IntList => LIST_CLASS,
            Ty::ObjectArray => "[Ljava/lang/Object;",
            Ty::StringArray => "[Ljava/lang/String;",
            Ty::Generic(_) | Ty::Erased => OBJECT_CLASS,
            Ty::Class(class) => &class.name,
            _ => unreachable!("only references are stored as a reference class"),
        }
    }

    /// JVM internal name of the class kotlinc records for this type in the metadata.
    fn metadata_class(self) -> &'static str {
        match self {
            Ty::Unit => "kotlin/Unit",
            Ty::Int => "kotlin/Int",
            Ty::Boolean => "kotlin/Boolean",
            Ty::Char => "kotlin/Char",
            Ty::CharSequence => "kotlin/CharSequence",
            Ty::String | Ty::NullableString => "kotlin/String",
            Ty::Function0 => "kotlin/Function0",
            Ty::Function1Int => "kotlin/Function1",
            Ty::StringList => "kotlin/collections/List",
            Ty::IntList => "kotlin/collections/List",
            Ty::ObjectArray | Ty::StringArray => "kotlin/Array",
            Ty::Generic(_) | Ty::Erased => "kotlin/Any",
            Ty::Class(class) => &class.name,
        }
    }

    fn is_nullable(self) -> bool {
        self == Ty::NullableString
    }

    /// The type a local of this kind has in a stack map frame.
    fn verification_type(self) -> VerificationType {
        match self {
            Ty::Int | Ty::Boolean | Ty::Char => VerificationType::Integer,
            Ty::CharSequence => VerificationType::Object(CHAR_SEQUENCE_CLASS.to_owned()),
            Ty::String | Ty::NullableString => VerificationType::Object(STRING_CLASS.to_owned()),
            Ty::Unit => VerificationType::Top,
            Ty::Function0 => VerificationType::Object(FUNCTION0_CLASS.to_owned()),
            Ty::Function1Int => VerificationType::Object(FUNCTION1_CLASS.to_owned()),
            Ty::StringList => VerificationType::Object(LIST_CLASS.to_owned()),
            Ty::IntList => VerificationType::Object(LIST_CLASS.to_owned()),
            Ty::StringArray => VerificationType::Object("[Ljava/lang/String;".to_owned()),
            Ty::ObjectArray => VerificationType::Object("[Ljava/lang/Object;".to_owned()),
            Ty::Generic(_) | Ty::Erased => VerificationType::Object(OBJECT_CLASS.to_owned()),
            Ty::Class(class) => VerificationType::Object(class.name.clone()),
        }
    }

    /// Whether a value of this type can be passed where `expected` is wanted.
    fn assignable_to(self, expected: Ty) -> bool {
        self == expected
            || (self == Ty::String && matches!(expected, Ty::NullableString | Ty::CharSequence))
            || matches!((self, expected), (Ty::Class(actual), Ty::Class(expected))
                if actual.ancestors.contains(&expected.index))
    }

    /// Whether the JVM holds a value of this type in an `int`.
    fn is_int_like(self) -> bool {
        matches!(self, Ty::Int | Ty::Boolean | Ty::Char)
    }
}

/// Everything lowering needs to know about the file's functions.
/// The lambdas of the facade being lowered. Each becomes a method of the facade after the functions,
/// named after the function that holds it and numbered within that function.
#[derive(Default)]
struct Lambdas {
    /// The name of the function being lowered.
    function: String,
    /// The lambdas of the function being lowered, inlined ones included, numbered in order.
    next: u32,
    pending: Vec<PendingLambda>,
}

struct PendingLambda {
    name: String,
    file: usize,
    /// The name of the parameter of a lambda with one `Int` parameter.
    parameter: Option<String>,
    body: Vec<Statement>,
    end_line: u32,
}

/// The source map of a facade. Lines of inlined code are numbered after the lines of the file, in
/// ranges that the map records as `SmapRange`s.
struct Smap {
    /// The first output line that the next inlined range takes.
    next: u32,
    ranges: Vec<SmapRange>,
}

struct SmapRange {
    /// The line of the inline call, which the debug stratum maps to the range.
    call_line: u32,
    /// The first line of the inlined function's body.
    first_line: u32,
    /// The number of lines of the range.
    count: u32,
    output: u32,
    /// The stdlib file and class of a range copied from a library body, such as `_Collections.kt`
    /// and `kotlin/collections/CollectionsKt___CollectionsKt`. `None` for the file's own lines.
    library: Option<(String, String)>,
}

impl Smap {
    fn new(lines: u32) -> Self {
        Self {
            next: lines + 1,
            ranges: Vec::new(),
        }
    }

    /// Adds a range for an inline call and returns its first output line.
    fn add(&mut self, call_line: u32, first_line: u32, count: u32) -> u32 {
        let output = self.next;
        self.next += count;
        self.ranges.push(SmapRange {
            call_line,
            first_line,
            count,
            output,
            library: None,
        });
        output
    }

    /// Adds a range copied from a stdlib body, numbered in the stdlib file's own lines.
    fn add_library(
        &mut self,
        call_line: u32,
        first_line: u32,
        count: u32,
        file: String,
        class: String,
    ) -> u32 {
        let output = self.add(call_line, first_line, count);
        if let Some(range) = self.ranges.last_mut() {
            range.library = Some((file, class));
        }
        output
    }
}

struct Context<'a> {
    /// The module name, when it is not the default; metadata records it.
    module: Option<String>,
    files: Vec<FileInfo>,
    /// The lambdas created while lowering the functions of the facade.
    lambdas: RefCell<Lambdas>,
    /// The source map of the facade being lowered.
    smap: RefCell<Smap>,
    classes: Vec<ClassSignature>,
    /// The libraries that calls that no file declares are resolved against: the standard library
    /// first, then the jars of the classpath.
    libraries: &'a [Library],
    /// The JDK, which names such as `Math` resolve to.
    jdk: Option<&'a Jdk>,
    /// The classes of the Java sources compiled with the file, which are visible by their names.
    java: Vec<Rc<ClassInfo>>,
    /// The companion objects that the class being lowered refers to, in order of first reference.
    /// The `InnerClasses` attribute lists them.
    inner_classes: RefCell<Vec<usize>>,
}

/// A source file: its package, its facade and the top-level functions it declares.
struct FileInfo {
    /// The name of the file, such as `main.kt`.
    name: String,
    /// The package in dotted form, empty for the default package.
    package: String,
    /// The facade class without its package, such as `MathKt`.
    facade_name: String,
    /// The JVM name of the facade with its package, such as `app/util/MathKt`.
    facade: String,
    imports: Vec<Import>,
    functions: Vec<Signature>,
    /// The functions declared `inline`, whose calls with a lambda literal are expanded in place.
    inline_functions: Vec<Function>,
    /// The top-level typealiases of the file, which the metadata of its facade records.
    type_aliases: Vec<TypeAliasSignature>,
}

/// A data class needs properties of type `Int` or `String`, which the generated members support.
fn check_data_class(class: &Class, classes: &[&'static ClassType]) -> Result<(), CodegenError> {
    let properties = properties_of(class, classes)?;
    if properties.is_empty() {
        return Err(unsupported(class.line, "a data class without properties"));
    }
    for property in &properties {
        if !matches!(property.ty, Ty::Int | Ty::String) {
            let name = match property.ty {
                Ty::NullableString => "String?",
                Ty::Boolean => "Boolean",
                Ty::CharSequence => "CharSequence",
                _ => "a class type",
            };
            return Err(unsupported(
                property.line,
                format!("a data class property of type `{name}`"),
            ));
        }
    }
    Ok(())
}

/// A companion object is a class of its own, whose functions are members. Only a plain class with
/// a companion is supported, and the companion's functions are plain (not open, override or inline).
fn check_companion(class: &Class) -> Result<(), CodegenError> {
    let Some(companion) = class.companion_object.as_deref() else {
        return Ok(());
    };
    if class.object
        || class.interface
        || class.abstract_class
        || class.open
        || class.sealed
        || class.data
        || class.enum_entries.is_some()
        || class.superclass.is_some()
        || !class.parameters.is_empty()
    {
        return Err(unsupported(
            companion.line,
            "a companion object of this kind of class",
        ));
    }
    for method in &companion.methods {
        if method.open || method.overrides || method.inline {
            return Err(unsupported(
                method.line,
                "an open, override or inline function in a companion object",
            ));
        }
    }
    Ok(())
}

/// A class: its primary constructor, its properties and its member functions.
struct ClassSignature {
    name: String,
    /// Declared with `object`: a class with one instance, read from its `INSTANCE` field.
    object: bool,
    /// The companion object of the class, as an index in `Context::classes`.
    companion: Option<usize>,
    /// The class that declares this class as its companion object, as an index in `Context::classes`.
    companion_of: Option<usize>,
    /// The entries of an `enum class`, in order. `None` for other classes.
    enum_entries: Option<Vec<String>>,
    /// Declared with `interface`: abstract, without a constructor.
    interface: bool,
    /// Declared `abstract`: not instantiable, with a public constructor.
    abstract_class: bool,
    /// Index in `Context::files` of the file that declares the class.
    file: usize,
    open: bool,
    /// A data class, which generates the members of `data_metadata`.
    data: bool,
    /// A sealed class: abstract, with a private constructor and a synthetic one for its subclasses.
    sealed: bool,
    /// The class as a type.
    ty: &'static ClassType,
    /// Index of the superclass in `Context::classes`. `None` extends `kotlin.Any`.
    superclass: Option<usize>,
    constructor: Signature,
    properties: Vec<Property>,
    methods: Vec<Signature>,
}

/// A `val` property of a primary constructor, which has a backing field and a getter.
struct Property {
    name: String,
    ty: Ty,
    line: u32,
}

struct Signature {
    name: String,
    /// The type parameters of a generic function, by name. `Ty::Generic` refers to them by index.
    type_parameters: Vec<String>,
    /// Open or overriding, so that a subclass may override it. Such a member is not final.
    open: bool,
    /// Declared `inline`, which the metadata records.
    inline: bool,
    /// Declared `private` or `internal`. A private top-level function is a private static method.
    visibility: Visibility,
    /// A member of an interface without a body, which is abstract.
    abstract_member: bool,
    /// The typealias that each parameter's declared type names, if any, which the metadata records.
    parameter_aliases: Vec<Option<String>>,
    /// The typealias that the declared return type names, if any.
    return_alias: Option<String>,
    /// Generated for a data class. Its code comes from `lower_data_members`, and its metadata from
    /// `data_metadata`, so it is not lowered or described as a declared member.
    synthetic: bool,
    parameter_names: Vec<String>,
    parameters: Vec<Ty>,
    /// The literal default value of each parameter, which a call that leaves it out takes.
    defaults: Vec<Option<Expr>>,
    return_type: Ty,
}

/// A name visible in a function body: the slot it lives in and what it may do. A property is read
/// from the field of `this`, and its slot is unused.
#[derive(Debug, Clone, Copy)]
struct Binding {
    slot: u8,
    ty: Ty,
    mutable: bool,
    property: bool,
    /// A parameter smart cast to a subclass in a `when` branch: its type is the subclass, and it is
    /// cast to it when loaded.
    narrowed: bool,
}

#[derive(Clone)]
struct Local {
    name: String,
    binding: Binding,
}

/// The slots and the visible names of the function being lowered. Slots are not reused, and a
/// temporary takes the slot just above the locals declared so far.
/// A lambda that an inline call substitutes for the function parameter of the same name. Its body
/// runs in the scope of the call, where its names resolve.
#[derive(Clone)]
struct InlinedLambda {
    name: String,
    body: Vec<Statement>,
    end_line: u32,
    caller: Scope,
    /// The name of the marker local of each invocation, such as `$i$a$-twice-MainKt$main$1`.
    marker: String,
}

#[derive(Clone)]
struct Scope {
    /// Index in `Context::files` of the file whose names are visible.
    file: usize,
    parameters: Vec<(String, Ty)>,
    locals: Vec<Local>,
    /// The properties of the class of a member function, which are visible after the parameters.
    properties: Vec<(String, Ty)>,
    /// JVM internal name of the class of a member function, which owns the properties.
    owner: String,
    /// Index in `Context::classes` of the class of a member function or constructor.
    class: Option<usize>,
    /// Whether the scope is a member function body, where unqualified calls may dispatch on `this`.
    member: bool,
    /// The slot of the first parameter: 1 in a member function, where slot 0 is `this`.
    base: u8,
    next_slot: u8,
    max_slot: u8,
    /// Loops enclosing the statement being checked.
    loop_depth: usize,
    /// Exit and continue labels of the loops enclosing the statement being lowered, innermost last.
    loop_exits: Vec<(Label, Label)>,
    /// The lambdas that inline calls substitute for their parameters, innermost last.
    inlined: Vec<InlinedLambda>,
    /// The parameters smart cast to a subclass in the `when` branch being checked or lowered,
    /// innermost last.
    narrowed: Vec<(String, Ty)>,
}

impl Scope {
    fn new(file: usize, parameters: &[(String, Ty)]) -> Self {
        Self::with_base(file, parameters, 0)
    }

    fn member(index: usize, class: &ClassSignature, parameters: &[(String, Ty)]) -> Self {
        let mut scope = Self::constructor(index, class, parameters);
        scope.member = true;
        scope.properties = class
            .properties
            .iter()
            .map(|property| (property.name.clone(), property.ty))
            .collect();
        scope
    }

    /// The scope of a constructor, where slot 0 is `this` and the parameters follow it. The
    /// properties are not visible yet.
    fn constructor(index: usize, class: &ClassSignature, parameters: &[(String, Ty)]) -> Self {
        let mut scope = Self::with_base(class.file, parameters, 1);
        scope.owner = class.name.clone();
        scope.class = Some(index);
        scope
    }

    fn with_base(file: usize, parameters: &[(String, Ty)], base: u8) -> Self {
        let next_slot = base + u8::try_from(parameters.len()).expect("too many parameters");
        Self {
            file,
            parameters: parameters.to_vec(),
            locals: Vec::new(),
            properties: Vec::new(),
            owner: String::new(),
            class: None,
            member: false,
            base,
            next_slot,
            max_slot: next_slot,
            loop_depth: 0,
            loop_exits: Vec::new(),
            inlined: Vec::new(),
            narrowed: Vec::new(),
        }
    }

    fn inlined_lambda(&self, name: &str) -> Option<&InlinedLambda> {
        self.inlined.iter().rev().find(|lambda| lambda.name == name)
    }

    fn resolve(&self, name: &str) -> Option<Binding> {
        let binding = self.resolve_declared(name)?;
        match self
            .narrowed
            .iter()
            .rev()
            .find(|(narrowed, _)| narrowed == name)
        {
            Some((_, ty)) => Some(Binding {
                ty: *ty,
                narrowed: true,
                ..binding
            }),
            None => Some(binding),
        }
    }

    fn resolve_declared(&self, name: &str) -> Option<Binding> {
        if let Some(local) = self.locals.iter().rev().find(|local| local.name == name) {
            return Some(local.binding);
        }
        self.parameters
            .iter()
            .position(|(parameter, _)| parameter == name)
            .map(|index| Binding {
                slot: self.base + u8::try_from(index).expect("too many parameters"),
                ty: self.parameters[index].1,
                mutable: false,
                property: false,
                narrowed: false,
            })
            .or_else(|| {
                self.properties
                    .iter()
                    .find(|(property, _)| property == name)
                    .map(|(_, ty)| Binding {
                        slot: 0,
                        ty: *ty,
                        mutable: false,
                        property: true,
                        narrowed: false,
                    })
            })
    }

    fn declare(&mut self, name: &str, ty: Ty, mutable: bool) -> u8 {
        let slot = self.next_slot;
        self.next_slot += 1;
        self.max_slot = self.max_slot.max(self.next_slot);
        self.locals.push(Local {
            name: name.to_owned(),
            binding: Binding {
                slot,
                ty,
                mutable,
                property: false,
                narrowed: false,
            },
        });
        slot
    }

    /// Allocates a slot that no other local uses, for a marker of inlined code.
    fn temporary_slot(&mut self) -> u8 {
        let slot = self.next_slot;
        self.next_slot += 1;
        self.max_slot = self.max_slot.max(self.next_slot);
        slot
    }

    /// The slot a temporary takes next, without reserving it.
    fn next_temporary(&self) -> u8 {
        self.next_slot
    }

    fn temporary(&mut self) -> u8 {
        let slot = self.next_slot;
        self.max_slot = self.max_slot.max(slot + 1);
        slot
    }
}

pub fn compile(
    sources: &[SourceFile],
    options: &Options,
    libraries: &[Library],
    jdk: Option<&Jdk>,
    java: &[ClassInfo],
) -> Result<Vec<Output>, CodegenError> {
    let first_line = sources
        .iter()
        .find_map(|source| {
            source
                .file
                .functions
                .first()
                .map(|function| function.line)
                .or_else(|| source.file.classes.first().map(|class| class.line))
        })
        .unwrap_or(1);
    if sources
        .iter()
        .all(|source| source.file.functions.is_empty() && source.file.classes.is_empty())
    {
        return Err(unsupported(first_line, "files without top-level functions"));
    }
    let mut declarations: Vec<(usize, &Class)> = Vec::new();
    for (file_index, source) in sources.iter().enumerate() {
        for class in &source.file.classes {
            if !source.file.package.is_empty() {
                return Err(unsupported(class.line, "classes in a package"));
            }
            declarations.push((file_index, class));
            if let Some(companion) = class.companion_object.as_deref() {
                check_companion(class)?;
                declarations.push((file_index, companion));
            }
        }
    }
    let superclasses = superclasses(&declarations)?;
    let class_types = class_types(&declarations, &superclasses)?;
    let mut files = Vec::with_capacity(sources.len());
    let mut packages_with_main = HashSet::new();
    for source in sources {
        let mut functions = Vec::with_capacity(source.file.functions.len());
        for (index, function) in source.file.functions.iter().enumerate() {
            if source.file.functions[..index]
                .iter()
                .any(|f| f.name == function.name)
            {
                return Err(unsupported(function.line, "overloaded functions"));
            }
            if function.name == "main" && !packages_with_main.insert(source.file.package.clone()) {
                return Err(unsupported(function.line, "conflicting overloads of main"));
            }
            let signature = signature_of(function, &class_types)?;
            check_defaults(function, &signature)?;
            functions.push(signature);
        }
        let mut type_aliases = Vec::with_capacity(source.file.type_aliases.len());
        for alias in &source.file.type_aliases {
            let ty = type_named(&alias.target, &[], &class_types)
                .filter(|ty| alias_type_supported(*ty))
                .ok_or_else(|| unsupported(alias.line, "typealias of this type"))?;
            type_aliases.push(TypeAliasSignature {
                name: alias.name.clone(),
                class_name: ty.metadata_class().to_owned(),
            });
        }
        let facade_name = facade_class_name(&source.name);
        let package_path = source.file.package.replace('.', "/");
        let facade = if package_path.is_empty() {
            facade_name.clone()
        } else {
            format!("{package_path}/{facade_name}")
        };
        files.push(FileInfo {
            name: source.name.clone(),
            package: source.file.package.clone(),
            facade_name,
            facade,
            imports: source.file.imports.clone(),
            functions,
            type_aliases,
            inline_functions: source
                .file
                .functions
                .iter()
                .filter(|function| function.inline)
                .cloned()
                .collect(),
        });
    }

    let mut classes = Vec::with_capacity(declarations.len());
    for (index, (file_index, class)) in declarations.iter().enumerate() {
        let mut methods = Vec::with_capacity(class.methods.len());
        for method in &class.methods {
            if !method.type_params.is_empty() {
                return Err(unsupported(method.line, "generic member functions"));
            }
            if method
                .parameters
                .iter()
                .any(|p| p.type_name.starts_with('('))
            {
                return Err(unsupported(method.line, "function types in a class"));
            }
            if method.parameters.iter().any(|p| p.default.is_some()) {
                return Err(unsupported(
                    method.line,
                    "default values of member functions",
                ));
            }
            methods.push(signature_of(method, &class_types)?);
        }
        if class.data {
            methods.extend(data_signatures(class, &class_types)?);
        }
        if class.sealed && !class.parameters.is_empty() {
            return Err(unsupported(
                class.line,
                "sealed classes with constructor parameters",
            ));
        }
        if class.data {
            check_data_class(class, &class_types)?;
        }
        classes.push(ClassSignature {
            name: class.name.clone(),
            object: class.object,
            companion: class.companion_object.is_some().then_some(index + 1),
            companion_of: class.companion.then(|| index - 1),
            enum_entries: class.enum_entries.clone(),
            interface: class.interface,
            abstract_class: class.abstract_class,
            file: *file_index,
            open: class.open,
            data: class.data,
            sealed: class.sealed,
            ty: class_types[index],
            superclass: superclasses[index],
            constructor: constructor_signature(class, &class_types)?,
            properties: properties_of(class, &class_types)?,
            methods,
        });
    }
    let context = Context {
        module: (options.module_name != DEFAULT_MODULE_NAME).then(|| options.module_name.clone()),
        files,
        classes,
        libraries,
        jdk,
        java: java.iter().map(|class| Rc::new(class.clone())).collect(),
        inner_classes: RefCell::new(Vec::new()),
        lambdas: RefCell::new(Lambdas::default()),
        smap: RefCell::new(Smap::new(0)),
    };

    for (file_index, source) in sources.iter().enumerate() {
        for function in &source.file.functions {
            check_function(&context, file_index, function)?;
        }
    }
    for (index, (_, class)) in declarations.iter().enumerate() {
        if let (Some(call), Some(superclass)) =
            (&class.superclass, context.classes[index].superclass)
        {
            check_super_constructor(&context, index, superclass, call)?;
        }
        for method in &class.methods {
            check_member(&context, index, method)?;
        }
    }

    let mut outputs = Vec::new();
    for (file_index, source) in sources.iter().enumerate() {
        let info = &context.files[file_index];
        if info.functions.is_empty() {
            continue;
        }
        let mut class = ClassWriter::new(
            ACC_PUBLIC | ACC_FINAL | ACC_SUPER,
            &info.facade,
            "java/lang/Object",
            JAVA_8_MAJOR_VERSION,
        );
        *context.lambdas.borrow_mut() = Lambdas::default();
        *context.smap.borrow_mut() = Smap::new(source.lines);
        *context.inner_classes.borrow_mut() = Vec::new();
        for function in &source.file.functions {
            lower_function(&mut class, &context, file_index, function);
            if signature_for(info, function)
                .defaults
                .iter()
                .any(Option::is_some)
            {
                lower_default_function(&mut class, &context, file_index, function);
            }
        }
        if source.file.functions.iter().any(|f| f.name == "main") {
            add_main_entry_point(&mut class, &info.facade);
        }
        lower_pending_lambdas(&mut class, &context);

        let metadata: Vec<FunctionSignature> =
            info.functions.iter().map(metadata_signature).collect();
        let (d1, d2) = encode_file_facade(&metadata, &info.type_aliases, context.module.as_deref());
        class.visit_annotation(
            "Lkotlin/Metadata;",
            vec![
                ("mv", AnnotationValue::Ints(METADATA_VERSION.to_vec())),
                ("k", AnnotationValue::Int(FILE_FACADE_KIND)),
                ("xi", AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS)),
                ("d1", AnnotationValue::Strings(d1)),
                ("d2", AnnotationValue::Strings(d2)),
            ],
        );
        let companions = std::mem::take(&mut *context.inner_classes.borrow_mut());
        visit_inner_classes(&mut class, &context, &companions);
        class.visit_source(&info.name);
        let ranges = std::mem::take(&mut context.smap.borrow_mut().ranges);
        if !ranges.is_empty() {
            let text = smap_text(&info.name, &info.facade_name, source.lines, &ranges);
            class.visit_invisible_annotation(
                "Lkotlin/jvm/internal/SourceDebugExtension;",
                vec![("value", AnnotationValue::Strings(vec![text.clone()]))],
            );
            class.visit_source_debug(&text);
        }
        outputs.push(Output {
            path: format!("{}.class", info.facade),
            bytes: class.to_bytes(),
        });
    }
    for (index, (file_index, class)) in declarations.iter().enumerate() {
        outputs.push(lower_class(
            &context,
            index,
            class,
            &context.files[*file_index].name,
        ));
    }

    let mut parts: Vec<(String, Vec<String>)> = Vec::new();
    for info in &context.files {
        if info.functions.is_empty() {
            continue;
        }
        match parts
            .iter_mut()
            .find(|(package, _)| *package == info.package)
        {
            Some((_, names)) => names.push(info.facade_name.clone()),
            None => parts.push((info.package.clone(), vec![info.facade_name.clone()])),
        }
    }
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, names) in &mut parts {
        names.sort();
    }
    outputs.push(Output {
        path: format!("META-INF/{}.kotlin_module", options.module_name),
        bytes: serialize_module(&parts),
    });
    Ok(outputs)
}

/// The index of the superclass of each declared class, or `None` for a class that extends
/// `kotlin.Any`. Only the superclasses that kotlinc accepts are kept.
fn superclasses(declarations: &[(usize, &Class)]) -> Result<Vec<Option<usize>>, CodegenError> {
    let mut superclasses = Vec::with_capacity(declarations.len());
    for (index, (_, class)) in declarations.iter().enumerate() {
        superclasses.push(match &class.superclass {
            None => None,
            Some(call) => {
                let superclass = declarations
                    .iter()
                    .position(|(_, other)| other.name == call.name)
                    .ok_or_else(|| {
                        unsupported(
                            call.line,
                            format!("superclass `{}` outside this file", call.name),
                        )
                    })?;
                if superclass == index {
                    return Err(unsupported(call.line, "a class that extends itself"));
                }
                if !declarations[superclass].1.open
                    && !declarations[superclass].1.sealed
                    && !declarations[superclass].1.abstract_class
                {
                    return Err(unsupported(
                        call.line,
                        format!("extending the final class `{}`", call.name),
                    ));
                }
                Some(superclass)
            }
        });
    }
    Ok(superclasses)
}

/// The types of the declared classes, with the superclasses of each. The names are leaked once,
/// so that the types can be `Copy`.
fn class_types(
    declarations: &[(usize, &Class)],
    superclasses: &[Option<usize>],
) -> Result<Vec<&'static ClassType>, CodegenError> {
    let mut types = Vec::with_capacity(declarations.len());
    for (index, (_, class)) in declarations.iter().enumerate() {
        let mut ancestors = Vec::new();
        let mut current = superclasses[index];
        while let Some(superclass) = current {
            if ancestors.len() == declarations.len() {
                return Err(unsupported(class.line, "a cyclic superclass chain"));
            }
            ancestors.push(superclass);
            current = superclasses[superclass];
        }
        types.push(Box::leak(Box::new(ClassType {
            index,
            name: class.name.clone(),
            descriptor: format!("L{};", class.name),
            ancestors,
        })) as &'static ClassType);
    }
    Ok(types)
}

/// Checks a member function. Its body sees the class instance as `this` in slot 0.
fn check_member(
    context: &Context,
    class_index: usize,
    function: &Function,
) -> Result<(), CodegenError> {
    let class = &context.classes[class_index];
    if function.visibility != Visibility::Public {
        return Err(unsupported(
            function.line,
            "private or internal member functions",
        ));
    }
    if function.parameters.iter().any(|parameter| parameter.vararg) {
        return Err(unsupported(function.line, "vararg member functions"));
    }
    if function.abstract_member && !(class.interface || class.abstract_class) {
        return Err(unsupported(
            function.line,
            "abstract member of a class that is not abstract",
        ));
    }
    if function.overrides
        && !class
            .superclass
            .is_some_and(|superclass| find_method(context, superclass, &function.name).is_some())
    {
        return Err(unsupported(
            function.line,
            format!(
                "override of `{}` without a superclass member",
                function.name
            ),
        ));
    }
    let signature = class
        .methods
        .iter()
        .find(|signature| signature.name == function.name)
        .expect("every member has a signature");
    if function.abstract_member {
        return Ok(());
    }
    let mut scope = Scope::member(class_index, class, &parameters_of(signature));
    check_statements(context, &mut scope, signature, &function.body)?;
    if signature.return_type != Ty::Unit && !always_returns(&function.body) {
        return Err(unsupported(
            function.end_line,
            "a function body that does not end in return",
        ));
    }
    Ok(())
}

/// Lowers a class: its constructor, a getter for each property, and its member functions.
fn lower_class(context: &Context, index: usize, class: &Class, source_file: &str) -> Output {
    let class_signature = &context.classes[index];
    *context.inner_classes.borrow_mut() = Vec::new();
    if class_signature.companion_of.is_some() {
        refer_to_companion(context, index);
    }
    let descriptor_of_this = format!("L{};", class.name);
    let super_name = class_signature
        .superclass
        .map_or("java/lang/Object", |superclass| {
            context.classes[superclass].name.as_str()
        });
    let access = if class_signature.interface {
        ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT
    } else if class_signature.sealed || class_signature.abstract_class {
        ACC_PUBLIC | ACC_SUPER | ACC_ABSTRACT
    } else if class_signature.open {
        ACC_PUBLIC | ACC_SUPER
    } else {
        ACC_PUBLIC | ACC_FINAL | ACC_SUPER
    };
    let (access, super_name) = if class.enum_entries.is_some() {
        (
            ACC_PUBLIC | ACC_FINAL | ACC_SUPER | ACC_ENUM,
            "java/lang/Enum",
        )
    } else {
        (access, super_name)
    };
    let mut writer = if class.enum_entries.is_some() {
        ClassWriter::with_signature(
            access,
            &class.name,
            super_name,
            JAVA_8_MAJOR_VERSION,
            &format!("Ljava/lang/Enum<L{};>;", class.name),
        )
    } else {
        ClassWriter::new(access, &class.name, super_name, JAVA_8_MAJOR_VERSION)
    };

    if !class_signature.interface {
        lower_constructor(&mut writer, context, index, class, &descriptor_of_this);
    }
    for property in &class_signature.properties {
        lower_getter(&mut writer, &class.name, property, &descriptor_of_this);
    }

    for function in &class.methods {
        let signature = class_signature
            .methods
            .iter()
            .find(|signature| signature.name == function.name)
            .expect("every member has a signature");
        if function.abstract_member {
            lower_abstract_member(&mut writer, signature);
            continue;
        }
        lower_member(
            &mut writer,
            context,
            index,
            function,
            signature,
            &descriptor_of_this,
        );
    }

    if let Some(entries) = &class_signature.enum_entries {
        lower_enum_members(
            &mut writer,
            &class.name,
            entries,
            class.line,
            &descriptor_of_this,
        );
    }
    if class_signature.sealed || class_signature.companion_of.is_some() {
        lower_marker_constructor(&mut writer, &class.name, &descriptor_of_this);
    }
    if class_signature.object {
        lower_object_instance(&mut writer, &class.name, &descriptor_of_this);
    }
    if let Some(companion) = class_signature.companion {
        refer_to_companion(context, companion);
        lower_companion_instance(&mut writer, &class.name, &context.classes[companion].name);
    }
    let constructor_metadata = (!class_signature.interface).then(|| ConstructorSignature {
        parameters: value_parameters(&class_signature.constructor),
        descriptor: if class_signature.enum_entries.is_some() {
            ENUM_CONSTRUCTOR_DESCRIPTOR.to_owned()
        } else {
            function_descriptor(&class_signature.constructor.parameters, Ty::Unit)
        },
        flags: if class_signature.sealed {
            PROTECTED_VISIBILITY
        } else if class_signature.object
            || class_signature.enum_entries.is_some()
            || class_signature.companion_of.is_some()
        {
            PRIVATE_VISIBILITY
        } else {
            DEFAULT_FLAGS
        },
    });
    let properties: Vec<PropertySignature> = class_signature
        .properties
        .iter()
        .map(|property| PropertySignature {
            name: property.name.clone(),
            class_name: property.ty.metadata_class().to_owned(),
            nullable: property.ty.is_nullable(),
            getter_name: getter_name(&property.name),
            getter_descriptor: format!("(){}", property.ty.descriptor()),
        })
        .collect();
    if class_signature.data {
        lower_data_members(&mut writer, class_signature, &descriptor_of_this);
    }
    let mut signatures: Vec<FunctionSignature> = class_signature
        .methods
        .iter()
        .filter(|signature| !signature.synthetic)
        .map(metadata_signature)
        .collect();
    if class_signature.data {
        signatures.extend(data_metadata(class_signature));
    }
    let class_flags = match (
        class_signature.sealed,
        class_signature.data,
        class_signature.open,
        class_signature.object,
        class_signature.enum_entries.is_some(),
    ) {
        (_, _, _, _, _) if class_signature.interface => {
            DEFAULT_FLAGS + INTERFACE_KIND + ABSTRACT_MODALITY
        }
        (_, _, _, _, _) if class_signature.abstract_class => DEFAULT_FLAGS + ABSTRACT_MODALITY,
        (_, _, _, _, _) if class_signature.companion_of.is_some() => DEFAULT_FLAGS + COMPANION_KIND,
        (true, _, _, _, _) => DEFAULT_FLAGS + SEALED_MODALITY,
        (false, true, _, _, _) => DEFAULT_FLAGS + DATA_CLASS,
        (false, false, true, _, _) => DEFAULT_FLAGS + OPEN_MODALITY,
        (false, false, false, true, _) => DEFAULT_FLAGS + OBJECT_KIND,
        (false, false, false, false, true) => DEFAULT_FLAGS + ENUM_KIND + ENUM_HAS_ENTRIES,
        (false, false, false, false, false) => DEFAULT_FLAGS,
    };
    let supertype = if class_signature.enum_entries.is_some() {
        "kotlin/Enum"
    } else {
        class_signature
            .superclass
            .map_or("kotlin/Any", |superclass| {
                context.classes[superclass].name.as_str()
            })
    };
    let sealed_subclasses: Vec<String> = if class_signature.sealed {
        context
            .classes
            .iter()
            .filter(|class| class.superclass == Some(index))
            .map(|class| class.name.clone())
            .collect()
    } else {
        Vec::new()
    };
    let supertype_arguments: Vec<String> = if class_signature.enum_entries.is_some() {
        vec![class.name.clone()]
    } else {
        Vec::new()
    };
    // The metadata names a nested class with a dot, such as `Counter.Companion`.
    let metadata_name = class.name.replace('$', ".");
    let (d1, d2) = encode_class(
        &metadata_name,
        class_flags,
        supertype,
        &supertype_arguments,
        constructor_metadata.as_ref(),
        &properties,
        &signatures,
        &sealed_subclasses,
        class_signature.enum_entries.as_deref().unwrap_or(&[]),
        class_signature.companion.map(|_| COMPANION_NAME),
        context.module.as_deref(),
        if class_signature.interface {
            INTERFACE_JVM_FLAGS
        } else {
            0
        },
    );
    writer.visit_annotation(
        "Lkotlin/Metadata;",
        vec![
            ("mv", AnnotationValue::Ints(METADATA_VERSION.to_vec())),
            ("k", AnnotationValue::Int(CLASS_KIND)),
            ("xi", AnnotationValue::Int(FILE_FACADE_EXTRA_FLAGS)),
            ("d1", AnnotationValue::Strings(d1)),
            ("d2", AnnotationValue::Strings(d2)),
        ],
    );
    let companions = std::mem::take(&mut *context.inner_classes.borrow_mut());
    visit_inner_classes(&mut writer, context, &companions);
    writer.visit_source(source_file);
    Output {
        path: format!("{}.class", class.name),
        bytes: writer.to_bytes(),
    }
}

/// Lowers the primary constructor. It checks its `String` parameters, calls the superclass
/// constructor, and stores each `val` parameter in its field. The fields are declared after it.
fn lower_constructor(
    writer: &mut ClassWriter,
    context: &Context,
    index: usize,
    class: &Class,
    descriptor_of_this: &str,
) {
    if class.enum_entries.is_some() {
        lower_enum_constructor(writer, class, descriptor_of_this);
        return;
    }
    let class_signature = &context.classes[index];
    let constructor = &class_signature.constructor;
    let parameters = parameters_of(constructor);
    let descriptor = function_descriptor(&constructor.parameters, Ty::Unit);
    let access = if class_signature.sealed
        || class_signature.object
        || class_signature.companion_of.is_some()
    {
        ACC_PRIVATE
    } else {
        ACC_PUBLIC
    };
    let mut method = writer.method(access, "<init>", &descriptor);
    let mut entry = vec![VerificationType::Object(class.name.clone())];
    entry.extend(parameters.iter().map(|(_, ty)| ty.verification_type()));
    method.set_entry_locals(entry);
    method.reserve_parameters(parameters.len());
    for (index, (_, ty)) in parameters.iter().enumerate() {
        match ty {
            Ty::String
            | Ty::Function0
            | Ty::Function1Int
            | Ty::StringList
            | Ty::IntList
            | Ty::StringArray
            | Ty::Class(_) => method.parameter_annotation(index, NOT_NULL_ANNOTATION),
            Ty::NullableString => method.parameter_annotation(index, NULLABLE_ANNOTATION),
            _ => {}
        }
    }
    for (index, (name, ty)) in parameters.iter().enumerate() {
        if matches!(ty, Ty::String | Ty::StringArray | Ty::Class(_)) {
            let slot = u8::try_from(index + 1).expect("too many parameters");
            method.load_reference(slot);
            method.ldc_string(name);
            method.invoke_static(
                INTRINSICS,
                "checkNotNullParameter",
                "(Ljava/lang/Object;Ljava/lang/String;)V",
            );
        }
    }
    method.line(class.line);
    method.load_reference(0);
    match class_signature.superclass {
        None => method.invoke_special("java/lang/Object", "<init>", "()V"),
        Some(superclass) => {
            let call = class
                .superclass
                .as_ref()
                .expect("a superclass has a constructor call");
            let scope = Scope::constructor(index, class_signature, &parameters);
            let expected = &context.classes[superclass].constructor.parameters;
            for (arg, expected) in call.args.iter().zip(expected) {
                push_argument(&mut method, context, &scope, arg, *expected);
            }
            let descriptor = function_descriptor(
                &context.classes[superclass].constructor.parameters,
                Ty::Unit,
            );
            if context.classes[superclass].sealed {
                method.push_null();
                method.invoke_special(
                    &context.classes[superclass].name,
                    "<init>",
                    SEALED_CONSTRUCTOR_DESCRIPTOR,
                );
            } else {
                method.invoke_special(&context.classes[superclass].name, "<init>", &descriptor);
            }
        }
    }
    for (index, (name, ty)) in parameters.iter().enumerate() {
        if class.parameters[index].property {
            let slot = u8::try_from(index + 1).expect("too many parameters");
            method.load_reference(0);
            load_parameter(&mut method, *ty, slot);
            method.put_field(&class.name, name, ty.descriptor());
        }
    }
    method.return_void();
    method.set_max_locals(u16::try_from(parameters.len() + 1).expect("too many parameters"));
    method.local_variable("this", descriptor_of_this, 0);
    for (index, (name, ty)) in parameters.iter().enumerate() {
        let slot = u16::try_from(index + 1).expect("too many parameters");
        method.local_variable(name, ty.descriptor(), slot);
    }
    let finished = method.finish();
    writer.add_method(finished);
    for property in &class_signature.properties {
        let annotations: &[&str] = match property.ty {
            Ty::String => &[NOT_NULL_ANNOTATION],
            Ty::NullableString => &[NULLABLE_ANNOTATION],
            _ => &[],
        };
        writer.add_field(
            ACC_PRIVATE | ACC_FINAL,
            &property.name,
            property.ty.descriptor(),
            annotations,
        );
    }
}

/// Lowers the getter of a property, which reads its field.
/// Lowers the members that a data class generates after its own members: `componentN` for each
/// property, `copy`, its synthetic `copy$default`, `toString`, `hashCode` and `equals`.
fn lower_data_members(
    writer: &mut ClassWriter,
    class_signature: &ClassSignature,
    descriptor_of_this: &str,
) {
    let class = class_signature.name.as_str();
    for (index, property) in class_signature.properties.iter().enumerate() {
        lower_component(writer, class, index, property, descriptor_of_this);
    }
    lower_data_copy(writer, class_signature, descriptor_of_this);
    lower_data_copy_default(writer, class_signature);
    lower_data_to_string(writer, class_signature, descriptor_of_this);
    lower_data_hash_code(writer, class_signature, descriptor_of_this);
    lower_data_equals(writer, class_signature, descriptor_of_this);
}

/// `componentN`, which reads the property. Unlike a getter it has no line of its own.
fn lower_component(
    writer: &mut ClassWriter,
    class_name: &str,
    index: usize,
    property: &Property,
    descriptor_of_this: &str,
) {
    let mut method = writer.method(
        ACC_PUBLIC | ACC_FINAL,
        &format!("component{}", index + 1),
        &format!("(){}", property.ty.descriptor()),
    );
    method.set_entry_locals(vec![VerificationType::Object(class_name.to_owned())]);
    if property.ty == Ty::String {
        method.method_annotation(NOT_NULL_ANNOTATION);
    }
    method.load_reference(0);
    method.get_field(class_name, &property.name, property.ty.descriptor());
    if property.ty.is_int_like() {
        method.return_int();
    } else {
        method.return_reference();
    }
    method.set_max_locals(1);
    method.local_variable("this", descriptor_of_this, 0);
    let finished = method.finish();
    writer.add_method(finished);
}

/// The descriptor of `copy`, which takes the properties and returns the class.
fn data_copy_descriptor(class_signature: &ClassSignature) -> String {
    let mut descriptor = String::from("(");
    for property in &class_signature.properties {
        descriptor.push_str(property.ty.descriptor());
    }
    descriptor.push_str(&format!(")L{};", class_signature.name));
    descriptor
}

fn lower_data_copy(
    writer: &mut ClassWriter,
    class_signature: &ClassSignature,
    descriptor_of_this: &str,
) {
    let class = class_signature.name.as_str();
    let properties = &class_signature.properties;
    let mut method = writer.method(
        ACC_PUBLIC | ACC_FINAL,
        "copy",
        &data_copy_descriptor(class_signature),
    );
    let mut entry = vec![VerificationType::Object(class.to_owned())];
    entry.extend(
        properties
            .iter()
            .map(|property| property.ty.verification_type()),
    );
    method.set_entry_locals(entry);
    method.method_annotation(NOT_NULL_ANNOTATION);
    method.reserve_parameters(properties.len());
    for (index, property) in properties.iter().enumerate() {
        if property.ty == Ty::String {
            method.parameter_annotation(index, NOT_NULL_ANNOTATION);
        }
    }
    for (index, property) in properties.iter().enumerate() {
        if property.ty == Ty::String {
            let slot = u8::try_from(index + 1).expect("too many properties");
            method.load_reference(slot);
            method.ldc_string(&property.name);
            method.invoke_static(
                INTRINSICS,
                "checkNotNullParameter",
                "(Ljava/lang/Object;Ljava/lang/String;)V",
            );
        }
    }
    method.new_object(class);
    method.dup();
    for (index, property) in properties.iter().enumerate() {
        let slot = u8::try_from(index + 1).expect("too many properties");
        load_parameter(&mut method, property.ty, slot);
    }
    method.invoke_special(class, "<init>", &constructor_descriptor(class_signature));
    method.return_reference();
    method.set_max_locals(u16::try_from(properties.len() + 1).expect("too many properties"));
    method.local_variable("this", descriptor_of_this, 0);
    for (index, property) in properties.iter().enumerate() {
        let slot = u16::try_from(index + 1).expect("too many properties");
        method.local_variable(&property.name, property.ty.descriptor(), slot);
    }
    let finished = method.finish();
    writer.add_method(finished);
}

/// The descriptor of the primary constructor, which takes the parameters of the class.
fn constructor_descriptor(class_signature: &ClassSignature) -> String {
    function_descriptor(&class_signature.constructor.parameters, Ty::Unit)
}

/// `copy$default`: each property that the mask does not select as changed is read from the
/// instance, then `copy` is called.
fn lower_data_copy_default(writer: &mut ClassWriter, class_signature: &ClassSignature) {
    let class = class_signature.name.as_str();
    let properties = &class_signature.properties;
    let mut descriptor = format!("(L{class};");
    for property in properties {
        descriptor.push_str(property.ty.descriptor());
    }
    descriptor.push_str(&format!("ILjava/lang/Object;)L{class};"));
    let mut method = writer.method(
        ACC_PUBLIC | ACC_STATIC | ACC_SYNTHETIC,
        "copy$default",
        &descriptor,
    );
    let mut entry = vec![VerificationType::Object(class.to_owned())];
    entry.extend(
        properties
            .iter()
            .map(|property| property.ty.verification_type()),
    );
    entry.push(VerificationType::Integer);
    entry.push(VerificationType::Object("java/lang/Object".to_owned()));
    method.set_entry_locals(entry);
    let mask = u8::try_from(properties.len() + 1).expect("too many properties");
    for (index, property) in properties.iter().enumerate() {
        let slot = u8::try_from(index + 1).expect("too many properties");
        let unchanged = method.new_label();
        method.load_int(mask);
        method.push_int(1 << index);
        method.int_op(IntOp::And);
        method.jump_if_zero(IntCompare::Eq, unchanged);
        method.load_reference(0);
        method.get_field(class, &property.name, property.ty.descriptor());
        store_value(&mut method, property.ty, slot);
        method.place(unchanged);
    }
    method.load_reference(0);
    for (index, property) in properties.iter().enumerate() {
        let slot = u8::try_from(index + 1).expect("too many properties");
        load_parameter(&mut method, property.ty, slot);
    }
    method.invoke_virtual(class, "copy", &data_copy_descriptor(class_signature));
    method.return_reference();
    method.set_max_locals(u16::try_from(properties.len() + 3).expect("too many properties"));
    let finished = method.finish();
    writer.add_method(finished);
}

/// `toString`, which spells out the properties as `Class(name=value, ...)`.
fn lower_data_to_string(
    writer: &mut ClassWriter,
    class_signature: &ClassSignature,
    descriptor_of_this: &str,
) {
    let class = class_signature.name.as_str();
    let mut method = writer.method(ACC_PUBLIC, "toString", "()Ljava/lang/String;");
    method.set_entry_locals(vec![VerificationType::Object(class.to_owned())]);
    method.method_annotation(NOT_NULL_ANNOTATION);
    method.new_object(STRING_BUILDER);
    method.dup();
    method.invoke_special(STRING_BUILDER, "<init>", "()V");
    for (index, property) in class_signature.properties.iter().enumerate() {
        let label = if index == 0 {
            format!("{class}({}=", property.name)
        } else {
            format!(", {}=", property.name)
        };
        method.ldc_string(&label);
        method.invoke_virtual(
            STRING_BUILDER,
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        );
        method.load_reference(0);
        method.get_field(class, &property.name, property.ty.descriptor());
        if property.ty.is_int_like() {
            method.invoke_virtual(STRING_BUILDER, "append", "(I)Ljava/lang/StringBuilder;");
        } else {
            method.invoke_virtual(
                STRING_BUILDER,
                "append",
                "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            );
        }
    }
    method.push_int(i32::from(b')'));
    method.invoke_virtual(STRING_BUILDER, "append", "(C)Ljava/lang/StringBuilder;");
    method.invoke_virtual(STRING_BUILDER, "toString", "()Ljava/lang/String;");
    method.return_reference();
    method.set_max_locals(1);
    method.local_variable("this", descriptor_of_this, 0);
    let finished = method.finish();
    writer.add_method(finished);
}

/// `hashCode`: `31 * h + hash(property)` over the properties, starting from the first one's hash.
fn lower_data_hash_code(
    writer: &mut ClassWriter,
    class_signature: &ClassSignature,
    descriptor_of_this: &str,
) {
    let class = class_signature.name.as_str();
    let mut method = writer.method(ACC_PUBLIC, "hashCode", "()I");
    method.set_entry_locals(vec![VerificationType::Object(class.to_owned())]);
    for (index, property) in class_signature.properties.iter().enumerate() {
        if index > 0 {
            method.load_int(1);
            method.push_int(31);
            method.int_op(IntOp::Multiply);
        }
        method.load_reference(0);
        method.get_field(class, &property.name, property.ty.descriptor());
        if property.ty == Ty::Int {
            method.invoke_static("java/lang/Integer", "hashCode", "(I)I");
        } else {
            method.invoke_virtual(STRING_CLASS, "hashCode", "()I");
        }
        if index > 0 {
            method.int_op(IntOp::Add);
        }
        method.store_int(1);
        if index == 0 {
            method.declare_local("result", "I", 1);
        }
    }
    method.load_int(1);
    method.return_int();
    method.set_max_locals(2);
    method.local_variable("this", descriptor_of_this, 0);
    let finished = method.finish();
    writer.add_method(finished);
}

/// `equals`: identity, then the class, then each property in turn.
fn lower_data_equals(
    writer: &mut ClassWriter,
    class_signature: &ClassSignature,
    descriptor_of_this: &str,
) {
    let class = class_signature.name.as_str();
    let mut method = writer.method(ACC_PUBLIC, "equals", "(Ljava/lang/Object;)Z");
    method.set_entry_locals(vec![
        VerificationType::Object(class.to_owned()),
        VerificationType::Object("java/lang/Object".to_owned()),
    ]);
    method.reserve_parameters(1);
    method.parameter_annotation(0, NULLABLE_ANNOTATION);
    let different = method.new_label();
    method.load_reference(0);
    method.load_reference(1);
    method.jump_if_same(false, different);
    method.push_int(1);
    method.return_int();
    method.place(different);
    let other_class = method.new_label();
    method.load_reference(1);
    method.instance_of(class);
    method.jump_if_zero(IntCompare::Ne, other_class);
    method.push_int(0);
    method.return_int();
    method.place(other_class);
    method.load_reference(1);
    method.check_cast(class);
    method.store_reference(2, class);
    for property in &class_signature.properties {
        let next = method.new_label();
        method.load_reference(0);
        method.get_field(class, &property.name, property.ty.descriptor());
        method.load_reference(2);
        method.get_field(class, &property.name, property.ty.descriptor());
        if property.ty == Ty::Int {
            method.jump_if_int(IntCompare::Eq, next);
        } else {
            method.invoke_static(
                INTRINSICS,
                "areEqual",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            );
            method.jump_if_zero(IntCompare::Ne, next);
        }
        method.push_int(0);
        method.return_int();
        method.place(next);
    }
    method.push_int(1);
    method.return_int();
    method.set_max_locals(3);
    method.local_variable("this", descriptor_of_this, 0);
    method.local_variable("other", "Ljava/lang/Object;", 1);
    let finished = method.finish();
    writer.add_method(finished);
}

/// The signatures of the members a data class generates that a call can name: `componentN`,
/// `hashCode` and `toString`. `copy` and `equals` are generated but not callable yet.
fn data_signatures(
    class: &Class,
    classes: &[&'static ClassType],
) -> Result<Vec<Signature>, CodegenError> {
    let properties = properties_of(class, classes)?;
    let mut signatures = Vec::new();
    for (index, property) in properties.iter().enumerate() {
        signatures.push(Signature {
            parameter_aliases: Vec::new(),
            return_alias: None,
            name: format!("component{}", index + 1),
            type_parameters: Vec::new(),
            open: false,
            synthetic: true,
            inline: false,
            visibility: Visibility::Public,
            abstract_member: false,
            parameter_names: Vec::new(),
            parameters: Vec::new(),
            defaults: Vec::new(),
            return_type: property.ty,
        });
    }
    signatures.push(Signature {
        parameter_aliases: Vec::new(),
        return_alias: None,
        name: "hashCode".to_owned(),
        type_parameters: Vec::new(),
        open: true,
        synthetic: true,
        inline: false,
        visibility: Visibility::Public,
        abstract_member: false,
        parameter_names: Vec::new(),
        parameters: Vec::new(),
        defaults: Vec::new(),
        return_type: Ty::Int,
    });
    signatures.push(Signature {
        parameter_aliases: Vec::new(),
        return_alias: None,
        name: "toString".to_owned(),
        type_parameters: Vec::new(),
        open: true,
        synthetic: true,
        inline: false,
        visibility: Visibility::Public,
        abstract_member: false,
        parameter_names: Vec::new(),
        parameters: Vec::new(),
        defaults: Vec::new(),
        return_type: Ty::String,
    });
    Ok(signatures)
}

/// The metadata of the members a data class generates: the component functions, `copy`, `equals`,
/// `hashCode` and `toString`, in the order kotlinc writes them.
fn data_metadata(class_signature: &ClassSignature) -> Vec<FunctionSignature> {
    let member = DEFAULT_FLAGS + SYNTHESIZED_MEMBER;
    let mut functions = Vec::new();
    for (index, property) in class_signature.properties.iter().enumerate() {
        functions.push(FunctionSignature {
            return_alias: None,
            type_parameters: Vec::new(),
            name: format!("component{}", index + 1),
            parameters: Vec::new(),
            return_type: property.ty.metadata_class().to_owned(),
            return_nullable: property.ty.is_nullable(),
            return_arguments: Vec::new(),
            return_type_parameter: None,
            jvm_descriptor: None,
            version_requirement: false,
            flags: member + OPERATOR_FUNCTION,
        });
    }
    functions.push(FunctionSignature {
        return_alias: None,
        type_parameters: Vec::new(),
        name: "copy".to_owned(),
        parameters: class_signature
            .properties
            .iter()
            .map(|property| ValueParameter {
                alias: None,
                vararg_element: None,
                name: property.name.clone(),
                class_name: property.ty.metadata_class().to_owned(),
                nullable: property.ty.is_nullable(),
                type_parameter: None,
                arguments: Vec::new(),
                declares_default: true,
            })
            .collect(),
        return_type: class_signature.name.clone(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        flags: member,
    });
    let overriding = member + OPEN_MODALITY + RETURN_VALUE_STATUS;
    functions.push(FunctionSignature {
        return_alias: None,
        type_parameters: Vec::new(),
        name: "equals".to_owned(),
        parameters: vec![ValueParameter {
            alias: None,
            vararg_element: None,
            name: "other".to_owned(),
            class_name: "kotlin/Any".to_owned(),
            nullable: true,
            type_parameter: None,
            arguments: Vec::new(),
            declares_default: false,
        }],
        return_type: "kotlin/Boolean".to_owned(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        flags: overriding + OPERATOR_FUNCTION,
    });
    functions.push(FunctionSignature {
        return_alias: None,
        type_parameters: Vec::new(),
        name: "hashCode".to_owned(),
        parameters: Vec::new(),
        return_type: "kotlin/Int".to_owned(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        flags: overriding,
    });
    functions.push(FunctionSignature {
        return_alias: None,
        type_parameters: Vec::new(),
        name: "toString".to_owned(),
        parameters: Vec::new(),
        return_type: "kotlin/String".to_owned(),
        return_nullable: false,
        return_arguments: Vec::new(),
        return_type_parameter: None,
        jvm_descriptor: None,
        version_requirement: false,
        flags: overriding,
    });
    functions
}

/// The synthetic constructor that a sealed class adds for its subclasses, which call it with a null
/// marker because the constructor of the sealed class is private.
/// The constructor of an `enum class`: private, with the name and the ordinal that `Enum` takes.
/// kotlinc gives it the generic signature `()V`, which leaves the two synthetic parameters out.
fn lower_enum_constructor(writer: &mut ClassWriter, class: &Class, descriptor_of_this: &str) {
    let mut method = writer.method(ACC_PRIVATE, "<init>", ENUM_CONSTRUCTOR_DESCRIPTOR);
    method.set_entry_locals(vec![
        VerificationType::Object(class.name.clone()),
        VerificationType::Object(STRING_CLASS.to_owned()),
        VerificationType::Integer,
    ]);
    method.signature("()V");
    method.line(class.line);
    method.load_reference(0);
    method.load_reference(1);
    method.load_int(2);
    method.invoke_special("java/lang/Enum", "<init>", ENUM_CONSTRUCTOR_DESCRIPTOR);
    method.return_void();
    method.set_max_locals(3);
    method.local_variable("this", descriptor_of_this, 0);
    method.local_variable("$enum$name", STRING_DESCRIPTOR, 1);
    method.local_variable("$enum$ordinal", "I", 2);
    let finished = method.finish();
    writer.add_method(finished);
}

/// A member of an interface without a body: public and abstract, with the nullability annotations
/// of its signature but no code, parameter checks or local variables.
fn lower_abstract_member(writer: &mut ClassWriter, signature: &Signature) {
    let descriptor = function_descriptor(&signature.parameters, signature.return_type);
    let mut method = writer.method(ACC_PUBLIC | ACC_ABSTRACT, &signature.name, &descriptor);
    if matches!(
        signature.return_type,
        Ty::String | Ty::StringList | Ty::IntList
    ) {
        method.method_annotation(NOT_NULL_ANNOTATION);
    }
    method.reserve_parameters(signature.parameters.len());
    for (index, ty) in signature.parameters.iter().enumerate() {
        match ty {
            Ty::String
            | Ty::Function0
            | Ty::Function1Int
            | Ty::StringList
            | Ty::IntList
            | Ty::StringArray
            | Ty::Class(_) => method.parameter_annotation(index, NOT_NULL_ANNOTATION),
            Ty::NullableString => method.parameter_annotation(index, NULLABLE_ANNOTATION),
            _ => {}
        }
    }
    let finished = method.finish();
    writer.add_method(finished);
}

/// The members kotlinc generates for an `enum class`, in its order: `values`, `valueOf`,
/// `getEntries`, the private `$values` that builds the array, and the static initializer that
/// creates the entries. The fields follow the initializer: the entries, `$VALUES` and `$ENTRIES`.
fn lower_enum_members(
    writer: &mut ClassWriter,
    class_name: &str,
    entries: &[String],
    line: u32,
    descriptor_of_this: &str,
) {
    let array = format!("[L{class_name};");
    let entries_descriptor = "Lkotlin/enums/EnumEntries;";

    let mut values = writer.method(ACC_PUBLIC | ACC_STATIC, "values", &format!("(){array}"));
    values.get_static(class_name, "$VALUES", &array);
    values.invoke_virtual("java/lang/Object", "clone", "()Ljava/lang/Object;");
    values.check_cast(&array);
    values.return_reference();
    values.set_max_locals(0);
    let finished = values.finish();
    writer.add_method(finished);

    let mut value_of = writer.method(
        ACC_PUBLIC | ACC_STATIC,
        "valueOf",
        &format!("({STRING_DESCRIPTOR}){descriptor_of_this}"),
    );
    value_of.set_entry_locals(vec![VerificationType::Object(STRING_CLASS.to_owned())]);
    value_of.ldc_class(class_name);
    value_of.load_reference(0);
    value_of.invoke_static(
        "java/lang/Enum",
        "valueOf",
        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
    );
    value_of.check_cast(class_name);
    value_of.return_reference();
    value_of.set_max_locals(1);
    value_of.local_variable("value", STRING_DESCRIPTOR, 0);
    let finished = value_of.finish();
    writer.add_method(finished);

    let mut get_entries = writer.method(
        ACC_PUBLIC | ACC_STATIC,
        "getEntries",
        &format!("(){entries_descriptor}"),
    );
    get_entries.signature(&format!("()Lkotlin/enums/EnumEntries<L{class_name};>;"));
    get_entries.method_annotation(NOT_NULL_ANNOTATION);
    get_entries.get_static(class_name, "$ENTRIES", entries_descriptor);
    get_entries.return_reference();
    get_entries.set_max_locals(0);
    let finished = get_entries.finish();
    writer.add_method(finished);

    let mut build = writer.method(
        ACC_PRIVATE | ACC_STATIC | ACC_FINAL | ACC_SYNTHETIC,
        "$values",
        &format!("(){array}"),
    );
    build.push_int(i32::try_from(entries.len()).expect("too many entries"));
    build.new_reference_array(class_name);
    build.store_reference(0, &array);
    for (index, entry) in entries.iter().enumerate() {
        build.load_reference(0);
        build.push_int(i32::try_from(index).expect("too many entries"));
        build.get_static(class_name, entry, descriptor_of_this);
        build.store_reference_element();
    }
    build.load_reference(0);
    build.return_reference();
    build.set_max_locals(1);
    let finished = build.finish();
    writer.add_method(finished);

    let mut initializer = writer.method(ACC_STATIC, "<clinit>", "()V");
    initializer.line(line);
    for (index, entry) in entries.iter().enumerate() {
        initializer.new_object(class_name);
        initializer.dup();
        initializer.ldc_string(entry);
        initializer.push_int(i32::try_from(index).expect("too many entries"));
        initializer.invoke_special(class_name, "<init>", ENUM_CONSTRUCTOR_DESCRIPTOR);
        initializer.put_static(class_name, entry, descriptor_of_this);
    }
    initializer.invoke_static(class_name, "$values", &format!("(){array}"));
    initializer.put_static(class_name, "$VALUES", &array);
    initializer.get_static(class_name, "$VALUES", &array);
    initializer.check_cast("[Ljava/lang/Enum;");
    initializer.invoke_static(
        "kotlin/enums/EnumEntriesKt",
        "enumEntries",
        "([Ljava/lang/Enum;)Lkotlin/enums/EnumEntries;",
    );
    initializer.put_static(class_name, "$ENTRIES", entries_descriptor);
    initializer.return_void();
    let finished = initializer.finish();
    writer.add_method(finished);

    for entry in entries {
        writer.add_field(
            ACC_PUBLIC | ACC_STATIC | ACC_FINAL | ACC_ENUM,
            entry,
            descriptor_of_this,
            &[],
        );
    }
    writer.add_field(
        ACC_PRIVATE | ACC_STATIC | ACC_FINAL | ACC_SYNTHETIC,
        "$VALUES",
        &array,
        &[],
    );
    writer.add_field(
        ACC_PRIVATE | ACC_STATIC | ACC_FINAL | ACC_SYNTHETIC,
        "$ENTRIES",
        entries_descriptor,
        &[],
    );
}

/// The singleton of an `object`: its public `INSTANCE` field, set by the static initializer, which
/// creates the one instance. kotlinc writes no line numbers or locals for it.
fn lower_object_instance(writer: &mut ClassWriter, class_name: &str, descriptor_of_this: &str) {
    let mut method = writer.method(ACC_STATIC, "<clinit>", "()V");
    method.new_object(class_name);
    method.dup();
    method.invoke_special(class_name, "<init>", "()V");
    method.put_static(class_name, "INSTANCE", descriptor_of_this);
    method.return_void();
    let finished = method.finish();
    writer.add_method(finished);
    writer.add_field(
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        "INSTANCE",
        descriptor_of_this,
        &["Lorg/jetbrains/annotations/NotNull;"],
    );
}

/// The `Companion` field of the class that declares a companion object, which the static
/// initializer creates with the companion's synthetic constructor and a `null` marker.
fn lower_companion_instance(writer: &mut ClassWriter, class_name: &str, companion: &str) {
    let companion_descriptor = format!("L{companion};");
    let mut method = writer.method(ACC_STATIC, "<clinit>", "()V");
    method.new_object(companion);
    method.dup();
    method.push_null();
    method.invoke_special(companion, "<init>", SEALED_CONSTRUCTOR_DESCRIPTOR);
    method.put_static(class_name, COMPANION_NAME, &companion_descriptor);
    method.return_void();
    let finished = method.finish();
    writer.add_method(finished);
    writer.add_field(
        ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        COMPANION_NAME,
        &companion_descriptor,
        &["Lorg/jetbrains/annotations/NotNull;"],
    );
}

/// Lists the companion objects that the class being written refers to, in `InnerClasses`.
fn visit_inner_classes(writer: &mut ClassWriter, context: &Context, companions: &[usize]) {
    for &index in companions {
        let companion = &context.classes[index];
        let outer = &context.classes[companion
            .companion_of
            .expect("a companion has an outer class")];
        writer.visit_inner_class(
            &companion.name,
            &outer.name,
            COMPANION_NAME,
            ACC_PUBLIC | ACC_STATIC | ACC_FINAL,
        );
    }
}

/// Records that the class being lowered refers to a companion object, once and in order.
fn refer_to_companion(context: &Context, index: usize) {
    let mut referenced = context.inner_classes.borrow_mut();
    if !referenced.contains(&index) {
        referenced.push(index);
    }
}

/// The synthetic constructor that takes a marker, which a sealed class's subclasses and a companion
/// object's static initializer call. It calls the constructor without parameters.
fn lower_marker_constructor(writer: &mut ClassWriter, class_name: &str, descriptor_of_this: &str) {
    let mut method = writer.method(
        ACC_PUBLIC | ACC_SYNTHETIC,
        "<init>",
        SEALED_CONSTRUCTOR_DESCRIPTOR,
    );
    method.set_entry_locals(vec![
        VerificationType::Object(class_name.to_owned()),
        VerificationType::Object(DEFAULT_CONSTRUCTOR_MARKER.to_owned()),
    ]);
    method.load_reference(0);
    method.invoke_special(class_name, "<init>", "()V");
    method.return_void();
    method.set_max_locals(2);
    method.local_variable("this", descriptor_of_this, 0);
    method.local_variable(
        "$constructor_marker",
        "Lkotlin/jvm/internal/DefaultConstructorMarker;",
        1,
    );
    let finished = method.finish();
    writer.add_method(finished);
}

fn lower_getter(
    writer: &mut ClassWriter,
    class_name: &str,
    property: &Property,
    descriptor_of_this: &str,
) {
    let mut method = writer.method(
        ACC_PUBLIC | ACC_FINAL,
        &getter_name(&property.name),
        &format!("(){}", property.ty.descriptor()),
    );
    method.set_entry_locals(vec![VerificationType::Object(class_name.to_owned())]);
    match property.ty {
        Ty::String => method.method_annotation(NOT_NULL_ANNOTATION),
        Ty::NullableString => method.method_annotation(NULLABLE_ANNOTATION),
        _ => {}
    }
    method.line(property.line);
    method.load_reference(0);
    method.get_field(class_name, &property.name, property.ty.descriptor());
    if property.ty.is_int_like() {
        method.return_int();
    } else {
        method.return_reference();
    }
    method.set_max_locals(1);
    method.local_variable("this", descriptor_of_this, 0);
    let finished = method.finish();
    writer.add_method(finished);
}

/// `get` and the property name with its first letter capitalized, as kotlinc names a getter.
fn getter_name(property: &str) -> String {
    let mut chars = property.chars();
    let capitalized = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    format!("get{capitalized}")
}

/// Lowers a member function. Slot 0 is `this`, and the parameters follow it.
fn lower_member(
    writer: &mut ClassWriter,
    context: &Context,
    index: usize,
    function: &Function,
    signature: &Signature,
    descriptor_of_this: &str,
) {
    let class = &context.classes[index];
    let parameters = parameters_of(signature);
    let descriptor = function_descriptor(&signature.parameters, signature.return_type);
    let access = ACC_PUBLIC | if signature.open { 0 } else { ACC_FINAL };
    let mut method = writer.method(access, &function.name, &descriptor);
    let mut entry = vec![VerificationType::Object(class.name.clone())];
    entry.extend(parameters.iter().map(|(_, ty)| ty.verification_type()));
    method.set_entry_locals(entry);
    if matches!(
        signature.return_type,
        Ty::String | Ty::StringList | Ty::IntList
    ) {
        method.method_annotation(NOT_NULL_ANNOTATION);
    }
    method.reserve_parameters(parameters.len());
    for (index, (_, ty)) in parameters.iter().enumerate() {
        match ty {
            Ty::String
            | Ty::Function0
            | Ty::Function1Int
            | Ty::StringList
            | Ty::IntList
            | Ty::StringArray
            | Ty::Class(_) => method.parameter_annotation(index, NOT_NULL_ANNOTATION),
            Ty::NullableString => method.parameter_annotation(index, NULLABLE_ANNOTATION),
            _ => {}
        }
    }
    for (index, (name, ty)) in parameters.iter().enumerate() {
        if matches!(ty, Ty::String | Ty::StringArray | Ty::Class(_)) {
            let slot = u8::try_from(index + 1).expect("too many parameters");
            method.load_reference(slot);
            method.ldc_string(name);
            method.invoke_static(
                INTRINSICS,
                "checkNotNullParameter",
                "(Ljava/lang/Object;Ljava/lang/String;)V",
            );
        }
    }
    let mut scope = Scope::member(index, class, &parameters);
    lower_statements(&mut method, context, &mut scope, &function.body);
    if !always_returns(&function.body) {
        method.line(function.end_line);
        method.return_void();
    }
    method.set_max_locals(u16::from(scope.max_slot));
    method.local_variable("this", descriptor_of_this, 0);
    for (index, (name, ty)) in parameters.iter().enumerate() {
        let slot = u16::try_from(index + 1).expect("too many parameters");
        method.local_variable(name, ty.descriptor(), slot);
    }
    let finished = method.finish();
    writer.add_method(finished);
}
/// The JVM class of a file facade: the file name without `.kt`, capitalized, plus `Kt`.
pub fn facade_class_name(source_file: &str) -> String {
    let stem = source_file.strip_suffix(".kt").unwrap_or(source_file);
    let mut chars = stem.chars();
    let mut name = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    name.push_str("Kt");
    name
}

/// The member function `name` that an unqualified call in `scope` dispatches on `this`, with the
/// index of the enclosing class. Members take precedence over top-level functions.
fn this_method<'a>(
    context: &'a Context,
    scope: &Scope,
    name: &str,
) -> Option<(usize, &'a Signature)> {
    let index = scope.class.filter(|_| scope.member)?;
    find_method(context, index, name).map(|signature| (index, signature))
}

/// The member function `name` of class `index`, or of the nearest superclass that declares it.
fn find_method<'a>(context: &'a Context, index: usize, name: &str) -> Option<&'a Signature> {
    let mut current = Some(index);
    for _ in 0..context.classes.len() {
        let class = &context.classes[current?];
        if let Some(method) = class.methods.iter().find(|method| method.name == name) {
            return Some(method);
        }
        current = class.superclass;
    }
    None
}

/// Checks the arguments of the superclass constructor call in a class header. They see the
/// constructor parameters.
fn check_super_constructor(
    context: &Context,
    index: usize,
    superclass: usize,
    call: &SuperCall,
) -> Result<(), CodegenError> {
    let class = &context.classes[index];
    let constructor = &context.classes[superclass].constructor;
    if constructor.parameters.len() != call.args.len() {
        return Err(unsupported(
            call.line,
            format!(
                "constructor of `{}` with {} arguments",
                call.name,
                call.args.len()
            ),
        ));
    }
    let scope = Scope::constructor(index, class, &parameters_of(&class.constructor));
    for (arg, expected) in call.args.iter().zip(&constructor.parameters) {
        if !check_value(context, &scope, arg, call.line)?.assignable_to(*expected) {
            return Err(unsupported(call.line, "argument of another type"));
        }
    }
    Ok(())
}

/// Whether a typealias may stand for this type: a plain `String`, `Int`, `Boolean`, `Char` or
/// `CharSequence`, which the metadata writes as the class's abbreviation.
fn alias_type_supported(ty: Ty) -> bool {
    matches!(
        ty,
        Ty::String | Ty::Int | Ty::Boolean | Ty::Char | Ty::CharSequence
    )
}

/// The type named `name` in a function with these type parameters.
fn type_named(name: &str, type_params: &[String], classes: &[&'static ClassType]) -> Option<Ty> {
    match type_params.iter().position(|param| param == name) {
        Some(index) => Some(Ty::Generic(index)),
        None => Ty::from_name(name).or_else(|| {
            classes
                .iter()
                .find(|class| class.name == name)
                .map(|class| Ty::Class(class))
        }),
    }
}

fn signature_of(
    function: &Function,
    classes: &[&'static ClassType],
) -> Result<Signature, CodegenError> {
    let type_params = &function.type_params;
    let return_type = match &function.return_type {
        None => Ty::Unit,
        Some(name) => match type_named(name, type_params, classes) {
            Some(Ty::NullableString) => {
                return Err(unsupported(function.line, "nullable return types"));
            }
            Some(Ty::Class(_)) => {
                return Err(unsupported(function.line, "class types as return types"));
            }
            Some(ty) if function.return_alias.is_some() && !alias_type_supported(ty) => {
                return Err(unsupported(function.line, "typealias of this type"));
            }
            Some(ty) => ty,
            None => return Err(unsupported(function.line, format!("return type `{name}`"))),
        },
    };
    if matches!(return_type, Ty::Function0 | Ty::Function1Int) {
        return Err(unsupported(function.line, "function types as return types"));
    }
    let mut parameters = Vec::with_capacity(function.parameters.len());
    let parameter_names = function.parameters.iter().map(|p| p.name.clone()).collect();
    for parameter in &function.parameters {
        let ty = parameter_type(parameter, type_params, classes)?;
        if parameter.alias.is_some() && !alias_type_supported(ty) {
            return Err(unsupported(parameter.line, "typealias of this type"));
        }
        parameters.push(ty);
    }
    if let Some(index) = function
        .parameters
        .iter()
        .position(|parameter| parameter.vararg)
    {
        if index + 1 != function.parameters.len() {
            return Err(unsupported(
                function.line,
                "a vararg parameter that is not the last",
            ));
        }
        if !type_params.is_empty() || function.inline || function.name == "main" {
            return Err(unsupported(
                function.line,
                "a vararg parameter in this function",
            ));
        }
    }
    Ok(Signature {
        name: function.name.clone(),
        type_parameters: type_params.clone(),
        open: function.open || function.overrides,
        synthetic: false,
        inline: function.inline,
        visibility: function.visibility,
        abstract_member: function.abstract_member,
        parameter_names,
        parameter_aliases: function
            .parameters
            .iter()
            .map(|p| p.alias.clone())
            .collect(),
        return_alias: function.return_alias.clone(),
        parameters,
        defaults: function
            .parameters
            .iter()
            .map(|p| p.default.clone())
            .collect(),
        return_type,
    })
}

/// The primary constructor of a class, which returns nothing.
fn constructor_signature(
    class: &Class,
    classes: &[&'static ClassType],
) -> Result<Signature, CodegenError> {
    if class
        .parameters
        .iter()
        .any(|p| p.type_name.starts_with('('))
    {
        return Err(unsupported(class.line, "function types in a class"));
    }
    if class.parameters.iter().any(|p| p.default.is_some()) {
        return Err(unsupported(
            class.line,
            "default values of constructor parameters",
        ));
    }
    let mut parameters = Vec::with_capacity(class.parameters.len());
    for parameter in &class.parameters {
        parameters.push(parameter_type(parameter, &[], classes)?);
    }
    Ok(Signature {
        parameter_aliases: Vec::new(),
        return_alias: None,
        name: "<init>".to_owned(),
        type_parameters: Vec::new(),
        open: false,
        synthetic: false,
        inline: false,
        visibility: Visibility::Public,
        abstract_member: false,
        parameter_names: class.parameters.iter().map(|p| p.name.clone()).collect(),
        parameters,
        defaults: Vec::new(),
        return_type: Ty::Unit,
    })
}

/// The `val` parameters of a primary constructor, in declaration order.
fn properties_of(
    class: &Class,
    classes: &[&'static ClassType],
) -> Result<Vec<Property>, CodegenError> {
    let mut properties = Vec::new();
    for parameter in class.parameters.iter().filter(|p| p.property) {
        let ty = parameter_type(parameter, &[], classes)?;
        if let Ty::Class(_) = ty {
            return Err(unsupported(parameter.line, "a property of a class type"));
        }
        properties.push(Property {
            name: parameter.name.clone(),
            ty,
            line: parameter.line,
        });
    }
    Ok(properties)
}

fn parameter_type(
    parameter: &Parameter,
    type_params: &[String],
    classes: &[&'static ClassType],
) -> Result<Ty, CodegenError> {
    match type_named(&parameter.type_name, type_params, classes) {
        Some(Ty::Unit) | None => Err(unsupported(
            parameter.line,
            format!("parameter type `{}`", parameter.type_name),
        )),
        Some(Ty::String) if parameter.vararg => Ok(Ty::StringArray),
        Some(_) if parameter.vararg => Err(unsupported(
            parameter.line,
            "vararg of a type other than String",
        )),
        Some(ty) => Ok(ty),
    }
}

fn metadata_signature(signature: &Signature) -> FunctionSignature {
    let jvm_descriptor = (!signature.type_parameters.is_empty() || is_vararg(signature))
        .then(|| function_descriptor(&signature.parameters, signature.return_type));
    FunctionSignature {
        return_alias: signature.return_alias.clone(),
        name: signature.name.clone(),
        type_parameters: signature.type_parameters.clone(),
        parameters: value_parameters(signature),
        return_type: signature.return_type.metadata_class().to_owned(),
        return_nullable: signature.return_type.is_nullable(),
        return_arguments: type_arguments_of(signature.return_type),
        return_type_parameter: type_parameter_of(signature, signature.return_type),
        jvm_descriptor,
        version_requirement: signature.inline
            && signature
                .parameters
                .iter()
                .any(|ty| matches!(ty, Ty::Function0 | Ty::Function1Int)),
        flags: visibility_flags(signature.visibility)
            + if signature.abstract_member {
                ABSTRACT_MODALITY
            } else if signature.open {
                OPEN_MODALITY
            } else {
                0
            }
            + if signature.inline {
                FUNCTION_FLAG_INLINE as i32
            } else {
                0
            },
    }
}

/// The metadata flags of a visibility: the default, `DEFAULT_FLAGS`, is public.
fn visibility_flags(visibility: Visibility) -> i32 {
    match visibility {
        Visibility::Public => DEFAULT_FLAGS,
        Visibility::Internal => 0,
        Visibility::Private => 2,
    }
}

/// The name of the type parameter that a type of `signature` is, if it is one.
fn type_parameter_of(signature: &Signature, ty: Ty) -> Option<String> {
    match ty {
        Ty::Generic(index) => Some(signature.type_parameters[index].clone()),
        _ => None,
    }
}

/// The type arguments that the metadata writes for a type: `kotlin/Unit` for `() -> Unit`.
fn type_arguments_of(ty: Ty) -> Vec<String> {
    match ty {
        Ty::StringArray => vec!["kotlin/String".to_owned()],
        Ty::Function0 => vec![UNIT_CLASS.to_owned()],
        Ty::Function1Int => vec!["kotlin/Int".to_owned(), "kotlin/Int".to_owned()],
        Ty::StringList => vec!["kotlin/String".to_owned()],
        Ty::IntList => vec!["kotlin/Int".to_owned()],
        _ => Vec::new(),
    }
}

fn value_parameters(signature: &Signature) -> Vec<ValueParameter> {
    signature
        .parameters
        .iter()
        .zip(&signature.parameter_names)
        .enumerate()
        .map(|(index, (ty, name))| ValueParameter {
            name: name.clone(),
            class_name: ty.metadata_class().to_owned(),
            nullable: ty.is_nullable(),
            type_parameter: type_parameter_of(signature, *ty),
            arguments: type_arguments_of(*ty),
            declares_default: signature.defaults.get(index).is_some_and(Option::is_some),
            alias: signature.parameter_aliases.get(index).cloned().flatten(),
            vararg_element: (*ty == Ty::StringArray).then(|| "kotlin/String".to_owned()),
        })
        .collect()
}

/// Whether a function needs a `Signature` attribute: it has type parameters, or a parameter whose
/// type has type arguments.
fn needs_signature(signature: &Signature) -> bool {
    !signature.type_parameters.is_empty()
        || signature
            .parameters
            .iter()
            .chain(std::iter::once(&signature.return_type))
            .any(|ty| {
                matches!(
                    ty,
                    Ty::Function0 | Ty::Function1Int | Ty::StringList | Ty::IntList
                )
            })
}

/// The generic signature of a function, such as `<T:Ljava/lang/Object;>(TT;)TT;`. The type
/// parameters are declared only when there are any.
fn generic_signature(signature: &Signature) -> String {
    let mut out = String::new();
    if !signature.type_parameters.is_empty() {
        out.push('<');
        for name in &signature.type_parameters {
            out.push_str(&format!("{name}:{OBJECT_DESCRIPTOR}"));
        }
        out.push('>');
    }
    out.push('(');
    for ty in &signature.parameters {
        out.push_str(&type_signature(signature, *ty));
    }
    out.push(')');
    out.push_str(&type_signature(signature, signature.return_type));
    out
}

fn type_signature(signature: &Signature, ty: Ty) -> String {
    match ty {
        Ty::Generic(index) => format!("T{};", signature.type_parameters[index]),
        Ty::Function0 => FUNCTION0_SIGNATURE.to_owned(),
        Ty::Function1Int => FUNCTION1_SIGNATURE.to_owned(),
        Ty::StringList => LIST_STRING_SIGNATURE.to_owned(),
        Ty::IntList => LIST_INT_SIGNATURE.to_owned(),
        other => other.descriptor().to_owned(),
    }
}

fn function_descriptor(parameters: &[Ty], return_type: Ty) -> String {
    let mut descriptor = String::from("(");
    for ty in parameters {
        descriptor.push_str(ty.descriptor());
    }
    descriptor.push(')');
    descriptor.push_str(return_type.descriptor());
    descriptor
}

fn signature_for<'a>(file: &'a FileInfo, function: &Function) -> &'a Signature {
    file.functions
        .iter()
        .find(|signature| signature.name == function.name)
        .expect("every function has a signature")
}

/// The top-level function that `name` refers to in `file`, with the index of the file that declares
/// it. Kotlin looks in the explicit imports first, then in the file's own package, then in the star
/// imports.
fn resolve_function<'a>(
    context: &'a Context,
    file: usize,
    name: &str,
    line: u32,
) -> Result<Option<(usize, &'a Signature)>, CodegenError> {
    let scope_file = &context.files[file];
    let explicit: Vec<(usize, &Signature)> = scope_file
        .imports
        .iter()
        .filter(|import| import.name.as_deref() == Some(name))
        .flat_map(|import| functions_in_package(context, &import.package, name))
        .collect();
    let same_package = functions_in_package(context, &scope_file.package, name);
    let star: Vec<(usize, &Signature)> = scope_file
        .imports
        .iter()
        .filter(|import| import.name.is_none())
        .flat_map(|import| functions_in_package(context, &import.package, name))
        .collect();
    for mut candidates in [explicit, same_package, star] {
        match candidates.len() {
            0 => continue,
            1 => return Ok(candidates.pop()),
            _ => return Err(unsupported(line, format!("ambiguous call of `{name}`"))),
        }
    }
    Ok(None)
}

/// The top-level functions named `name` in `package`, with the index of the file of each.
fn functions_in_package<'a>(
    context: &'a Context,
    package: &str,
    name: &str,
) -> Vec<(usize, &'a Signature)> {
    let mut found = Vec::new();
    for (index, file) in context.files.iter().enumerate() {
        if file.package == package {
            found.extend(
                file.functions
                    .iter()
                    .filter(|function| function.name == name)
                    .map(|function| (index, function)),
            );
        }
    }
    found
}

fn parameters_of(signature: &Signature) -> Vec<(String, Ty)> {
    signature
        .parameter_names
        .iter()
        .cloned()
        .zip(signature.parameters.iter().copied())
        .collect()
}

/// Checks the default values of a top-level function. Each is a literal of the type of its
/// parameter, which is `Int`, `String` or `Boolean`, and a parameter without a default comes before
/// those with one, so that calls leave out trailing arguments only.
fn check_defaults(function: &Function, signature: &Signature) -> Result<(), CodegenError> {
    if signature.defaults.iter().all(Option::is_none) {
        return Ok(());
    }
    if is_vararg(signature) {
        return Err(unsupported(
            function.line,
            "default values with a vararg parameter",
        ));
    }
    if function.name == "main" {
        return Err(unsupported(function.line, "default values in main"));
    }
    if !function.type_params.is_empty() {
        return Err(unsupported(
            function.line,
            "default values in generic functions",
        ));
    }
    if function.inline {
        return Err(unsupported(
            function.line,
            "default values in inline functions",
        ));
    }
    if function.parameters.len() > 32 {
        return Err(unsupported(
            function.line,
            "default values in functions with more than 32 parameters",
        ));
    }
    if needs_signature(signature) {
        return Err(unsupported(
            function.line,
            "default values beside parameters of function types or lists",
        ));
    }
    let mut seen_default = false;
    for (parameter, ty) in function.parameters.iter().zip(&signature.parameters) {
        let Some(value) = &parameter.default else {
            if seen_default {
                return Err(unsupported(
                    parameter.line,
                    "a parameter without a default value after one with a default value",
                ));
            }
            continue;
        };
        seen_default = true;
        if parameter.alias.is_some() {
            return Err(unsupported(
                parameter.line,
                "typealias parameters with default values",
            ));
        }
        if !matches!(
            (value, *ty),
            (Expr::Int(_), Ty::Int) | (Expr::Bool(_), Ty::Boolean) | (Expr::String(_), Ty::String)
        ) {
            return Err(unsupported(parameter.line, "default values of this type"));
        }
    }
    Ok(())
}

/// Checks a function's body, so that lowering never has to guess.
fn check_function(context: &Context, file: usize, function: &Function) -> Result<(), CodegenError> {
    let signature = signature_for(&context.files[file], function);
    let mut scope = Scope::new(file, &parameters_of(signature));
    check_statements(context, &mut scope, signature, &function.body)?;
    if signature.return_type != Ty::Unit && !always_returns(&function.body) {
        return Err(unsupported(
            function.end_line,
            "a function body that does not end in return",
        ));
    }
    Ok(())
}

fn check_statements(
    context: &Context,
    scope: &mut Scope,
    signature: &Signature,
    statements: &[Statement],
) -> Result<(), CodegenError> {
    for statement in statements {
        match statement {
            Statement::Expr { expr, line } => match expr {
                Expr::Call(call) if call.callee == "println" => {
                    check_println(context, scope, call, *line)?
                }
                Expr::Call(_) => {
                    check_value(context, scope, expr, *line)?;
                }
                Expr::Member { .. } | Expr::SuperCall { .. } => {
                    check_value(context, scope, expr, *line)?;
                }
                _ => return Err(unsupported(*line, "expression statements other than calls")),
            },
            Statement::Return { value, line, .. } => match (value, signature.return_type) {
                (None, Ty::Unit) => {}
                (
                    Some(value),
                    expected @ (Ty::Int
                    | Ty::Boolean
                    | Ty::Char
                    | Ty::String
                    | Ty::StringList
                    | Ty::IntList
                    | Ty::Generic(_)),
                ) => {
                    if check_value(context, scope, value, *line)? != expected {
                        return Err(unsupported(*line, "returning a value of another type"));
                    }
                }
                _ => return Err(unsupported(*line, "return with a value of another type")),
            },
            Statement::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                check_condition(context, scope, condition)?;
                check_block(context, scope, signature, then_body)?;
                if let Some(else_body) = else_body {
                    check_block(context, scope, signature, else_body)?;
                }
            }
            Statement::Local {
                name,
                mutable,
                value,
                line,
            } => {
                let ty = check_value(context, scope, value, *line)?;
                if ty == Ty::Unit {
                    return Err(unsupported(*line, "local values of type Unit"));
                }
                if ty == Ty::Erased {
                    return Err(unsupported(*line, "a local bound to a generic call"));
                }
                if matches!(ty, Ty::Function0 | Ty::Function1Int) {
                    return Err(unsupported(*line, "local values of function type"));
                }
                if let Ty::Class(_) = ty
                    && !is_parameter_copy(scope, value)
                {
                    return Err(unsupported(
                        *line,
                        "a local of a class type that is not a copy of a parameter",
                    ));
                }
                check_fresh_name(scope, name, *line)?;
                scope.declare(name, ty, *mutable);
            }
            Statement::Assign { name, value, line } => {
                let binding = scope
                    .resolve(name)
                    .ok_or_else(|| unsupported(*line, format!("reference to `{name}`")))?;
                if !binding.mutable {
                    return Err(unsupported(
                        *line,
                        format!("assignment to `{name}`, which is not a var"),
                    ));
                }
                if check_value(context, scope, value, *line)? != binding.ty {
                    return Err(unsupported(*line, "assignment of a value of another type"));
                }
            }
            Statement::While {
                condition, body, ..
            } => {
                check_condition(context, scope, condition)?;
                scope.loop_depth += 1;
                check_block(context, scope, signature, body)?;
                scope.loop_depth -= 1;
            }
            Statement::For {
                name,
                from,
                to,
                body,
                line,
            } => {
                if check_value(context, scope, from, *line)? != Ty::Int
                    || check_value(context, scope, to, *line)? != Ty::Int
                {
                    return Err(unsupported(*line, "a range of values other than Int"));
                }
                match to {
                    Expr::Int(end) if *end == i32::MAX => {
                        return Err(unsupported(*line, "a range ending at the largest Int"));
                    }
                    Expr::Name(end) if scope.resolve(end).is_some_and(|b| b.property) => {
                        return Err(unsupported(*line, "a range ending at a property"));
                    }
                    Expr::Int(_) | Expr::Name(_) => {}
                    _ => {
                        return Err(unsupported(
                            *line,
                            "a range end other than a literal or a name",
                        ));
                    }
                }
                check_fresh_name(scope, name, *line)?;
                let mark = scope.locals.len();
                scope.declare(name, Ty::Int, false);
                scope.loop_depth += 1;
                check_statements(context, scope, signature, body)?;
                scope.loop_depth -= 1;
                scope.locals.truncate(mark);
            }
            Statement::When(when) => {
                check_when(context, scope, Some(signature), when, false)?;
            }
            Statement::Break { line } | Statement::Continue { line } => {
                if scope.loop_depth == 0 {
                    return Err(unsupported(*line, "break or continue outside a loop"));
                }
            }
        }
    }
    Ok(())
}

fn check_block(
    context: &Context,
    scope: &mut Scope,
    signature: &Signature,
    statements: &[Statement],
) -> Result<(), CodegenError> {
    let mark = scope.locals.len();
    check_statements(context, scope, signature, statements)?;
    scope.locals.truncate(mark);
    Ok(())
}

fn check_fresh_name(scope: &Scope, name: &str, line: u32) -> Result<(), CodegenError> {
    if scope.resolve(name).is_some_and(|binding| !binding.property) {
        return Err(unsupported(line, format!("redeclaration of `{name}`")));
    }
    Ok(())
}

fn check_condition(
    context: &Context,
    scope: &Scope,
    condition: &Condition,
) -> Result<(), CodegenError> {
    match condition {
        Condition::Compare(comparison) => {
            let left = check_value(context, scope, &comparison.left, comparison.line)?;
            let right = check_value(context, scope, &comparison.right, comparison.line)?;
            if left == right && matches!(left, Ty::Int | Ty::Char) {
                Ok(())
            } else {
                Err(unsupported(
                    comparison.line,
                    "comparison of values other than Int or Char",
                ))
            }
        }
        Condition::Truth { value, line } => {
            if check_value(context, scope, value, *line)? == Ty::Boolean {
                Ok(())
            } else {
                Err(unsupported(*line, "a condition that is not Boolean"))
            }
        }
        Condition::Not(inner) => check_condition(context, scope, inner),
        Condition::And(left, right) | Condition::Or(left, right) => {
            check_condition(context, scope, left)?;
            check_condition(context, scope, right)
        }
    }
}

fn check_println(
    context: &Context,
    scope: &Scope,
    call: &Call,
    line: u32,
) -> Result<(), CodegenError> {
    match call.args.as_slice() {
        [arg] => match check_value(context, scope, arg, line)? {
            Ty::String
            | Ty::NullableString
            | Ty::Int
            | Ty::Boolean
            | Ty::Char
            | Ty::StringList
            | Ty::IntList
            | Ty::Class(_)
            | Ty::Generic(_)
            | Ty::Erased => Ok(()),
            Ty::Unit
            | Ty::CharSequence
            | Ty::Function0
            | Ty::Function1Int
            | Ty::ObjectArray
            | Ty::StringArray => Err(unsupported(line, "printing a value of this type")),
        },
        _ => Err(unsupported(line, "println with other than one argument")),
    }
}

/// Whether `value` names a parameter that is neither shadowed nor smart cast. A local copied from
/// such a parameter has the parameter's declared type, which is all kotlinc's data flow knows of it.
fn is_parameter_copy(scope: &Scope, value: &Expr) -> bool {
    let Expr::Name(name) = value else {
        return false;
    };
    scope
        .parameters
        .iter()
        .any(|(parameter, _)| parameter == name)
        && scope.locals.iter().all(|local| local.name != *name)
        && scope.narrowed.iter().all(|(narrowed, _)| narrowed != name)
}

/// The function type of `name` when it is a parameter of function type, which a call may invoke.
fn function_value(scope: &Scope, name: &str) -> Option<Ty> {
    match scope.resolve(name) {
        Some(Binding {
            ty: ty @ (Ty::Function0 | Ty::Function1Int),
            ..
        }) => Some(ty),
        _ => None,
    }
}

/// Checks a call of a function value: a `Function0` takes no arguments and yields `Unit`, and a
/// `Function1Int` takes an `Int` and yields an `Int`.
fn check_function_value_call(
    context: &Context,
    scope: &Scope,
    function: Ty,
    call: &Call,
) -> Result<Ty, CodegenError> {
    match (function, call.args.as_slice()) {
        (Ty::Function0, []) => Ok(Ty::Unit),
        (Ty::Function1Int, [arg]) => {
            if check_value(context, scope, arg, call.line)? == Ty::Int {
                Ok(Ty::Int)
            } else {
                Err(unsupported(
                    call.line,
                    "a call of a function value with an argument of another type",
                ))
            }
        }
        _ => Err(unsupported(
            call.line,
            "a call of a function value with these arguments",
        )),
    }
}

/// The function declared `inline` in the file with this name, if there is one.
fn inline_function<'a>(context: &'a Context, file: usize, name: &str) -> Option<&'a Function> {
    context.files[file]
        .inline_functions
        .iter()
        .find(|function| function.name == name)
}

/// Checks an inline call. The function takes one `() -> Unit` parameter, and its body is calls that
/// do not take lambdas, which may invoke the parameter.
fn check_inline_call(
    context: &Context,
    scope: &Scope,
    function: &Function,
    call: &Call,
) -> Result<Ty, CodegenError> {
    let (body, end_line, line) = match call.args.as_slice() {
        [
            Expr::Lambda {
                parameter: None,
                body,
                end_line,
                line,
            },
        ] => (body, *end_line, *line),
        _ => {
            return Err(unsupported(
                call.line,
                "an inline call without a lambda argument",
            ));
        }
    };
    if function.parameters.len() != 1
        || function.parameters[0].type_name != "() -> Unit"
        || !matches!(function.return_type.as_deref(), None | Some("Unit"))
    {
        return Err(unsupported(
            call.line,
            "an inline function other than one taking () -> Unit",
        ));
    }
    let calls_only = |statement: &Statement| {
        matches!(
            statement,
            Statement::Expr { expr: Expr::Call(inner), .. }
                if inner.args.iter().all(|arg| !matches!(arg, Expr::Lambda { .. }))
        )
    };
    if function.body.is_empty() || !function.body.iter().all(calls_only) {
        return Err(unsupported(
            function.line,
            "inline bodies other than calls without lambdas",
        ));
    }
    check_lambda(context, scope, None, body, line)?;
    let mut inner = Scope::new(scope.file, &[]);
    inner.inlined.push(InlinedLambda {
        name: function.parameters[0].name.clone(),
        body: body.clone(),
        end_line,
        caller: scope.clone(),
        marker: String::new(),
    });
    let unit = unit_signature();
    check_statements(context, &mut inner, &unit, &function.body)?;
    Ok(Ty::Unit)
}

/// The signature of a function that returns `Unit` and takes nothing, for checking a body.
fn unit_signature() -> Signature {
    Signature {
        parameter_aliases: Vec::new(),
        return_alias: None,
        name: "body".to_owned(),
        type_parameters: Vec::new(),
        open: false,
        inline: false,
        visibility: Visibility::Public,
        abstract_member: false,
        synthetic: false,
        parameter_names: Vec::new(),
        parameters: Vec::new(),
        defaults: Vec::new(),
        return_type: Ty::Unit,
    }
}

/// Checks a lambda literal. A lambda without a parameter is a `Function0`, whose body is calls. A
/// lambda with one `Int` parameter is a `Function1Int`, whose body is one `Int` expression.
fn check_lambda(
    context: &Context,
    scope: &Scope,
    parameter: Option<&str>,
    body: &[Statement],
    line: u32,
) -> Result<Ty, CodegenError> {
    if scope.class.is_some() {
        return Err(unsupported(line, "lambdas in a class"));
    }
    let Some(name) = parameter else {
        for statement in body {
            match statement {
                Statement::Expr {
                    expr: Expr::Call(call),
                    ..
                } if call
                    .args
                    .iter()
                    .all(|arg| !matches!(arg, Expr::Lambda { .. })) => {}
                _ => return Err(unsupported(line, "lambda bodies other than calls")),
            }
        }
        let unit = Signature {
            parameter_aliases: Vec::new(),
            return_alias: None,
            name: "lambda".to_owned(),
            type_parameters: Vec::new(),
            open: false,
            synthetic: false,
            inline: false,
            visibility: Visibility::Public,
            abstract_member: false,
            parameter_names: Vec::new(),
            parameters: Vec::new(),
            defaults: Vec::new(),
            return_type: Ty::Unit,
        };
        let mut lambda = Scope::new(scope.file, &[]);
        check_statements(context, &mut lambda, &unit, body)?;
        return Ok(Ty::Function0);
    };
    match body {
        [Statement::Expr { expr, .. }] => {
            let lambda = Scope::new(scope.file, &[(name.to_owned(), Ty::Int)]);
            if check_value(context, &lambda, expr, line)? != Ty::Int {
                return Err(unsupported(line, "a lambda result other than Int"));
            }
            Ok(Ty::Function1Int)
        }
        _ => Err(unsupported(line, "a lambda body other than one expression")),
    }
}

/// Returns the type of a value expression, checking everything it refers to.
fn check_value(
    context: &Context,
    scope: &Scope,
    value: &Expr,
    line: u32,
) -> Result<Ty, CodegenError> {
    match value {
        Expr::Lambda {
            parameter,
            body,
            line: start,
            ..
        } => check_lambda(context, scope, parameter.as_deref(), body, *start),
        Expr::Is { line, .. } => Err(unsupported(*line, "an `is` check outside a `when` branch")),
        Expr::String(_) => Ok(Ty::String),
        Expr::Int(_) => Ok(Ty::Int),
        Expr::Bool(_) => Ok(Ty::Boolean),
        Expr::Test(condition) => {
            check_condition(context, scope, condition)?;
            Ok(Ty::Boolean)
        }
        Expr::Char(_) => Ok(Ty::Char),
        Expr::Null => Ok(Ty::NullableString),
        Expr::Template(parts) => {
            for part in parts {
                if let Part::Name(name) = part {
                    match scope.resolve(name) {
                        Some(Binding {
                            ty: Ty::String | Ty::NullableString | Ty::Int,
                            ..
                        }) => {}
                        Some(_) => {
                            return Err(unsupported(line, "templates over values of another type"));
                        }
                        None => return Err(unsupported(line, format!("reference to `{name}`"))),
                    }
                }
            }
            Ok(Ty::String)
        }
        Expr::Name(name) => scope
            .resolve(name)
            .map(|binding| binding.ty)
            .ok_or_else(|| unsupported(line, format!("reference to `{name}`"))),
        Expr::Binary {
            left, right, line, ..
        } => {
            let left_ty = check_value(context, scope, left, *line)?;
            let right_ty = check_value(context, scope, right, *line)?;
            if left_ty == Ty::Int && right_ty == Ty::Int {
                Ok(Ty::Int)
            } else {
                Err(unsupported(*line, "arithmetic on values other than Int"))
            }
        }
        Expr::Elvis { left, right, line } => {
            if check_value(context, scope, left, *line)? != Ty::NullableString {
                return Err(unsupported(*line, "`?:` on a value that is not nullable"));
            }
            match check_value(context, scope, right, *line)? {
                Ty::String => Ok(Ty::String),
                _ => Err(unsupported(
                    *line,
                    "`?:` with a right side other than String",
                )),
            }
        }
        Expr::NotNull { expr, line } => match check_value(context, scope, expr, *line)? {
            Ty::String | Ty::NullableString => Ok(Ty::String),
            _ => Err(unsupported(*line, "`!!` on a value other than String")),
        },
        Expr::Member {
            receiver,
            name,
            args,
            line,
        } => {
            if let Some(owner) = java_static_owner(context, scope, receiver, *line)? {
                return match resolve_java_static(context, scope, &owner, name, args, *line)? {
                    Some(call) => Ok(call.return_type),
                    None => Err(unsupported(*line, format!("member `{name}` of `{owner}`"))),
                };
            }
            if let Some(function) = inline_function_of(context, scope, receiver, name, args) {
                return check_inline(context, scope, function, &args[0], *line);
            }
            let receiver_ty = match object_receiver(context, scope, receiver) {
                Some(index) => Ty::Class(context.classes[index].ty),
                None => check_value(context, scope, receiver, *line)?,
            };
            let Ty::Class(class_type) = receiver_ty else {
                let call = resolve_library_call(
                    context,
                    scope,
                    Some(check_value(context, scope, receiver, *line)?),
                    name,
                    args,
                    *line,
                    &[],
                )?;
                return match call {
                    Some(call) => Ok(call.return_type),
                    None => Err(unsupported(*line, format!("member `{name}`"))),
                };
            };
            let method = find_method(context, class_type.index, name)
                .ok_or_else(|| unsupported(*line, format!("member `{name}`")))?;
            if method.parameters.len() != args.len() {
                return Err(unsupported(
                    *line,
                    format!("member `{name}` with {} arguments", args.len()),
                ));
            }
            for (arg, expected) in args.iter().zip(&method.parameters) {
                if !check_value(context, scope, arg, *line)?.assignable_to(*expected) {
                    return Err(unsupported(*line, "argument of another type"));
                }
            }
            Ok(method.return_type)
        }
        Expr::SuperCall { name, args, line } => {
            let index = scope
                .class
                .ok_or_else(|| unsupported(*line, "super outside a class member"))?;
            let superclass = context.classes[index]
                .superclass
                .ok_or_else(|| unsupported(*line, "super in a class without a superclass"))?;
            let method = find_method(context, superclass, name)
                .ok_or_else(|| unsupported(*line, format!("member `{name}` of the superclass")))?;
            if method.parameters.len() != args.len() {
                return Err(unsupported(
                    *line,
                    format!("member `{name}` with {} arguments", args.len()),
                ));
            }
            for (arg, expected) in args.iter().zip(&method.parameters) {
                if !check_value(context, scope, arg, *line)?.assignable_to(*expected) {
                    return Err(unsupported(*line, "argument of another type"));
                }
            }
            Ok(method.return_type)
        }
        Expr::Call(call) => {
            if call.callee == "println" {
                return Err(unsupported(call.line, "println used as a value"));
            }
            if scope.inlined_lambda(&call.callee).is_some() {
                return if call.args.is_empty() {
                    Ok(Ty::Unit)
                } else {
                    Err(unsupported(call.line, "an inlined lambda with arguments"))
                };
            }
            if let Some(function) = inline_function(context, scope.file, &call.callee) {
                return check_inline_call(context, scope, function, call);
            }
            if let Some(function) = function_value(scope, &call.callee) {
                return check_function_value_call(context, scope, function, call);
            }
            if let Some((_, method)) = this_method(context, scope, &call.callee) {
                if method.parameters.len() != call.args.len() {
                    return Err(unsupported(
                        call.line,
                        format!(
                            "member `{}` with {} arguments",
                            call.callee,
                            call.args.len()
                        ),
                    ));
                }
                for (arg, expected) in call.args.iter().zip(&method.parameters) {
                    if !check_value(context, scope, arg, call.line)?.assignable_to(*expected) {
                        return Err(unsupported(call.line, "argument of another type"));
                    }
                }
                return Ok(method.return_type);
            }
            if let Some((_, callee)) =
                resolve_function(context, scope.file, &call.callee, call.line)?
            {
                if is_vararg(callee) {
                    check_vararg_call(context, scope, callee, call)?;
                    return Ok(callee.return_type);
                }
                omitted_mask(callee, &call.callee, call.args.len(), call.line)?;
                let mut arguments = Vec::with_capacity(call.args.len());
                for arg in &call.args {
                    arguments.push(check_value(context, scope, arg, call.line)?);
                }
                let bindings = bind_type_arguments(callee, &arguments, call.line)?;
                for (declared, actual) in callee.parameters.iter().zip(&arguments) {
                    if !actual.assignable_to(instantiate(*declared, &bindings)) {
                        return Err(unsupported(call.line, "argument of another type"));
                    }
                }
                return Ok(call_result(callee.return_type, &bindings));
            }
            match context
                .classes
                .iter()
                .position(|class| class.name == call.callee)
            {
                Some(index) => {
                    if context.classes[index].sealed {
                        return Err(unsupported(call.line, "instantiating a sealed class"));
                    }
                    let constructor = &context.classes[index].constructor;
                    if constructor.parameters.len() != call.args.len() {
                        return Err(unsupported(
                            call.line,
                            format!(
                                "constructor of `{}` with {} arguments",
                                call.callee,
                                call.args.len()
                            ),
                        ));
                    }
                    for (arg, expected) in call.args.iter().zip(&constructor.parameters) {
                        if !check_value(context, scope, arg, call.line)?.assignable_to(*expected) {
                            return Err(unsupported(call.line, "argument of another type"));
                        }
                    }
                    Ok(Ty::Class(context.classes[index].ty))
                }
                None => match resolve_library_call(
                    context,
                    scope,
                    None,
                    &call.callee,
                    &call.args,
                    call.line,
                    &call.type_args,
                )? {
                    Some(library) => Ok(library.return_type),
                    None => Err(unsupported(call.line, format!("call to `{}`", call.callee))),
                },
            }
        }
        Expr::When(when) => {
            let mut local = scope.clone();
            check_when(context, &mut local, None, when, true)
        }
        Expr::Property {
            receiver,
            name,
            line,
        } if enum_entry_of(context, scope, receiver, name).is_some() => {
            let index =
                enum_entry_of(context, scope, receiver, name).expect("checked by the guard");
            Ok(Ty::Class(context.classes[index].ty))
        }
        Expr::Property {
            receiver,
            name,
            line,
        } => match check_value(context, scope, receiver, *line)? {
            Ty::Class(class_type) => find_property(context, class_type.index, name)
                .map(|property| property.ty)
                .ok_or_else(|| unsupported(*line, format!("property `{name}`"))),
            Ty::String if name == "length" => Ok(Ty::Int),
            _ => Err(unsupported(*line, format!("property `{name}`"))),
        },
    }
}
/// Checks a `when` over an `Int` local or parameter, whose conditions are `Int` constants. As an
/// expression it needs an `else` branch and branches of one type, which is returned. A statement
/// has type `Unit`. A statement form needs `signature`, for the `return`s in its bodies.
fn check_when(
    context: &Context,
    scope: &mut Scope,
    signature: Option<&Signature>,
    when: &When,
    expression: bool,
) -> Result<Ty, CodegenError> {
    if let Some(Binding {
        ty: Ty::Class(subject),
        ..
    }) = scope.resolve(&when.subject)
    {
        return check_is_when(context, scope, signature, when, subject, expression);
    }
    match scope.resolve(&when.subject) {
        Some(Binding {
            ty: Ty::Int,
            property: false,
            ..
        }) => {}
        _ => {
            return Err(unsupported(
                when.line,
                "a `when` on a subject other than an Int local or parameter",
            ));
        }
    }
    let mut values = Vec::new();
    for branch in &when.branches {
        for condition in &branch.conditions {
            if !matches!(condition, Expr::Int(_)) {
                return Err(unsupported(
                    branch.line,
                    "a `when` condition other than an Int constant",
                ));
            }
        }
        check_when_branch(context, scope, signature, branch, expression, &mut values)?;
    }
    match &when.else_branch {
        Some(branch) => {
            check_when_branch(context, scope, signature, branch, expression, &mut values)?
        }
        None if expression => {
            return Err(unsupported(when.line, "a `when` expression without `else`"));
        }
        None => {}
    }
    when_type(when, &values, expression)
}

/// The type of a `when` from the types of its branch values: `Unit` for a statement.
fn when_type(when: &When, values: &[Ty], expression: bool) -> Result<Ty, CodegenError> {
    if !expression {
        return Ok(Ty::Unit);
    }
    let ty = values[0];
    if values.iter().any(|value| *value != ty) || ty == Ty::Unit {
        return Err(unsupported(
            when.line,
            "a `when` expression whose branches differ in type",
        ));
    }
    Ok(ty)
}

/// Checks a `when` over a value of a class of the file. Each branch has one `is` check on a
/// subclass, and its body sees the subject smart cast to that subclass. Without an `else`, the
/// checks must cover every subclass, which kotlinc requires of a sealed subject.
fn check_is_when(
    context: &Context,
    scope: &mut Scope,
    signature: Option<&Signature>,
    when: &When,
    subject: &'static ClassType,
    expression: bool,
) -> Result<Ty, CodegenError> {
    let mut covered = Vec::with_capacity(when.branches.len());
    for branch in &when.branches {
        let class = is_check(context, subject, branch)?;
        if covered.contains(&class) {
            return Err(unsupported(branch.line, "a repeated `is` check"));
        }
        covered.push(class);
    }
    if when.else_branch.is_none() && !is_covered(context, subject.index, &covered) {
        return Err(unsupported(
            when.line,
            "a `when` over a class without `else` that does not cover its subclasses",
        ));
    }
    let mut values = Vec::new();
    for branch in &when.branches {
        let class = is_check(context, subject, branch)?;
        scope
            .narrowed
            .push((when.subject.clone(), Ty::Class(context.classes[class].ty)));
        let checked = check_when_branch(context, scope, signature, branch, expression, &mut values);
        scope.narrowed.pop();
        checked?;
    }
    if let Some(branch) = &when.else_branch {
        check_when_branch(context, scope, signature, branch, expression, &mut values)?;
    }
    when_type(when, &values, expression)
}

/// The subclass of `subject` that a branch of a `when` over a class tests with `is`.
fn is_check(
    context: &Context,
    subject: &ClassType,
    branch: &WhenBranch,
) -> Result<usize, CodegenError> {
    let [Expr::Is { class, line }] = branch.conditions.as_slice() else {
        return Err(unsupported(
            branch.line,
            "a `when` over a class with a condition other than one `is` check",
        ));
    };
    let index = context
        .classes
        .iter()
        .position(|other| other.name == *class)
        .ok_or_else(|| unsupported(*line, format!("`is {class}` outside this file")))?;
    if !context.classes[index].ty.ancestors.contains(&subject.index) {
        return Err(unsupported(
            *line,
            format!("`is {class}`, which is not a subclass of the subject"),
        ));
    }
    Ok(index)
}

/// Whether the `is` checks of `covered` match every instance of the class `index`: the class is a
/// subclass of a checked class, or it is sealed and each of its subclasses is matched.
fn is_covered(context: &Context, index: usize, covered: &[usize]) -> bool {
    let class = &context.classes[index];
    if covered
        .iter()
        .any(|&checked| checked == index || class.ty.ancestors.contains(&checked))
    {
        return true;
    }
    if !class.sealed {
        return false;
    }
    let children: Vec<usize> = (0..context.classes.len())
        .filter(|&child| context.classes[child].superclass == Some(index))
        .collect();
    !children.is_empty()
        && children
            .iter()
            .all(|&child| is_covered(context, child, covered))
}

fn check_when_branch(
    context: &Context,
    scope: &mut Scope,
    signature: Option<&Signature>,
    branch: &WhenBranch,
    expression: bool,
    values: &mut Vec<Ty>,
) -> Result<(), CodegenError> {
    if expression {
        let Some(value) = &branch.value else {
            return Err(unsupported(
                branch.line,
                "a block as the value of a `when` branch",
            ));
        };
        values.push(check_value(context, scope, value, branch.line)?);
        return Ok(());
    }
    let signature = signature.expect("a statement `when` has a signature");
    let mark = scope.locals.len();
    check_statements(context, scope, signature, &when_branch_statements(branch))?;
    scope.locals.truncate(mark);
    Ok(())
}

/// The statements of a branch in statement form: a single expression is an expression statement.
fn when_branch_statements(branch: &WhenBranch) -> Vec<Statement> {
    match &branch.value {
        Some(value) => vec![Statement::Expr {
            expr: value.clone(),
            line: branch.line,
        }],
        None => branch.body.clone(),
    }
}

/// Whether a `when` branch never completes normally, so that no `goto` follows it.
fn when_branch_returns(branch: &WhenBranch) -> bool {
    branch.value.is_none() && always_returns(&branch.body)
}

/// Lowers a `when`. One constant selects a branch with an `if`. Two or more constants use a
/// `tableswitch`, or a `lookupswitch` when the constants are sparse, as kotlinc does. As an
/// expression every branch leaves its value on the stack, and the result type is returned.
fn lower_when(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    when: &When,
    expression: bool,
) -> Ty {
    if let Some(Binding {
        ty: Ty::Class(subject),
        ..
    }) = scope.resolve(&when.subject)
    {
        return lower_is_when(method, context, scope, when, subject, expression);
    }
    method.line(when.line);
    let ty = if expression {
        let first = when
            .branches
            .iter()
            .chain(&when.else_branch)
            .find_map(|branch| branch.value.as_ref())
            .expect("checked before lowering");
        check_value(context, scope, first, when.line).expect("checked before lowering")
    } else {
        Ty::Unit
    };
    let binding = scope
        .resolve(&when.subject)
        .expect("checked before lowering");
    // The distinct constants, each with the branch it selects. A repeated constant is unreachable.
    let mut cases: Vec<(i32, usize)> = Vec::new();
    for (index, branch) in when.branches.iter().enumerate() {
        for condition in &branch.conditions {
            let Expr::Int(value) = condition else {
                unreachable!("checked before lowering")
            };
            if !cases.iter().any(|(case, _)| *case == *value) {
                cases.push((*value, index));
            }
        }
    }
    let end = method.new_label();
    let else_label = method.new_label();
    let branch_labels: Vec<Label> = when.branches.iter().map(|_| method.new_label()).collect();
    let mut reachable = vec![false; when.branches.len()];
    for (_, index) in &cases {
        reachable[*index] = true;
    }
    let last_reachable = reachable.iter().rposition(|&reached| reached);
    let exit_is_next = |index: usize| when.else_branch.is_none() && Some(index) == last_reachable;

    if cases.len() > 1 {
        method.load_int(binding.slot);
        let mut sorted: Vec<(i32, Label)> = cases
            .iter()
            .map(|&(value, index)| (value, branch_labels[index]))
            .collect();
        sorted.sort_by_key(|&(value, _)| value);
        let low = sorted[0].0;
        let high = sorted[sorted.len() - 1].0;
        let range = i64::from(high) - i64::from(low) + 1;
        if range > 2 * sorted.len() as i64 {
            method.lookup_switch(else_label, &sorted);
        } else {
            let targets: Vec<Label> = (0..range)
                .map(|offset| {
                    let value = (i64::from(low) + offset) as i32;
                    sorted
                        .iter()
                        .find(|(case, _)| *case == value)
                        .map_or(else_label, |&(_, label)| label)
                })
                .collect();
            method.table_switch(low, high, else_label, &targets);
        }
        for (index, branch) in when.branches.iter().enumerate() {
            if !reachable[index] {
                continue;
            }
            method.place(branch_labels[index]);
            if branch.value.is_some() {
                method.line(branch.line);
            }
            lower_when_branch(method, context, scope, branch, expression);
            if !when_branch_returns(branch) && !exit_is_next(index) {
                method.goto(end);
            }
        }
        method.place(else_label);
        if let Some(branch) = &when.else_branch {
            if branch.value.is_some() {
                method.line(branch.line);
            }
            lower_when_branch(method, context, scope, branch, expression);
        }
        method.place(end);
    } else if let Some(&(value, index)) = cases.first() {
        method.load_int(binding.slot);
        let branch = &when.branches[index];
        method.line(branch.line);
        if value == 0 {
            method.jump_if_zero(IntCompare::Ne, else_label);
        } else {
            method.push_int(value);
            method.jump_if_int(IntCompare::Ne, else_label);
        }
        lower_when_branch(method, context, scope, branch, expression);
        match &when.else_branch {
            Some(else_branch) => {
                if !when_branch_returns(branch) {
                    method.goto(end);
                }
                method.place(else_label);
                if else_branch.value.is_some() {
                    method.line(else_branch.line);
                }
                lower_when_branch(method, context, scope, else_branch, expression);
                method.place(end);
            }
            None => method.place(else_label),
        }
    } else if let Some(else_branch) = &when.else_branch {
        lower_when_branch(method, context, scope, else_branch, expression);
    }
    ty
}

/// Lowers a `when` over a class, as `check_is_when` checks it. Each branch tests its class with
/// `instanceof` and skips its body when the test fails. With two or more branches the subject is
/// copied to a temporary that every test reads, and the temporary's slot is free after the `when`.
/// Without an `else`, the last test that fails throws `NoWhenBranchMatchedException`.
fn lower_is_when(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    when: &When,
    subject: &'static ClassType,
    expression: bool,
) -> Ty {
    method.line(when.line);
    let ty = if expression {
        check_is_when(context, &mut scope.clone(), None, when, subject, true)
            .expect("checked before lowering")
    } else {
        Ty::Unit
    };
    let binding = scope
        .resolve(&when.subject)
        .expect("checked before lowering");
    let free_slot = scope.next_slot;
    load_binding(method, scope, &when.subject, binding);
    let copy = (when.branches.len() > 1).then(|| {
        let slot = scope.temporary_slot();
        store_value(method, binding.ty, slot);
        slot
    });
    let end = method.new_label();
    for branch in &when.branches {
        let class = is_check(context, subject, branch).expect("checked before lowering");
        let class_ty = Ty::Class(context.classes[class].ty);
        method.line(branch.line);
        if let Some(slot) = copy {
            method.load_reference(slot);
        }
        method.instance_of(&context.classes[class].name);
        let next = method.new_label();
        method.jump_if_zero(IntCompare::Eq, next);
        scope.narrowed.push((when.subject.clone(), class_ty));
        lower_when_branch(method, context, scope, branch, expression);
        scope.narrowed.pop();
        if !when_branch_returns(branch) {
            method.goto(end);
        }
        method.place(next);
    }
    match &when.else_branch {
        Some(else_branch) => {
            if else_branch.value.is_some() {
                method.line(else_branch.line);
            }
            lower_when_branch(method, context, scope, else_branch, expression);
        }
        None => {
            method.line(when.line);
            method.new_object(NO_WHEN_BRANCH_MATCHED);
            method.dup();
            method.invoke_special(NO_WHEN_BRANCH_MATCHED, "<init>", "()V");
            method.throw();
        }
    }
    method.place(end);
    scope.next_slot = free_slot;
    ty
}

fn lower_when_branch(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    branch: &WhenBranch,
    expression: bool,
) {
    if expression {
        let value = branch.value.as_ref().expect("checked before lowering");
        push_value(method, context, scope, value);
    } else {
        lower_block(method, context, scope, &when_branch_statements(branch));
    }
}

/// Whether every path through `statements` ends in a `return`.
fn always_returns(statements: &[Statement]) -> bool {
    match statements.last() {
        Some(Statement::Return { .. }) => true,
        Some(Statement::If {
            then_body,
            else_body: Some(else_body),
            ..
        }) => always_returns(then_body) && always_returns(else_body),
        Some(Statement::When(when)) => {
            when.branches.iter().all(when_branch_returns)
                && match &when.else_branch {
                    Some(else_branch) => when_branch_returns(else_branch),
                    // `check_is_when` checks that the `is` checks cover the subject.
                    None => {
                        !when.branches.is_empty()
                            && when.branches.iter().all(|branch| {
                                matches!(branch.conditions.as_slice(), [Expr::Is { .. }])
                            })
                    }
                }
        }
        _ => false,
    }
}

fn lower_function(class: &mut ClassWriter, context: &Context, file: usize, function: &Function) {
    {
        let mut lambdas = context.lambdas.borrow_mut();
        lambdas.function = function.name.clone();
        lambdas.next = 0;
    }
    let signature = signature_for(&context.files[file], function);
    let descriptor = function_descriptor(&signature.parameters, signature.return_type);
    let parameters = parameters_of(signature);
    let mut method = class.method(
        match signature.visibility {
            Visibility::Private => ACC_PRIVATE,
            Visibility::Public | Visibility::Internal => ACC_PUBLIC,
        } | ACC_STATIC
            | ACC_FINAL
            | if is_vararg(signature) { ACC_VARARGS } else { 0 },
        &function.name,
        &descriptor,
    );
    if needs_signature(signature) {
        method.signature(&generic_signature(signature));
    }
    method.set_entry_locals(
        parameters
            .iter()
            .map(|(_, ty)| ty.verification_type())
            .collect(),
    );
    let exposed = signature.visibility != Visibility::Private;
    if exposed
        && matches!(
            signature.return_type,
            Ty::String | Ty::StringList | Ty::IntList
        )
    {
        method.method_annotation(NOT_NULL_ANNOTATION);
    }
    method.reserve_parameters(parameters.len());
    for (index, (_, ty)) in parameters.iter().enumerate().filter(|_| exposed) {
        match ty {
            Ty::String
            | Ty::Function0
            | Ty::Function1Int
            | Ty::StringList
            | Ty::IntList
            | Ty::StringArray
            | Ty::Class(_) => method.parameter_annotation(index, NOT_NULL_ANNOTATION),
            Ty::NullableString => method.parameter_annotation(index, NULLABLE_ANNOTATION),
            _ => {}
        }
    }
    for (slot, (name, ty)) in parameters.iter().enumerate() {
        if exposed
            && matches!(
                ty,
                Ty::String
                    | Ty::Function0
                    | Ty::Function1Int
                    | Ty::StringList
                    | Ty::IntList
                    | Ty::StringArray
                    | Ty::Class(_)
            )
        {
            let slot = u8::try_from(slot).expect("too many parameters");
            method.load_reference(slot);
            method.ldc_string(name);
            method.invoke_static(
                INTRINSICS,
                "checkNotNullParameter",
                "(Ljava/lang/Object;Ljava/lang/String;)V",
            );
        }
    }

    let mut scope = Scope::new(file, &parameters);
    let inline_marker = function.inline.then(|| {
        let slot = scope.temporary_slot();
        method.push_int(0);
        method.store_int(slot);
        let mark = method.scope_mark();
        method.declare_local(&format!("$i$f${}", function.name), "I", u16::from(slot));
        mark
    });
    lower_statements(&mut method, context, &mut scope, &function.body);
    if !always_returns(&function.body) {
        method.line(function.end_line);
        method.return_void();
    }
    if let Some(mark) = inline_marker {
        method.close_scope(mark);
    }

    method.set_max_locals(u16::from(scope.max_slot));
    for (slot, (name, ty)) in parameters.iter().enumerate() {
        let slot = u16::try_from(slot).expect("too many parameters");
        method.local_variable(name, ty.descriptor(), slot);
    }
    let finished = method.finish();
    class.add_method(finished);
}

/// The `name$default` synthetic that a call leaving out trailing parameters goes to, as kotlinc writes
/// it: it takes the parameters, the `int` mask of the omitted ones and a marker. Each omitted
/// parameter whose bit is set gets its default value, then the function is called with all of them.
fn lower_default_function(
    class: &mut ClassWriter,
    context: &Context,
    file: usize,
    function: &Function,
) {
    let signature = signature_for(&context.files[file], function);
    let mask_slot = u8::try_from(signature.parameters.len()).expect("too many parameters");
    let mut descriptor_parameters = signature.parameters.clone();
    descriptor_parameters.extend([Ty::Int, Ty::Erased]);
    let access = match signature.visibility {
        Visibility::Private => 0,
        Visibility::Public | Visibility::Internal => ACC_PUBLIC,
    } | ACC_STATIC
        | ACC_SYNTHETIC;
    let mut method = class.method(
        access,
        &format!("{}$default", function.name),
        &function_descriptor(&descriptor_parameters, signature.return_type),
    );
    let mut locals: Vec<VerificationType> = signature
        .parameters
        .iter()
        .map(|ty| ty.verification_type())
        .collect();
    locals.extend([VerificationType::Integer, Ty::Erased.verification_type()]);
    method.set_entry_locals(locals);
    method.line(function.line);
    for (index, default) in signature.defaults.iter().enumerate() {
        let Some(value) = default else {
            continue;
        };
        let skip = method.new_label();
        method.load_int(mask_slot);
        method.push_int(1 << index);
        method.int_op(IntOp::And);
        method.jump_if_zero(IntCompare::Eq, skip);
        push_default(&mut method, value);
        let slot = u8::try_from(index).expect("too many parameters");
        store_value(&mut method, signature.parameters[index], slot);
        method.place(skip);
    }
    for (slot, ty) in signature.parameters.iter().enumerate() {
        let slot = u8::try_from(slot).expect("too many parameters");
        load_parameter(&mut method, *ty, slot);
    }
    method.invoke_static(
        &context.files[file].facade,
        &function.name,
        &function_descriptor(&signature.parameters, signature.return_type),
    );
    return_value(&mut method, signature.return_type);
    method.set_max_locals(u16::from(mask_slot) + 2);
    let finished = method.finish();
    class.add_method(finished);
}

/// Pushes a literal default value, which `check_defaults` has checked against its parameter.
fn push_default(method: &mut MethodWriter<'_>, value: &Expr) {
    match value {
        Expr::Int(value) => method.push_int(*value),
        Expr::Bool(value) => method.push_int(i32::from(*value)),
        Expr::String(value) => method.ldc_string(value),
        _ => unreachable!("checked by check_defaults"),
    }
}

/// Returns the value of type `ty` on top of the stack, or returns nothing for `Unit`.
fn return_value(method: &mut MethodWriter<'_>, ty: Ty) {
    match ty {
        Ty::Unit => method.return_void(),
        _ if ty.is_int_like() => method.return_int(),
        _ => method.return_reference(),
    }
}

/// The `public static void main(String[])` kotlinc adds for `fun main()`. It comes after all the
/// other functions.
fn add_main_entry_point(class: &mut ClassWriter, facade: &str) {
    let mut entry = class.method(
        ACC_PUBLIC | ACC_STATIC | ACC_SYNTHETIC,
        "main",
        "([Ljava/lang/String;)V",
    );
    entry.invoke_static(facade, "main", "()V");
    entry.return_void();
    entry.local_variable("args", "[Ljava/lang/String;", 0);
    entry.set_max_locals(1);
    let finished = entry.finish();
    class.add_method(finished);
}

/// Lowers the lambdas that the functions of a facade created, after the functions. A lambda is not
/// nested in another, so the queue holds only the lambdas of the functions.
fn lower_pending_lambdas(class: &mut ClassWriter, context: &Context) {
    loop {
        let lambda = {
            let mut lambdas = context.lambdas.borrow_mut();
            if lambdas.pending.is_empty() {
                break;
            }
            lambdas.pending.remove(0)
        };
        lower_lambda(class, context, &lambda);
    }
}

/// Lowers a lambda as a private static method. A lambda without a parameter returns `Unit`; one with
/// an `Int` parameter takes and returns an `int`. The `invokedynamic` that creates it implements the
/// function interface with this method.
fn lower_lambda(class: &mut ClassWriter, context: &Context, lambda: &PendingLambda) {
    let mut method = class.method(
        ACC_PRIVATE | ACC_STATIC | ACC_FINAL,
        &lambda.name,
        lambda_method_descriptor(&lambda.parameter),
    );
    match &lambda.parameter {
        None => {
            let mut scope = Scope::new(lambda.file, &[]);
            lower_statements(&mut method, context, &mut scope, &lambda.body);
            method.force_line(lambda.end_line);
            method.get_static(UNIT_CLASS, "INSTANCE", UNIT_DESCRIPTOR);
            method.return_reference();
            method.set_max_locals(u16::from(scope.max_slot));
        }
        Some(name) => {
            let [Statement::Expr { expr, line }] = lambda.body.as_slice() else {
                unreachable!("checked before lowering")
            };
            let result = [Statement::Return {
                value: Some(expr.clone()),
                line: *line,
                end_line: *line,
            }];
            method.set_entry_locals(vec![VerificationType::Integer]);
            let mut scope = Scope::new(lambda.file, &[(name.clone(), Ty::Int)]);
            lower_statements(&mut method, context, &mut scope, &result);
            method.set_max_locals(u16::from(scope.max_slot));
            method.local_variable(name, "I", 0);
        }
    }
    let finished = method.finish();
    class.add_method(finished);
}

/// The descriptor of the method that a lambda is lowered to.
fn lambda_method_descriptor(parameter: &Option<String>) -> &'static str {
    match parameter {
        None => LAMBDA_METHOD_DESCRIPTOR,
        Some(_) => INT_LAMBDA_METHOD_DESCRIPTOR,
    }
}

/// Lowers an inline call as a statement. kotlinc expands the body of the function in place: a marker
/// local named `$i$f$<function>` is set, the body's lines are numbered after the file's lines in the
/// source map, and the parameter's invocations expand the lambda where the body calls it.
fn lower_inline_call(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    call: &Call,
    function: &Function,
) {
    let Some(Expr::Lambda { body, end_line, .. }) = call.args.first() else {
        unreachable!("checked before lowering")
    };
    let first_line = match function.body.first() {
        Some(Statement::Expr { line, .. }) => *line,
        _ => unreachable!("checked before lowering"),
    };
    let marker_slot = scope.next_slot;
    scope.next_slot += 1;
    scope.max_slot = scope.max_slot.max(scope.next_slot);
    method.push_int(0);
    method.store_int(marker_slot);
    let mark = method.scope_mark();
    method.declare_local(
        &format!("$i$f${}", function.name),
        "I",
        u16::from(marker_slot),
    );
    let (index, enclosing) = {
        let mut lambdas = context.lambdas.borrow_mut();
        lambdas.next += 1;
        (lambdas.next, lambdas.function.clone())
    };
    let marker = format!(
        "$i$a$-{}-{}${}${}",
        function.name, context.files[scope.file].facade_name, enclosing, index
    );
    let count = function.end_line - first_line + 1;
    let output = context.smap.borrow_mut().add(call.line, first_line, count);
    let previous = method.set_line_map(Some((first_line, output)));
    let mut inner = Scope::new(scope.file, &[]);
    inner.next_slot = scope.next_slot;
    inner.max_slot = scope.next_slot;
    inner.inlined.push(InlinedLambda {
        name: function.parameters[0].name.clone(),
        body: body.clone(),
        end_line: *end_line,
        caller: scope.clone(),
        marker,
    });
    lower_statements(method, context, &mut inner, &function.body);
    method.force_line(function.end_line);
    method.nop();
    method.set_line_map(previous);
    method.close_scope(mark);
    scope.max_slot = scope.max_slot.max(inner.max_slot);
    scope.next_slot = marker_slot;
}

/// Lowers one invocation of an inlined lambda: its marker local, its statements in the scope of the
/// inline call, and the two `nop`s that close it. The statements keep their own lines, and the
/// invocation's line is the mapped line of the body.
fn lower_inlined_invocation(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    entry: &InlinedLambda,
    line: u32,
) {
    let previous = method.set_line_map(None);
    let slot = scope.next_slot;
    scope.next_slot += 1;
    scope.max_slot = scope.max_slot.max(scope.next_slot);
    method.push_int(0);
    method.store_int(slot);
    let mark = method.scope_mark();
    method.declare_local(&entry.marker, "I", u16::from(slot));
    let mut caller = entry.caller.clone();
    caller.next_slot = scope.next_slot;
    caller.max_slot = scope.max_slot;
    lower_statements(method, context, &mut caller, &entry.body);
    method.force_line(entry.end_line);
    method.nop();
    method.close_scope(mark);
    scope.max_slot = scope.max_slot.max(caller.max_slot);
    method.set_line_map(previous);
    method.force_line(line);
    method.nop();
    scope.next_slot = slot;
}

/// The `SourceDebugExtension` of a facade with inlined code: the file's lines, then the inlined
/// ranges, which the debug stratum maps back to the call lines.
fn smap_text(file: &str, facade: &str, lines: u32, ranges: &[SmapRange]) -> String {
    let count = |count: u32| {
        if count == 1 {
            String::new()
        } else {
            format!(",{count}")
        }
    };
    let mut out = format!("SMAP\n{file}\nKotlin\n*S Kotlin\n*F\n+ 1 {file}\n{facade}\n");
    let library = ranges.iter().find_map(|range| range.library.clone());
    if let Some((source, class)) = &library {
        out.push_str(&format!("+ 2 {source}\n{class}\n"));
    }
    out.push_str("*L\n");
    out.push_str(&format!("1#1,{lines}:1\n"));
    for range in ranges {
        let id = if range.library.is_some() { 2 } else { 1 };
        out.push_str(&format!(
            "{}#{id}{}:{}\n",
            range.first_line,
            count(range.count),
            range.output
        ));
    }
    out.push_str(&format!("*S KotlinDebug\n*F\n+ 1 {file}\n{facade}\n*L\n"));
    for range in ranges {
        out.push_str(&format!(
            "{}#1:{}{}\n",
            range.call_line,
            range.output,
            count(range.count)
        ));
    }
    out.push_str("*E\n");
    out
}

fn lower_statements(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    statements: &[Statement],
) {
    for statement in statements {
        lower_statement(method, context, scope, statement);
    }
}

/// Lowers a block. Its locals end their scope when the block ends.
fn lower_block(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    statements: &[Statement],
) {
    let names = scope.locals.len();
    let mark = method.scope_mark();
    lower_statements(method, context, scope, statements);
    method.close_scope(mark);
    scope.locals.truncate(names);
}

fn lower_statement(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    statement: &Statement,
) {
    match statement {
        Statement::Expr {
            expr: Expr::Call(call),
            line,
        } => {
            if call.callee == "println" {
                lower_println(method, context, scope, &call.args[0], *line);
            } else {
                if !is_empty_vararg_call(context, scope.file, call) {
                    method.line(*line);
                }
                if let Some(entry) = scope.inlined_lambda(&call.callee).cloned() {
                    lower_inlined_invocation(method, context, scope, &entry, *line);
                } else if let Some(function) = inline_function(context, scope.file, &call.callee) {
                    lower_inline_call(method, context, scope, call, function);
                } else {
                    let ty = push_value(method, context, scope, &Expr::Call(call.clone()));
                    if ty != Ty::Unit {
                        method.pop();
                    }
                }
            }
        }
        Statement::Expr { expr, line } => {
            method.line(*line);
            let ty = push_value(method, context, scope, expr);
            if ty != Ty::Unit {
                method.pop();
            }
        }
        Statement::Return {
            value,
            line,
            end_line,
        } => {
            method.line(*line);
            match value {
                None => method.return_void(),
                Some(value) => {
                    let ty = push_value(method, context, scope, value);
                    method.line(*end_line);
                    if ty.is_int_like() {
                        method.return_int();
                    } else {
                        method.return_reference();
                    }
                }
            }
        }
        Statement::If {
            condition,
            then_body,
            else_body,
            line,
        } => lower_if(
            method,
            context,
            scope,
            condition,
            then_body,
            else_body.as_deref(),
            *line,
        ),
        Statement::Local {
            name,
            mutable,
            value,
            line,
        } => {
            method.line(*line);
            let ty = push_value(method, context, scope, value);
            method.line(*line);
            let slot = scope.declare(name, ty, *mutable);
            store_value(method, ty, slot);
            method.declare_local(name, ty.descriptor(), u16::from(slot));
        }
        Statement::Assign { name, value, line } => {
            method.line(*line);
            let binding = scope.resolve(name).expect("checked before lowering");
            let amount = if binding.ty == Ty::Int {
                increment_amount(name, value)
            } else {
                None
            };
            if let Some(amount) = amount {
                method.increment_int(binding.slot, amount);
            } else {
                push_value(method, context, scope, value);
                store_value(method, binding.ty, binding.slot);
            }
        }
        Statement::While {
            condition,
            body,
            line,
        } => {
            let head = method.new_label();
            method.place_loop_head(head);
            method.line(*line);
            let exit = method.new_label();
            jump_unless(method, context, scope, condition, exit);
            scope.loop_exits.push((exit, head));
            lower_block(method, context, scope, body);
            scope.loop_exits.pop();
            method.goto(head);
            method.place(exit);
        }
        Statement::For {
            name,
            from,
            to,
            body,
            line,
        } => match to {
            Expr::Name(end) => {
                lower_variable_for(method, context, scope, name, from, end, body, *line)
            }
            end => {
                let Expr::Int(end) = end else {
                    unreachable!("checked before lowering")
                };
                lower_counted_for(method, context, scope, name, from, *end, body, *line);
            }
        },
        Statement::When(when) => {
            lower_when(method, context, scope, when, false);
        }
        Statement::Break { line } => {
            method.line(*line);
            let (exit, _) = *scope.loop_exits.last().expect("checked before lowering");
            method.goto(exit);
        }
        Statement::Continue { line } => {
            method.line(*line);
            let (_, next) = *scope.loop_exits.last().expect("checked before lowering");
            method.goto(next);
        }
    }
}

fn store_value(method: &mut MethodWriter<'_>, ty: Ty, slot: u8) {
    if ty.is_int_like() {
        method.store_int(slot);
    } else {
        method.store_reference(slot, ty.reference_class());
    }
}

/// Loads the value a name refers to: a local or parameter from its slot, a property from the field
/// of `this`.
fn load_binding(method: &mut MethodWriter<'_>, scope: &Scope, name: &str, binding: Binding) {
    if binding.property {
        method.load_reference(0);
        method.get_field(&scope.owner, name, binding.ty.descriptor());
    } else {
        load_parameter(method, binding.ty, binding.slot);
    }
}

/// Loads the value of type `ty` in `slot`.
fn load_parameter(method: &mut MethodWriter<'_>, ty: Ty, slot: u8) {
    if ty.is_int_like() {
        method.load_int(slot);
    } else {
        method.load_reference(slot);
    }
}

/// `for (name in from..end)` with a literal end. The test comes first, as kotlinc emits it for a
/// constant range.
#[allow(clippy::too_many_arguments)]
fn lower_counted_for(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    name: &str,
    from: &Expr,
    end: i32,
    body: &[Statement],
    line: u32,
) {
    method.line(line);
    push_value(method, context, scope, from);
    let names = scope.locals.len();
    let slot = scope.declare(name, Ty::Int, false);
    method.store_int(slot);
    let mark = method.scope_mark();
    method.declare_local(name, Ty::Int.descriptor(), u16::from(slot));
    let head = method.new_label();
    method.place_loop_head(head);
    let exit = method.new_label();
    let next = method.new_label();
    method.load_int(slot);
    method.push_int(end + 1);
    method.jump_if_int(IntCompare::Ge, exit);
    scope.loop_exits.push((exit, next));
    lower_block(method, context, scope, body);
    scope.loop_exits.pop();
    method.place(next);
    method.line(line);
    method.increment_int(slot, 1);
    method.goto(head);
    method.place(exit);
    method.close_scope(mark);
    scope.locals.truncate(names);
}

/// `for (name in from..end)` with a name as the end. The test comes once before the loop, and the
/// loop tests for the last value after each body, as kotlinc emits it.
#[allow(clippy::too_many_arguments)]
fn lower_variable_for(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    name: &str,
    from: &Expr,
    end: &str,
    body: &[Statement],
    line: u32,
) {
    method.line(line);
    push_value(method, context, scope, from);
    let end_slot = scope.resolve(end).expect("checked before lowering").slot;
    let names = scope.locals.len();
    let slot = scope.declare(name, Ty::Int, false);
    method.store_int(slot);
    let mark = method.scope_mark();
    method.declare_local(name, Ty::Int.descriptor(), u16::from(slot));
    let exit = method.new_label();
    method.load_int(slot);
    method.load_int(end_slot);
    method.jump_if_int(IntCompare::Gt, exit);
    let body_start = method.new_label();
    method.place_loop_head(body_start);
    let check = method.new_label();
    scope.loop_exits.push((exit, check));
    lower_block(method, context, scope, body);
    scope.loop_exits.pop();
    method.place(check);
    method.line(line);
    method.load_int(slot);
    method.load_int(end_slot);
    method.jump_if_int(IntCompare::Eq, exit);
    method.increment_int(slot, 1);
    method.goto(body_start);
    method.place(exit);
    method.close_scope(mark);
    scope.locals.truncate(names);
}

/// `name = name + c` and `name = name - c` with a small constant are an `iinc`.
fn increment_amount(name: &str, value: &Expr) -> Option<i8> {
    let Expr::Binary {
        op, left, right, ..
    } = value
    else {
        return None;
    };
    let (Expr::Name(source), Expr::Int(amount)) = (left.as_ref(), right.as_ref()) else {
        return None;
    };
    if source != name {
        return None;
    }
    let signed = match op {
        BinaryOp::Add => *amount,
        BinaryOp::Subtract => amount.checked_neg()?,
        _ => return None,
    };
    i8::try_from(signed).ok()
}

/// Lowers `if`. The condition jumps past the then block when it is false, which is the negated
/// comparison kotlinc emits. A then block that falls through jumps over the else block.
fn lower_if(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    condition: &Condition,
    then_body: &[Statement],
    else_body: Option<&[Statement]>,
    line: u32,
) {
    method.line(line);
    let else_label = method.new_label();
    jump_unless(method, context, scope, condition, else_label);
    lower_block(method, context, scope, then_body);
    match else_body {
        None => method.place(else_label),
        Some(else_body) => {
            let end = method.new_label();
            let then_falls_through = !always_returns(then_body);
            if then_falls_through {
                method.goto(end);
            }
            method.place(else_label);
            lower_block(method, context, scope, else_body);
            if then_falls_through {
                method.place(end);
            }
        }
    }
}

/// Jumps to `target` when `condition` is false. A comparison with zero tests the other operand alone,
/// with an `if<cond>`, as kotlinc emits it. `&&` and `||` jump as kotlinc does: `a && b` jumps on the
/// first false operand, `a || b` skips to the body on the first true one.
fn jump_unless(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    condition: &Condition,
    target: Label,
) {
    match condition {
        Condition::Compare(comparison) => {
            jump_compare(
                method,
                context,
                scope,
                comparison,
                int_compare(comparison.op).negate(),
                target,
            );
        }
        Condition::Truth { value, .. } => {
            push_value(method, context, scope, value);
            method.jump_if_zero(IntCompare::Eq, target);
        }
        Condition::Not(inner) => jump_if(method, context, scope, inner, target),
        Condition::And(left, right) => {
            jump_unless(method, context, scope, left, target);
            jump_unless(method, context, scope, right, target);
        }
        Condition::Or(left, right) => {
            let body = method.new_label();
            jump_if(method, context, scope, left, body);
            jump_unless(method, context, scope, right, target);
            method.place(body);
        }
    }
}

/// Jumps to `target` when `condition` is true; the mirror of `jump_unless`.
fn jump_if(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    condition: &Condition,
    target: Label,
) {
    match condition {
        Condition::Compare(comparison) => {
            jump_compare(
                method,
                context,
                scope,
                comparison,
                int_compare(comparison.op),
                target,
            );
        }
        Condition::Truth { value, .. } => {
            push_value(method, context, scope, value);
            method.jump_if_zero(IntCompare::Ne, target);
        }
        Condition::Not(inner) => jump_unless(method, context, scope, inner, target),
        Condition::Or(left, right) => {
            jump_if(method, context, scope, left, target);
            jump_if(method, context, scope, right, target);
        }
        Condition::And(left, right) => {
            let skip = method.new_label();
            jump_unless(method, context, scope, left, skip);
            jump_if(method, context, scope, right, target);
            method.place(skip);
        }
    }
}

fn jump_compare(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    comparison: &Comparison,
    compare: IntCompare,
    target: Label,
) {
    push_value(method, context, scope, &comparison.left);
    if comparison.right == Expr::Int(0) {
        method.jump_if_zero(compare, target);
    } else {
        push_value(method, context, scope, &comparison.right);
        method.jump_if_int(compare, target);
    }
}

fn int_compare(op: CompareOp) -> IntCompare {
    match op {
        CompareOp::Eq => IntCompare::Eq,
        CompareOp::Ne => IntCompare::Ne,
        CompareOp::Lt => IntCompare::Lt,
        CompareOp::Le => IntCompare::Le,
        CompareOp::Gt => IntCompare::Gt,
        CompareOp::Ge => IntCompare::Ge,
    }
}

/// Lowers `println(<value>)`.
///
/// A parameter or local is loaded after `System.out`. A `String` value is computed first and
/// `System.out` is swapped under it. An `Int` call or expression is stored in a temporary local
/// first.
fn lower_println(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &mut Scope,
    arg: &Expr,
    line: u32,
) {
    method.line(line);
    let (owner, name, field) = SYSTEM_OUT;
    match arg {
        Expr::Name(variable) => {
            let binding = scope.resolve(variable).expect("checked before lowering");
            method.get_static(owner, name, field);
            load_binding(method, scope, variable, binding);
            match binding.ty {
                Ty::Int => method.invoke_virtual(PRINT_STREAM, "println", "(I)V"),
                Ty::Boolean => method.invoke_virtual(PRINT_STREAM, "println", "(Z)V"),
                Ty::Char => method.invoke_virtual(PRINT_STREAM, "println", "(C)V"),
                _ => method.invoke_virtual(PRINT_STREAM, "println", "(Ljava/lang/Object;)V"),
            }
        }
        value => {
            let ty = push_value(method, context, scope, value);
            if ty.is_int_like() {
                let slot = scope.temporary();
                method.store_int(slot);
                method.line(line);
                method.get_static(owner, name, field);
                method.load_int(slot);
                let descriptor = match ty {
                    Ty::Int => "(I)V",
                    Ty::Char => "(C)V",
                    _ => "(Z)V",
                };
                method.invoke_virtual(PRINT_STREAM, "println", descriptor);
            } else if matches!(value, Expr::When(_)) {
                let slot = scope.temporary();
                method.store_reference(slot, STRING_CLASS);
                method.line(line);
                method.get_static(owner, name, field);
                method.load_reference(slot);
                method.invoke_virtual(PRINT_STREAM, "println", "(Ljava/lang/Object;)V");
            } else {
                method.get_static(owner, name, field);
                method.swap();
                method.invoke_virtual(PRINT_STREAM, "println", "(Ljava/lang/Object;)V");
            }
        }
    }
}

/// Pushes the value of an expression and returns its type.
fn push_value(method: &mut MethodWriter<'_>, context: &Context, scope: &Scope, value: &Expr) -> Ty {
    match value {
        Expr::String(text) => {
            method.ldc_string(text);
            Ty::String
        }
        Expr::Int(number) => {
            method.push_int(*number);
            Ty::Int
        }
        Expr::Bool(value) => {
            method.push_int(i32::from(*value));
            Ty::Boolean
        }
        Expr::Test(condition) => {
            let false_label = method.new_label();
            let end = method.new_label();
            jump_unless(method, context, scope, condition, false_label);
            method.push_int(1);
            method.goto(end);
            method.place(false_label);
            method.push_int(0);
            method.place(end);
            Ty::Boolean
        }
        Expr::Char(value) => {
            method.push_int(*value as i32);
            Ty::Char
        }
        Expr::Null => {
            method.push_null();
            Ty::NullableString
        }
        Expr::Name(name) => {
            let binding = scope.resolve(name).expect("checked before lowering");
            load_binding(method, scope, name, binding);
            binding.ty
        }
        Expr::Is { .. } => unreachable!("checked before lowering"),
        Expr::Template(parts) => {
            push_template(method, scope, parts);
            Ty::String
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            if let Some(value) = constant_int(value) {
                method.push_int(value);
                return Ty::Int;
            }
            push_value(method, context, scope, left);
            push_value(method, context, scope, right);
            method.int_op(int_op(*op));
            Ty::Int
        }
        Expr::Elvis { left, right, .. } => {
            push_value(method, context, scope, left);
            let end = method.new_label();
            method.dup();
            method.jump_if_nonnull(end);
            method.pop();
            push_value(method, context, scope, right);
            method.place(end);
            Ty::String
        }
        Expr::NotNull { expr, .. } => {
            push_value(method, context, scope, expr);
            method.dup();
            method.invoke_static(INTRINSICS, "checkNotNull", "(Ljava/lang/Object;)V");
            Ty::String
        }
        Expr::Member {
            receiver,
            name,
            args,
            line,
        } if java_static_owner(context, scope, receiver, *line)
            .ok()
            .flatten()
            .is_some() =>
        {
            let owner = java_static_owner(context, scope, receiver, *line)
                .expect("checked before lowering")
                .expect("checked by the guard");
            let call = resolve_java_static(context, scope, &owner, name, args, *line)
                .expect("checked before lowering")
                .expect("checked before lowering");
            push_java_call(method, context, scope, args, &call)
        }
        Expr::Member {
            receiver,
            name,
            args,
            line,
        } if inline_function_of(context, scope, receiver, name, args).is_some() => {
            let function = inline_function_of(context, scope, receiver, name, args)
                .expect("checked by the guard");
            push_inline(method, context, scope, function, receiver, &args[0], *line)
        }
        Expr::Member {
            receiver,
            name,
            args,
            line,
        } => match object_receiver(context, scope, receiver).map_or_else(
            || check_value(context, scope, receiver, *line).expect("checked before lowering"),
            |index| Ty::Class(context.classes[index].ty),
        ) {
            Ty::Class(class_type) => {
                match object_receiver(context, scope, receiver) {
                    Some(index) => push_singleton(method, context, index),
                    None => push_receiver(method, context, scope, receiver),
                }
                let class = &context.classes[class_type.index];
                let method_signature =
                    find_method(context, class_type.index, name).expect("checked before lowering");
                for (arg, expected) in args.iter().zip(&method_signature.parameters) {
                    push_argument(method, context, scope, arg, *expected);
                }
                let descriptor =
                    function_descriptor(&method_signature.parameters, method_signature.return_type);
                method.invoke_virtual(&class.name, name, &descriptor);
                method_signature.return_type
            }
            receiver_ty => {
                let call =
                    resolve_library_call(context, scope, Some(receiver_ty), name, args, *line, &[])
                        .expect("checked before lowering")
                        .expect("checked before lowering");
                push_library_call(method, context, scope, Some(receiver), args, &call)
            }
        },
        Expr::When(when) => {
            let mut local = scope.clone();
            lower_when(method, context, &mut local, when, true)
        }
        Expr::Property { receiver, name, .. }
            if enum_entry_of(context, scope, receiver, name).is_some() =>
        {
            let index =
                enum_entry_of(context, scope, receiver, name).expect("checked by the guard");
            let class = &context.classes[index];
            method.get_static(&class.name, name, &format!("L{};", class.name));
            Ty::Class(class.ty)
        }
        Expr::Property {
            receiver,
            name,
            line,
        } => match check_value(context, scope, receiver, *line).expect("checked before lowering") {
            Ty::Class(class_type) => {
                push_receiver(method, context, scope, receiver);
                let property = find_property(context, class_type.index, name)
                    .expect("checked before lowering");
                let owner = &class_type.name;
                let descriptor = format!("(){}", property.ty.descriptor());
                method.invoke_virtual(owner, &getter_name(name), &descriptor);
                property.ty
            }
            _ => {
                // kotlinc folds the length of a string literal to a constant.
                if let Expr::String(text) = receiver.as_ref() {
                    let length =
                        i32::try_from(text.encode_utf16().count()).expect("string too long");
                    method.push_int(length);
                    return Ty::Int;
                }
                push_value(method, context, scope, receiver);
                method.invoke_virtual(STRING_CLASS, "length", "()I");
                Ty::Int
            }
        },
        Expr::Lambda {
            parameter,
            body,
            end_line,
            ..
        } => {
            let name = {
                let mut lambdas = context.lambdas.borrow_mut();
                let name = format!("{}$lambda${}", lambdas.function, lambdas.next);
                lambdas.next += 1;
                lambdas.pending.push(PendingLambda {
                    name: name.clone(),
                    file: scope.file,
                    parameter: parameter.clone(),
                    body: body.clone(),
                    end_line: *end_line,
                });
                name
            };
            let facade = &context.files[scope.file].facade;
            let (ty, sam, instantiated) = match parameter {
                None => (
                    Ty::Function0,
                    FUNCTION0_INVOKE_DESCRIPTOR,
                    LAMBDA_METHOD_DESCRIPTOR,
                ),
                Some(_) => (
                    Ty::Function1Int,
                    FUNCTION1_INVOKE_DESCRIPTOR,
                    INTEGER_LAMBDA_DESCRIPTOR,
                ),
            };
            method.invoke_dynamic(
                "invoke",
                &format!("(){}", ty.descriptor()),
                &Bootstrap {
                    kind: REF_INVOKE_STATIC,
                    owner: LAMBDA_METAFACTORY,
                    name: "metafactory",
                    descriptor: METAFACTORY_DESCRIPTOR,
                    arguments: vec![
                        BootstrapArgument::MethodType(sam),
                        BootstrapArgument::MethodHandle {
                            kind: REF_INVOKE_STATIC,
                            owner: facade,
                            name: &name,
                            descriptor: lambda_method_descriptor(parameter),
                        },
                        BootstrapArgument::MethodType(instantiated),
                    ],
                },
            );
            ty
        }
        Expr::Call(call) if function_value(scope, &call.callee).is_some() => {
            let function = function_value(scope, &call.callee).expect("checked before lowering");
            let binding = scope
                .resolve(&call.callee)
                .expect("checked before lowering");
            load_binding(method, scope, &call.callee, binding);
            match function {
                Ty::Function1Int => {
                    push_value(method, context, scope, &call.args[0]);
                    method.invoke_static("java/lang/Integer", "valueOf", "(I)Ljava/lang/Integer;");
                    method.invoke_interface(FUNCTION1_CLASS, "invoke", FUNCTION1_INVOKE_DESCRIPTOR);
                    method.check_cast("java/lang/Number");
                    method.invoke_virtual("java/lang/Number", "intValue", "()I");
                    Ty::Int
                }
                _ => {
                    method.invoke_interface(FUNCTION0_CLASS, "invoke", FUNCTION0_INVOKE_DESCRIPTOR);
                    method.pop();
                    Ty::Unit
                }
            }
        }
        Expr::Call(call) if this_method(context, scope, &call.callee).is_some() => {
            let (index, signature) =
                this_method(context, scope, &call.callee).expect("checked by the guard");
            method.load_reference(0);
            for (arg, expected) in call.args.iter().zip(&signature.parameters) {
                push_argument(method, context, scope, arg, *expected);
            }
            let descriptor = function_descriptor(&signature.parameters, signature.return_type);
            method.invoke_virtual(&context.classes[index].name, &call.callee, &descriptor);
            signature.return_type
        }
        Expr::SuperCall { name, args, .. } => {
            let superclass = context.classes[scope.class.expect("checked before lowering")]
                .superclass
                .expect("checked before lowering");
            let signature =
                find_method(context, superclass, name).expect("checked before lowering");
            method.load_reference(0);
            for (arg, expected) in args.iter().zip(&signature.parameters) {
                push_argument(method, context, scope, arg, *expected);
            }
            let descriptor = function_descriptor(&signature.parameters, signature.return_type);
            method.invoke_special(&context.classes[superclass].name, name, &descriptor);
            signature.return_type
        }
        Expr::Call(call) => match resolve_function(context, scope.file, &call.callee, call.line)
            .expect("checked before lowering")
        {
            Some((file, callee)) => {
                if is_vararg(callee) {
                    let fixed = callee.parameters.len() - 1;
                    for (arg, expected) in call.args[..fixed].iter().zip(&callee.parameters) {
                        push_argument(method, context, scope, arg, *expected);
                    }
                    push_vararg_array(method, context, scope, &call.args[fixed..]);
                    if fixed == 0 && call.args.is_empty() {
                        method.line(call.line);
                    }
                    let descriptor = function_descriptor(&callee.parameters, callee.return_type);
                    method.invoke_static(&context.files[file].facade, &callee.name, &descriptor);
                    return callee.return_type;
                }
                let mask = omitted_mask(callee, &call.callee, call.args.len(), call.line)
                    .expect("checked before lowering");
                let arguments: Vec<Ty> = call
                    .args
                    .iter()
                    .map(|arg| {
                        check_value(context, scope, arg, call.line)
                            .expect("checked before lowering")
                    })
                    .collect();
                let bindings = bind_type_arguments(callee, &arguments, call.line)
                    .expect("checked before lowering");
                for (index, expected) in callee.parameters.iter().enumerate() {
                    match call.args.get(index) {
                        Some(arg) => push_argument(method, context, scope, arg, *expected),
                        None => push_omitted(method, *expected),
                    }
                }
                if mask != 0 {
                    method.push_int(mask);
                    method.push_null();
                    let mut parameters = callee.parameters.clone();
                    parameters.extend([Ty::Int, Ty::Erased]);
                    let descriptor = function_descriptor(&parameters, callee.return_type);
                    let name = format!("{}$default", callee.name);
                    method.invoke_static(&context.files[file].facade, &name, &descriptor);
                    return callee.return_type;
                }
                let descriptor = function_descriptor(&callee.parameters, callee.return_type);
                method.invoke_static(&context.files[file].facade, &callee.name, &descriptor);
                // The erased `Object` result of an `Int` type argument is unboxed, as kotlinc does.
                if matches!(callee.return_type, Ty::Generic(index) if bindings[index] == Ty::Int) {
                    method.check_cast("java/lang/Number");
                    method.invoke_virtual("java/lang/Number", "intValue", "()I");
                    return Ty::Int;
                }
                call_result(callee.return_type, &bindings)
            }
            None => match context
                .classes
                .iter()
                .position(|class| class.name == call.callee)
            {
                Some(index) => {
                    let class = &context.classes[index];
                    method.new_object(&class.name);
                    method.dup();
                    for (arg, expected) in call.args.iter().zip(&class.constructor.parameters) {
                        push_argument(method, context, scope, arg, *expected);
                    }
                    let descriptor = function_descriptor(&class.constructor.parameters, Ty::Unit);
                    method.invoke_special(&class.name, "<init>", &descriptor);
                    Ty::Class(class.ty)
                }
                None => {
                    let library = resolve_library_call(
                        context,
                        scope,
                        None,
                        &call.callee,
                        &call.args,
                        call.line,
                        &call.type_args,
                    )
                    .expect("checked before lowering")
                    .expect("checked before lowering");
                    push_library_call(method, context, scope, None, &call.args, &library)
                }
            },
        },
    }
}
/// Pushes the receiver of a member call. A parameter smart cast to a subclass is cast to it here,
/// where its members are called. Elsewhere it stays of its declared type.
fn push_receiver(method: &mut MethodWriter<'_>, context: &Context, scope: &Scope, receiver: &Expr) {
    let ty = push_value(method, context, scope, receiver);
    if let (Expr::Name(name), Ty::Class(class)) = (receiver, ty)
        && scope.resolve(name).is_some_and(|binding| binding.narrowed)
    {
        method.check_cast(&class.name);
    }
}

/// Pushes an argument for a parameter of type `expected`. An `Int` for a type parameter is boxed, and
/// a `String` for a `CharSequence` is cast to it, as kotlinc does.
fn push_argument(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    arg: &Expr,
    expected: Ty,
) {
    let actual = push_value(method, context, scope, arg);
    if actual == Ty::String && expected == Ty::CharSequence {
        method.check_cast(CHAR_SEQUENCE_CLASS);
    }
    if let (Ty::Class(actual), Ty::Class(expected)) = (actual, expected) {
        // A smart cast parameter is still of its declared type on the stack.
        let on_stack = match arg {
            Expr::Name(name) if scope.resolve(name).is_some_and(|binding| binding.narrowed) => {
                match scope.resolve_declared(name).map(|binding| binding.ty) {
                    Some(Ty::Class(declared)) => declared,
                    _ => actual,
                }
            }
            _ => actual,
        };
        if on_stack.index != expected.index {
            method.check_cast(&expected.name);
        }
    }
    if actual == Ty::Int && matches!(expected, Ty::Generic(_)) {
        method.invoke_static("java/lang/Integer", "valueOf", "(I)Ljava/lang/Integer;");
    }
}

/// Pushes the placeholder of an argument that a call leaves out: `0` for a value the JVM holds in an
/// `int`, and `null` otherwise. The `$default` method replaces it with the default value.
fn push_omitted(method: &mut MethodWriter<'_>, ty: Ty) {
    if ty.is_int_like() {
        method.push_int(0);
    } else {
        method.push_null();
    }
}

/// The bitmask of the parameters that a call of `callee` with `given` arguments leaves out, which
/// the `$default` method takes. Zero when the call gives every argument. Only trailing parameters
/// may be left out, and each of them needs a default value.
fn omitted_mask(
    callee: &Signature,
    name: &str,
    given: usize,
    line: u32,
) -> Result<i32, CodegenError> {
    let omitted = given..callee.parameters.len();
    let refused = given > callee.parameters.len()
        || omitted
            .clone()
            .any(|index| default_of(callee, index).is_none());
    if refused {
        return Err(unsupported(
            line,
            format!("call to `{name}` with {given} arguments"),
        ));
    }
    Ok(omitted.fold(0, |mask, index| mask | (1 << index)))
}

/// Whether the last parameter of a function is a `vararg`, which takes the arguments from its
/// position on as an array.
fn is_vararg(callee: &Signature) -> bool {
    callee.parameters.last() == Some(&Ty::StringArray)
}

/// The literal default value of a parameter of `callee`, if it has one.
fn default_of(callee: &Signature, index: usize) -> Option<&Expr> {
    callee.defaults.get(index).and_then(Option::as_ref)
}

/// The types that the type parameters of a generic function take in a call, bound from the argument
/// types. Only `Int` and `String` can be type arguments in the subset.
fn bind_type_arguments(
    callee: &Signature,
    arguments: &[Ty],
    line: u32,
) -> Result<Vec<Ty>, CodegenError> {
    let mut bindings: Vec<Option<Ty>> = vec![None; callee.type_parameters.len()];
    for (declared, actual) in callee.parameters.iter().zip(arguments) {
        let Ty::Generic(index) = *declared else {
            continue;
        };
        let bound = match actual {
            Ty::Int | Ty::String => *actual,
            _ => {
                return Err(unsupported(
                    line,
                    "a type argument other than Int or String",
                ));
            }
        };
        match bindings[index] {
            None => bindings[index] = Some(bound),
            Some(previous) if previous == bound => {}
            Some(_) => return Err(unsupported(line, "type arguments that differ")),
        }
    }
    bindings
        .into_iter()
        .map(|binding| {
            binding.ok_or_else(|| unsupported(line, "a type parameter no argument determines"))
        })
        .collect()
}

/// The type of a declared parameter type in a call, with its type parameters bound.
fn instantiate(declared: Ty, bindings: &[Ty]) -> Ty {
    match declared {
        Ty::Generic(index) => bindings[index],
        other => other,
    }
}

/// The type of a call's result: a bound `Int` is unboxed, and a bound `String` is an `Erased`
/// reference that only printing may use.
fn call_result(declared: Ty, bindings: &[Ty]) -> Ty {
    match declared {
        Ty::Generic(index) => match bindings[index] {
            Ty::Int => Ty::Int,
            _ => Ty::Erased,
        },
        other => other,
    }
}

/// The property `name` of class `index`, or of the nearest superclass that declares it.
fn find_property<'a>(context: &'a Context, index: usize, name: &str) -> Option<&'a Property> {
    let mut current = Some(index);
    for _ in 0..context.classes.len() {
        let class = &context.classes[current?];
        if let Some(property) = class
            .properties
            .iter()
            .find(|property| property.name == name)
        {
            return Some(property);
        }
        current = class.superclass;
    }
    None
}

/// A standard library function chosen for a call: its JVM owner and its parameter types, with the
/// receiver first.
struct LibraryCall {
    owner: String,
    name: String,
    /// The JVM parameter types of the declared function, its receiver first.
    parameters: Vec<Ty>,
    return_type: Ty,
    /// The bitmask of the value parameters that the call leaves out, which the `$default` method
    /// takes. Zero when every parameter is given.
    mask: i32,
    /// The index of the first argument of a `vararg` parameter, which the call packs into an array
    /// of `String`s. `None` when the call passes its arguments one by one.
    vararg_from: Option<usize>,
}

/// The type of a library declaration. Types outside the subset are `None`.
fn library_type(ty: &LibraryType) -> Option<Ty> {
    match (ty.class_name.as_deref()?, ty.nullable) {
        ("kotlin/String", false) => Some(Ty::String),
        ("kotlin/String", true) => Some(Ty::NullableString),
        ("kotlin/CharSequence", false) => Some(Ty::CharSequence),
        ("kotlin/Int", false) => Some(Ty::Int),
        ("kotlin/Boolean", false) => Some(Ty::Boolean),
        ("kotlin/Char", false) => Some(Ty::Char),
        ("kotlin/Unit", false) => Some(Ty::Unit),
        _ => None,
    }
}

/// Finds the standard library function a call refers to: a top-level function when `receiver` is
/// `None`, otherwise an extension on the receiver. `None` when no function matches.
fn resolve_library_call(
    context: &Context,
    scope: &Scope,
    receiver: Option<Ty>,
    name: &str,
    args: &[Expr],
    line: u32,
    type_args: &[String],
) -> Result<Option<LibraryCall>, CodegenError> {
    if context.libraries.is_empty() {
        return Ok(None);
    }
    let mut arguments = Vec::with_capacity(args.len());
    for arg in args {
        arguments.push(check_value(context, scope, arg, line)?);
    }
    let imports = &context.files[scope.file].imports;
    let explicit: Vec<String> = imports
        .iter()
        .filter(|import| import.name.as_deref() == Some(name))
        .map(|import| import.package.replace('.', "/"))
        .collect();
    let mut matches = library_matches(
        context, receiver, name, &arguments, type_args, &explicit, line,
    )?;
    if matches.is_empty() {
        let mut packages: Vec<String> = imports
            .iter()
            .filter(|import| import.name.is_none())
            .map(|import| import.package.replace('.', "/"))
            .collect();
        packages.extend(DEFAULT_IMPORTS.iter().map(|package| package.to_string()));
        matches = library_matches(
            context, receiver, name, &arguments, type_args, &packages, line,
        )?;
    }
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => {
            let mut actual: Vec<Ty> = receiver.into_iter().collect();
            actual.extend(arguments.iter().copied());
            let exact: Vec<usize> = (0..matches.len())
                .filter(|&index| {
                    matches[index]
                        .parameters
                        .iter()
                        .take(actual.len())
                        .eq(actual.iter())
                })
                .collect();
            match exact.as_slice() {
                [index] => Ok(Some(matches.swap_remove(*index))),
                _ => Err(unsupported(line, format!("ambiguous call of `{name}`"))),
            }
        }
    }
}

/// The calls of the library functions named `name` in `packages`, in every library, that match the
/// receiver and the argument types.
fn library_matches(
    context: &Context,
    receiver: Option<Ty>,
    name: &str,
    arguments: &[Ty],
    type_args: &[String],
    packages: &[String],
    line: u32,
) -> Result<Vec<LibraryCall>, CodegenError> {
    let arity = arguments.len();
    let mut matches = Vec::new();
    for package in packages {
        for library in context.libraries {
            let candidates = library
                .functions(package, name)
                .map_err(|error| unsupported(line, error))?;
            for candidate in candidates {
                let function = &candidate.function;
                let vararg = function.parameters.last().is_some_and(|parameter| {
                    parameter.vararg.is_some()
                        || parameter.ty.class_name.as_deref() == Some("kotlin/Array")
                });
                let fixed = function.parameters.len() - usize::from(vararg);
                let inferred_strings = vararg
                    && arity > fixed
                    && arguments[fixed..].iter().all(|ty| *ty == Ty::String);
                if function.receiver.is_some() != receiver.is_some()
                    || (!vararg && function.parameters.len() < arity)
                    || (vararg && (arity <= fixed || !inferred_strings))
                {
                    continue;
                }
                let return_type = if function.return_type.class_name.as_deref()
                    == Some("kotlin/collections/List")
                {
                    if type_args != [String::from("String")] && !inferred_strings {
                        continue;
                    }
                    Ty::StringList
                } else {
                    let Some(return_type) = library_type(&function.return_type) else {
                        continue;
                    };
                    return_type
                };
                let mut parameters = Vec::with_capacity(arity + 1);
                if let (Some(actual), Some(declared)) = (receiver, &function.receiver) {
                    let Some(expected) = library_type(declared) else {
                        continue;
                    };
                    if !actual.assignable_to(expected) {
                        continue;
                    }
                    parameters.push(expected);
                }
                let mut usable = true;
                for (parameter, actual) in function.parameters.iter().take(fixed).zip(arguments) {
                    match library_type(&parameter.ty) {
                        Some(expected) if actual.assignable_to(expected) => {
                            parameters.push(expected)
                        }
                        _ => {
                            usable = false;
                            break;
                        }
                    }
                }
                let mut vararg_from = None;
                if vararg {
                    let element_is_generic = function.parameters.last().is_some_and(|parameter| {
                        match &parameter.vararg {
                            Some(element) => element.class_name.is_none(),
                            None => true,
                        }
                    });
                    if !element_is_generic {
                        usable = false;
                    }
                    parameters.push(Ty::ObjectArray);
                    vararg_from = Some(fixed);
                }
                let mut mask = 0;
                for (index, parameter) in function.parameters.iter().enumerate().skip(arity) {
                    match library_type(&parameter.ty) {
                        Some(expected)
                            if usable && parameter.flags & PARAMETER_DECLARES_DEFAULT != 0 =>
                        {
                            parameters.push(expected);
                            mask |= 1 << index;
                        }
                        _ => {
                            usable = false;
                            break;
                        }
                    }
                }
                if usable && function.flags & FUNCTION_FLAG_INLINE != 0 {
                    return Err(unsupported(
                        line,
                        format!("inline library function `{name}`"),
                    ));
                }
                if usable {
                    matches.push(LibraryCall {
                        owner: candidate.owner.clone(),
                        name: name.to_owned(),
                        parameters,
                        return_type,
                        mask,
                        vararg_from,
                    });
                }
            }
        }
    }
    Ok(matches)
}

/// Pushes the receiver and arguments of a standard library call, then the call.
fn push_library_call(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    receiver: Option<&Expr>,
    args: &[Expr],
    call: &LibraryCall,
) -> Ty {
    let mut expected = call.parameters.iter().copied();
    if let Some(receiver) = receiver {
        let ty = expected.next().expect("a receiver parameter");
        push_argument(method, context, scope, receiver, ty);
    }
    let fixed = call.vararg_from.unwrap_or(args.len());
    for (arg, ty) in args[..fixed].iter().zip(expected.by_ref()) {
        push_argument(method, context, scope, arg, ty);
    }
    if let Some(from) = call.vararg_from {
        push_vararg_array(method, context, scope, &args[from..]);
        expected.next();
    }
    if call.mask == 0 {
        let descriptor = function_descriptor(&call.parameters, call.return_type);
        method.invoke_static(&call.owner, &call.name, &descriptor);
        return call.return_type;
    }
    for ty in expected {
        push_omitted(method, ty);
    }
    method.push_int(call.mask);
    method.push_null();
    let mut parameters = call.parameters.clone();
    parameters.extend([Ty::Int, Ty::Erased]);
    let descriptor = function_descriptor(&parameters, call.return_type);
    method.invoke_static(&call.owner, &format!("{}$default", call.name), &descriptor);
    call.return_type
}

/// Whether a statement calls a function whose only parameter is a `vararg`, with no argument. kotlinc
/// marks such a statement's line at the call instruction, after the empty array, rather than at the
/// start of the statement; with a fixed argument before the `vararg` the start is marked (measured).
fn is_empty_vararg_call(context: &Context, file: usize, call: &Call) -> bool {
    matches!(
        resolve_function(context, file, &call.callee, call.line),
        Ok(Some((_, callee))) if is_vararg(callee) && callee.parameters.len() == 1 && call.args.is_empty()
    )
}

/// Checks a call of a function whose last parameter is a `vararg` of `String`: the arguments before
/// it against their parameters, and the rest against `String`.
fn check_vararg_call(
    context: &Context,
    scope: &Scope,
    callee: &Signature,
    call: &Call,
) -> Result<(), CodegenError> {
    let fixed = callee.parameters.len() - 1;
    if call.args.len() < fixed {
        return Err(unsupported(
            call.line,
            format!(
                "call to `{}` with {} arguments",
                call.callee,
                call.args.len()
            ),
        ));
    }
    for (index, arg) in call.args.iter().enumerate() {
        let expected = if index < fixed {
            callee.parameters[index]
        } else {
            Ty::String
        };
        if !check_value(context, scope, arg, call.line)?.assignable_to(expected) {
            return Err(unsupported(call.line, "argument of another type"));
        }
    }
    Ok(())
}

/// Packs the arguments of a `vararg` parameter into an array of `String`s, as kotlinc does: the
/// array is built in a temporary local that is free again after the call, each element is stored
/// in order, and the array is loaded for the call.
fn push_vararg_array(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    elements: &[Expr],
) {
    if elements.is_empty() {
        method.push_int(0);
        method.new_reference_array(STRING_CLASS);
        return;
    }
    let slot = scope.next_temporary();
    method.set_max_locals(u16::from(slot) + 1);
    method.push_int(i32::try_from(elements.len()).expect("too many arguments"));
    method.new_reference_array(STRING_CLASS);
    method.store_reference(slot, "[Ljava/lang/String;");
    for (index, element) in elements.iter().enumerate() {
        method.load_reference(slot);
        method.push_int(i32::try_from(index).expect("too many arguments"));
        push_argument(method, context, scope, element, Ty::String);
        method.store_reference_element();
    }
    method.load_reference(slot);
}

/// The parameter descriptors and the return descriptor of a method descriptor. `None` when a
/// parameter is an array, which the subset does not support.
fn descriptor_parts(descriptor: &str) -> Option<(Vec<&str>, &str)> {
    let rest = descriptor.strip_prefix('(')?;
    let close = rest.find(')')?;
    let (parameters, return_descriptor) = (&rest[..close], &rest[close + 1..]);
    let mut parts = Vec::new();
    let mut start = 0;
    while start < parameters.len() {
        let end = match parameters.as_bytes()[start] {
            b'[' => return None,
            b'L' => start + parameters[start..].find(';')? + 1,
            _ => start + 1,
        };
        parts.push(&parameters[start..end]);
        start = end;
    }
    Some((parts, return_descriptor))
}

/// The type of a Java parameter or result, for the descriptors the subset supports. A `String`
/// result is a platform type, which the subset does not support yet.
fn java_type(descriptor: &str, is_result: bool) -> Option<Ty> {
    match descriptor {
        "I" => Some(Ty::Int),
        "Z" => Some(Ty::Boolean),
        "V" if is_result => Some(Ty::Unit),
        "Ljava/lang/String;" if !is_result => Some(Ty::String),
        "Ljava/lang/CharSequence;" if !is_result => Some(Ty::CharSequence),
        _ => None,
    }
}

/// A static method of a JDK class chosen for a call.
struct JavaCall {
    owner: String,
    name: String,
    descriptor: String,
    parameters: Vec<Ty>,
    return_type: Ty,
}

/// The JDK class that a receiver names, when it names one: `Math` in `Math.max(3, 4)`. A name that
/// is a local, a parameter or a property is not a class.
fn java_static_owner(
    context: &Context,
    scope: &Scope,
    receiver: &Expr,
    line: u32,
) -> Result<Option<String>, CodegenError> {
    let Expr::Name(name) = receiver else {
        return Ok(None);
    };
    if scope.resolve(name).is_some() {
        return Ok(None);
    }
    let from_sources = context.java.iter().any(|class| class.name == *name);
    let internal = if from_sources {
        name.clone()
    } else {
        format!("{JAVA_DEFAULT_PACKAGE}/{name}")
    };
    match java_class(context, &internal, line)? {
        Some(class) if from_sources || class.access & ACC_PUBLIC != 0 => Ok(Some(internal)),
        _ => Ok(None),
    }
}

/// The class with this internal name: one of the Java sources of the compilation, or else a JDK
/// class.
fn java_class(
    context: &Context,
    internal: &str,
    line: u32,
) -> Result<Option<Rc<ClassInfo>>, CodegenError> {
    if let Some(class) = context.java.iter().find(|class| class.name == internal) {
        return Ok(Some(Rc::clone(class)));
    }
    match context.jdk {
        Some(jdk) => jdk
            .class(internal)
            .map_err(|error| unsupported(line, error)),
        None => Ok(None),
    }
}

/// Finds the public static method of a JDK class that a call refers to. `None` when none matches.
fn resolve_java_static(
    context: &Context,
    scope: &Scope,
    owner: &str,
    name: &str,
    args: &[Expr],
    line: u32,
) -> Result<Option<JavaCall>, CodegenError> {
    let class = java_class(context, owner, line)?
        .ok_or_else(|| unsupported(line, format!("class `{owner}`")))?;
    let mut arguments = Vec::with_capacity(args.len());
    for arg in args {
        arguments.push(check_value(context, scope, arg, line)?);
    }
    let mut matches = Vec::new();
    for method in &class.methods {
        if method.name != name
            || method.access & (ACC_PUBLIC | ACC_STATIC) != ACC_PUBLIC | ACC_STATIC
        {
            continue;
        }
        let Some((descriptors, return_descriptor)) = descriptor_parts(&method.descriptor) else {
            continue;
        };
        let Some(return_type) = java_type(return_descriptor, true) else {
            continue;
        };
        if descriptors.len() != args.len() {
            continue;
        }
        let mut parameters = Vec::with_capacity(args.len());
        let mut usable = true;
        for (descriptor, actual) in descriptors.iter().zip(&arguments) {
            match java_type(descriptor, false) {
                Some(expected) if actual.assignable_to(expected) => parameters.push(expected),
                _ => {
                    usable = false;
                    break;
                }
            }
        }
        if usable {
            matches.push(JavaCall {
                owner: owner.to_owned(),
                name: name.to_owned(),
                descriptor: method.descriptor.clone(),
                parameters,
                return_type,
            });
        }
    }
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => Err(unsupported(line, format!("ambiguous call of `{name}`"))),
    }
}

/// Pushes the arguments of a static JDK call, then the call.
fn push_java_call(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    args: &[Expr],
    call: &JavaCall,
) -> Ty {
    for (arg, expected) in args.iter().zip(&call.parameters) {
        push_argument(method, context, scope, arg, *expected);
    }
    method.invoke_static(&call.owner, &call.name, &call.descriptor);
    call.return_type
}

/// The value of an `Int` expression made of literals, which kotlinc folds at compile time. The
/// arithmetic wraps as the JVM's does. A division by zero is left to run.
fn constant_int(value: &Expr) -> Option<i32> {
    match value {
        Expr::Int(number) => Some(*number),
        Expr::Binary {
            op, left, right, ..
        } => {
            let (left, right) = (constant_int(left)?, constant_int(right)?);
            match op {
                BinaryOp::Add => Some(left.wrapping_add(right)),
                BinaryOp::Subtract => Some(left.wrapping_sub(right)),
                BinaryOp::Multiply => Some(left.wrapping_mul(right)),
                BinaryOp::Divide | BinaryOp::Remainder if right == 0 => None,
                BinaryOp::Divide => Some(left.wrapping_div(right)),
                BinaryOp::Remainder => Some(left.wrapping_rem(right)),
            }
        }
        _ => None,
    }
}

fn int_op(op: BinaryOp) -> IntOp {
    match op {
        BinaryOp::Add => IntOp::Add,
        BinaryOp::Subtract => IntOp::Subtract,
        BinaryOp::Multiply => IntOp::Multiply,
        BinaryOp::Divide => IntOp::Divide,
        BinaryOp::Remainder => IntOp::Remainder,
    }
}

/// Pushes a template. A single `$name` is `String.valueOf`. Other templates are built with a
/// `StringBuilder`: a one-character literal is appended as a `char`, a longer one as a `String`, and
/// each reference as a `String`.
fn push_template(method: &mut MethodWriter<'_>, scope: &Scope, parts: &[Part]) {
    if let [Part::Name(name)] = parts {
        let binding = scope.resolve(name).expect("checked before lowering");
        load_binding(method, scope, name, binding);
        match binding.ty {
            Ty::Int => {
                method.invoke_static(STRING_CLASS, "valueOf", "(I)Ljava/lang/String;");
            }
            _ => {
                method.invoke_static(
                    STRING_CLASS,
                    "valueOf",
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                );
            }
        }
        return;
    }
    method.new_object(STRING_BUILDER);
    method.dup();
    method.invoke_special(STRING_BUILDER, "<init>", "()V");
    for part in parts {
        match part {
            Part::Text(text) if text.chars().count() == 1 => {
                let code = text.chars().next().map_or(0, |c| c as i32);
                method.push_int(code);
                method.invoke_virtual(STRING_BUILDER, "append", "(C)Ljava/lang/StringBuilder;");
            }
            Part::Text(text) => {
                method.ldc_string(text);
                method.invoke_virtual(
                    STRING_BUILDER,
                    "append",
                    "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
                );
            }
            Part::Name(name) => {
                let binding = scope.resolve(name).expect("checked before lowering");
                load_binding(method, scope, name, binding);
                match binding.ty {
                    Ty::Int => {
                        method.invoke_virtual(
                            STRING_BUILDER,
                            "append",
                            "(I)Ljava/lang/StringBuilder;",
                        );
                    }
                    _ => {
                        method.invoke_virtual(
                            STRING_BUILDER,
                            "append",
                            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
                        );
                    }
                }
            }
        }
    }
    method.invoke_virtual(STRING_BUILDER, "toString", "()Ljava/lang/String;");
}

fn unsupported(line: u32, what: impl Into<String>) -> CodegenError {
    CodegenError {
        line,
        message: format!("{} is not supported yet", what.into()),
    }
}

/// The enum class whose entry `name` a receiver names, such as `Color` in `Color.RED`: a name that
/// no local or parameter binds, and that is an `enum class` declared in the file with that entry.
fn enum_entry_of(context: &Context, scope: &Scope, receiver: &Expr, name: &str) -> Option<usize> {
    let Expr::Name(class_name) = receiver else {
        return None;
    };
    if scope.resolve(class_name).is_some() {
        return None;
    }
    context.classes.iter().position(|class| {
        class.file == scope.file
            && class
                .enum_entries
                .as_ref()
                .is_some_and(|entries| entries.iter().any(|entry| entry == name))
            && class.name.rsplit('/').next() == Some(class_name.as_str())
    })
}

/// The object or companion object that a receiver names, such as `Greeter` in `Greeter.greet()`: a
/// name that no local or parameter binds, and that is an `object` declared in the file, or a class
/// declared in the file with a companion object. Its index in `Context::classes`, which is the
/// object or the companion.
fn object_receiver(context: &Context, scope: &Scope, receiver: &Expr) -> Option<usize> {
    let Expr::Name(name) = receiver else {
        return None;
    };
    if scope.resolve(name).is_some() {
        return None;
    }
    context
        .classes
        .iter()
        .position(|class| {
            class.object
                && class.file == scope.file
                && class.name.rsplit('/').next() == Some(name.as_str())
        })
        .or_else(|| {
            let outer = context.classes.iter().position(|class| {
                class.companion.is_some() && class.file == scope.file && class.name == *name
            })?;
            context.classes[outer].companion
        })
}

/// Pushes the instance of an object or companion object: its `INSTANCE` field, or the `Companion`
/// field of the class that declares it.
fn push_singleton(method: &mut MethodWriter<'_>, context: &Context, index: usize) {
    let class = &context.classes[index];
    match class.companion_of {
        Some(outer) => {
            refer_to_companion(context, index);
            method.get_static(
                &context.classes[outer].name,
                COMPANION_NAME,
                &format!("L{};", class.name),
            );
        }
        None => method.get_static(&class.name, "INSTANCE", &format!("L{};", class.name)),
    }
}

/// The descriptor of `Iterable.all`, the inline library function that kotlinc expands in place.
const ALL_DESCRIPTOR: &str = "(Ljava/lang/Iterable;Lkotlin/jvm/functions/Function1;)Z";
/// The descriptor of `Iterable.map`.
const MAP_DESCRIPTOR: &str =
    "(Ljava/lang/Iterable;Lkotlin/jvm/functions/Function1;)Ljava/util/List;";
const ITERABLE_CLASS: &str = "java/lang/Iterable";
const INTRINSICS_CLASS: &str = "kotlin/jvm/internal/Intrinsics";
const INTEGER_CLASS: &str = "java/lang/Integer";

/// An inline function of the stdlib, on a `List<String>`, that kotlinc expands in place from the
/// bytecode of the stdlib. What kotlinc does for each differs, and is recorded here.
#[derive(Clone, Copy, PartialEq, Eq)]
enum InlineFunction {
    All,
    Map,
}

impl InlineFunction {
    fn name(self) -> &'static str {
        match self {
            InlineFunction::All => "all",
            InlineFunction::Map => "map",
        }
    }

    fn descriptor(self) -> &'static str {
        match self {
            InlineFunction::All => ALL_DESCRIPTOR,
            InlineFunction::Map => MAP_DESCRIPTOR,
        }
    }

    /// The number of instructions of the stdlib's call of the lambda: for `all`, the call, the cast
    /// and the unboxing of its `Boolean`; for `map`, the call alone, since its result is an `Object`.
    fn call_length(self) -> usize {
        match self {
            InlineFunction::All => 5,
            InlineFunction::Map => 3,
        }
    }

    /// Whether the stack below the lambda's call is spilled to a temporary while the lambda's body
    /// runs: `map` adds each element to a collection that stays on the stack.
    fn spills_stack(self) -> bool {
        self == InlineFunction::Map
    }

    /// Whether the call's result is a reference, which kotlinc ends with a `nop`.
    fn returns_reference(self) -> bool {
        self == InlineFunction::Map
    }
}

/// The inline function a call is, if it is `all` or `map` with a lambda literal on a `List<String>`.
fn inline_function_of(
    context: &Context,
    scope: &Scope,
    receiver: &Expr,
    name: &str,
    args: &[Expr],
) -> Option<InlineFunction> {
    let [Expr::Lambda { line, .. }] = args else {
        return None;
    };
    let function = match name {
        "all" => InlineFunction::All,
        "map" => InlineFunction::Map,
        _ => return None,
    };
    matches!(
        check_value(context, scope, receiver, *line),
        Ok(Ty::StringList)
    )
    .then_some(function)
}

/// The parameter and the expression of a lambda that an inline function expands, such as
/// `{ it.length > 2 }`.
fn inline_lambda(lambda: &Expr, line: u32) -> Result<(&str, &Expr), CodegenError> {
    let Expr::Lambda {
        parameter: Some(parameter),
        body,
        ..
    } = lambda
    else {
        return Err(unsupported(line, "an inline lambda without a parameter"));
    };
    let [Statement::Expr { expr, .. }] = body.as_slice() else {
        return Err(unsupported(line, "an inline lambda of several statements"));
    };
    Ok((parameter, expr))
}

/// The type of the call of an inline function whose lambda has the expression `predicate`, for an
/// element of type `String`.
fn check_inline(
    context: &Context,
    scope: &Scope,
    function: InlineFunction,
    lambda: &Expr,
    line: u32,
) -> Result<Ty, CodegenError> {
    let (parameter, predicate) = inline_lambda(lambda, line)?;
    let inner = Scope::new(scope.file, &[(parameter.to_owned(), Ty::String)]);
    match (function, check_value(context, &inner, predicate, line)?) {
        (InlineFunction::All, Ty::Boolean) => Ok(Ty::Boolean),
        (InlineFunction::Map, Ty::Int) => Ok(Ty::IntList),
        (InlineFunction::Map, Ty::String) => Ok(Ty::StringList),
        _ => Err(unsupported(
            line,
            format!(
                "the lambda of `{}` returns a type that is not supported",
                function.name()
            ),
        )),
    }
}

/// The stdlib body of an inline function, decoded from the jar that declares it, with the class
/// that holds it, its source file, and the line of its source for each of its line table entries.
struct LibraryBody {
    code: MethodCode,
    part: String,
    source: String,
    /// `(pc, line)` of each line table entry, with the line of the stdlib's source file.
    lines: Vec<(u32, u32)>,
}

fn library_inline_body(
    context: &Context,
    function: InlineFunction,
    line: u32,
) -> Result<LibraryBody, CodegenError> {
    for library in context.libraries {
        let candidates = library
            .functions("kotlin/collections", function.name())
            .map_err(|error| unsupported(line, error))?;
        for candidate in candidates {
            let declared = &candidate.function;
            let on_iterable = declared
                .receiver
                .as_ref()
                .and_then(|receiver| receiver.class_name.as_deref())
                == Some("kotlin/collections/Iterable");
            if !on_iterable || declared.flags & FUNCTION_FLAG_INLINE == 0 {
                continue;
            }
            let bytes = library
                .class_bytes(&candidate.part)
                .map_err(|error| unsupported(line, error))?
                .ok_or_else(|| unsupported(line, format!("class `{}`", candidate.part)))?;
            let source = read_source_file(&bytes)
                .map_err(|error| unsupported(line, error))?
                .ok_or_else(|| unsupported(line, "a stdlib class without a source file"))?;
            let code = read_method_code(&bytes, function.name(), function.descriptor())
                .map_err(|error| unsupported(line, error))?
                .ok_or_else(|| unsupported(line, format!("the body of `{}`", function.name())))?;
            let ranges = match read_source_debug_extension(&bytes)
                .map_err(|error| unsupported(line, error))?
            {
                Some(smap) => {
                    kotlin_stratum_ranges(&smap).map_err(|error| unsupported(line, error))?
                }
                None => Vec::new(),
            };
            let mut lines = Vec::with_capacity(code.lines.len());
            for &(pc, virtual_line) in &code.lines {
                let real = ranges
                    .iter()
                    .find(|range| {
                        (range.output..range.output + range.count).contains(&virtual_line)
                    })
                    .map(|range| (range.file, range.real + virtual_line - range.output));
                let (file, real) = real.unwrap_or((1, virtual_line));
                if file != 1 {
                    return Err(unsupported(
                        line,
                        format!("a line of `{}` in another stdlib file", function.name()),
                    ));
                }
                lines.push((pc, real));
            }
            return Ok(LibraryBody {
                code,
                part: candidate.part.clone(),
                source,
                lines,
            });
        }
    }
    Err(unsupported(
        line,
        format!("the inline library function `{}`", function.name()),
    ))
}

/// The line numbers of a stdlib body in the order they first appear, grouped into runs of
/// consecutive lines: `(first line, count)`. Each run is one range of the source map.
fn source_runs(lines: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &(_, line) in lines {
        if runs
            .iter()
            .any(|&(first, count)| (first..first + count).contains(&line))
        {
            continue;
        }
        match runs.last_mut() {
            Some((first, count)) if *first + *count == line => *count += 1,
            _ => runs.push((line, 1)),
        }
    }
    runs
}

/// A local of an inlined body whose scope is open: its name and slot, the pc where it ends, and its
/// place in the stdlib's table, which is the order in which kotlinc closes its locals.
struct OpenLocal {
    name: String,
    slot: u16,
    end: u32,
    order: usize,
}

fn open_local(
    method: &mut MethodWriter<'_>,
    open: &mut Vec<OpenLocal>,
    name: &str,
    descriptor: &str,
    slot: u8,
    end: u32,
    order: usize,
) {
    method.declare_local(name, descriptor, u16::from(slot));
    open.push(OpenLocal {
        name: name.to_owned(),
        slot: u16::from(slot),
        end,
        order,
    });
}

/// Closes the locals whose scope ends at `pc`, in their table order.
fn close_ended(method: &mut MethodWriter<'_>, open: &mut Vec<OpenLocal>, pc: u32) {
    let mut ended: Vec<OpenLocal> = Vec::new();
    let mut index = 0;
    while index < open.len() {
        if open[index].end <= pc {
            ended.push(open.remove(index));
        } else {
            index += 1;
        }
    }
    ended.sort_by_key(|local| local.order);
    for local in ended {
        method.close_local(&local.name, local.slot);
    }
}

/// The name of a local of an inlined body in the caller: kotlinc adds `$iv` to the locals of an
/// inline function, and keeps the markers of the inlining as they are.
fn inline_local_name(name: &str) -> String {
    if name.starts_with("$i$") {
        name.to_owned()
    } else {
        format!("{name}$iv")
    }
}

/// The class a reference on the stack has after `instruction`, for the verification type of the
/// local it is stored in.
fn stored_reference_class(instruction: &Instruction) -> String {
    match &instruction.op {
        Op::Invoke(_, member) => member
            .descriptor
            .rsplit(')')
            .next()
            .and_then(|returned| returned.strip_prefix('L'))
            .and_then(|returned| returned.strip_suffix(';'))
            .map_or_else(|| OBJECT_CLASS.to_owned(), str::to_owned),
        Op::Type(_, class) => class.clone(),
        _ => OBJECT_CLASS.to_owned(),
    }
}

/// Pushes `receiver.name { lambda }` for an inline function of the stdlib, expanded in place from
/// its bytecode: the receiver is checked and stored in a local, the body's instructions are copied
/// with their locals renumbered and their returns turned into jumps to the end, and the call of the
/// lambda is replaced by the lambda's own body, with its marker local. The source lines of the
/// stdlib are numbered after the file's lines in the source map.
fn push_inline(
    method: &mut MethodWriter<'_>,
    context: &Context,
    scope: &Scope,
    function: InlineFunction,
    receiver: &Expr,
    lambda: &Expr,
    line: u32,
) -> Ty {
    let (parameter, predicate) = inline_lambda(lambda, line).expect("checked before lowering");
    let lambda_line = match lambda {
        Expr::Lambda { line, .. } => *line,
        _ => line,
    };
    let LibraryBody {
        code,
        part,
        source,
        lines,
    } = library_inline_body(context, function, line).expect("checked before lowering");
    let runs: Vec<(u32, u32, u32)> = source_runs(&lines)
        .into_iter()
        .map(|(first, count)| {
            let output = context.smap.borrow_mut().add_library(
                line,
                first,
                count,
                source.clone(),
                part.clone(),
            );
            (first, count, output)
        })
        .collect();
    let output_line = |real: u32| -> u32 {
        let (first, _, output) = runs
            .iter()
            .find(|(first, count, _)| (*first..*first + *count).contains(&real))
            .expect("every line of the body is in a run");
        output + real - first
    };
    let line_at = |pc: u32| -> Option<u32> {
        lines
            .iter()
            .rev()
            .find(|(start, _)| *start <= pc)
            .map(|(_, real)| *real)
    };
    let instructions = &code.instructions;
    let last = instructions.len() - 1;
    let named: Vec<(usize, &LocalVariable)> = code
        .locals
        .iter()
        .enumerate()
        .filter(|(_, local)| local.slot != 0 && local.slot != 1)
        .collect();
    let receiver_order = code
        .locals
        .iter()
        .position(|local| local.slot == 0)
        .unwrap_or(0);
    let receiver_name = code
        .locals
        .iter()
        .find(|local| local.slot == 0)
        .map_or_else(
            || format!("$this${}", function.name()),
            |local| local.name.clone(),
        );
    method.line(line);
    push_value(method, context, scope, receiver);
    method.check_cast(ITERABLE_CLASS);
    let mut inner = scope.clone();
    let this_slot = inner.temporary_slot();
    method.store_reference(this_slot, ITERABLE_CLASS);
    let mut slots: std::collections::HashMap<u16, (u8, String)> = std::collections::HashMap::new();
    slots.insert(0, (this_slot, ITERABLE_CLASS.to_owned()));
    let mut open: Vec<OpenLocal> = Vec::new();
    open_local(
        method,
        &mut open,
        &inline_local_name(&receiver_name),
        "Ljava/lang/Iterable;",
        this_slot,
        code.code_length,
        receiver_order,
    );
    let mut labels: std::collections::HashMap<u32, Label> = std::collections::HashMap::new();
    let mut loop_heads: HashSet<u32> = HashSet::new();
    for instruction in instructions {
        if let Op::Branch(_, target) = instruction.op {
            labels.entry(target).or_insert_with(|| method.new_label());
            if target <= instruction.pc {
                loop_heads.insert(target);
            }
        }
    }
    let end = method.new_label();
    let facade = context.files[scope.file].facade_name.clone();
    let mut index = 0;
    let mut result = Ty::Boolean;
    while index < instructions.len() {
        let pc = instructions[index].pc;
        if let Some(label) = labels.get(&pc).copied() {
            if loop_heads.contains(&pc) {
                method.place_loop_head(label);
            } else {
                method.place(label);
            }
        }
        close_ended(method, &mut open, pc);
        if let Some(source_line) = lines
            .iter()
            .find(|(start, _)| *start == pc)
            .map(|(_, real)| *real)
        {
            method.line(output_line(source_line));
        }
        for &(order, local) in named.iter().filter(|(_, local)| local.start as u32 == pc) {
            let (slot, _) = slots[&local.slot].clone();
            open_local(
                method,
                &mut open,
                &inline_local_name(&local.name),
                &local.descriptor,
                slot,
                u32::from(local.start) + u32::from(local.length),
                order,
            );
        }
        if let Some(width) = intrinsic_check_at(instructions, index) {
            index += width;
            continue;
        }
        if let Some(element) = predicate_call_at(instructions, index, function) {
            let (element_slot, _) = slots[&element].clone();
            method.load_reference(element_slot);
            method.check_cast("java/lang/String");
            let parameter_slot = inner.declare(parameter, Ty::String, false);
            method.store_reference(parameter_slot, "java/lang/String");
            let marker_slot = inner.temporary_slot();
            let spill = if function.spills_stack() {
                let Some(Instruction {
                    op: Op::Load(0x19, below),
                    ..
                }) = index
                    .checked_sub(1)
                    .and_then(|before| instructions.get(before))
                else {
                    unreachable!("`map` calls the lambda above the collection it adds to")
                };
                let (below_slot, below_class) = slots[below].clone();
                let spill_slot = inner.temporary_slot();
                method.store_reference(spill_slot, &below_class);
                let _ = below_slot;
                Some(spill_slot)
            } else {
                None
            };
            method.declare_local(parameter, "Ljava/lang/String;", u16::from(parameter_slot));
            let (number, enclosing) = {
                let mut lambdas = context.lambdas.borrow_mut();
                lambdas.next += 1;
                (lambdas.next, lambdas.function.clone())
            };
            let marker = format!("$i$a$-{}-{facade}${enclosing}${number}", function.name());
            method.push_int(0);
            method.store_int(marker_slot);
            method.declare_local(&marker, "I", u16::from(marker_slot));
            method.line(lambda_line);
            let ty = push_value(method, context, &inner, predicate);
            method.close_local(&marker, u16::from(marker_slot));
            method.close_local(parameter, u16::from(parameter_slot));
            if ty == Ty::Int {
                method.invoke_static(INTEGER_CLASS, "valueOf", "(I)Ljava/lang/Integer;");
            }
            result = match (function, ty) {
                (InlineFunction::All, _) => Ty::Boolean,
                (InlineFunction::Map, Ty::Int) => Ty::IntList,
                _ => Ty::StringList,
            };
            if let Some(spill_slot) = spill {
                method.load_reference(spill_slot);
                method.swap();
            }
            index += function.call_length();
            if let Some(source_line) = instructions.get(index).and_then(|next| line_at(next.pc)) {
                method.line(output_line(source_line));
            }
            continue;
        }
        match &instructions[index].op {
            Op::Load(opcode, slot) => {
                let (caller, _) = slots[slot].clone();
                if *opcode == 0x19 {
                    method.load_reference(caller);
                } else {
                    method.load_int(caller);
                }
            }
            Op::Store(opcode, slot) => {
                let before = &instructions[index.saturating_sub(1)];
                let class = match before.op {
                    Op::Load(0x19, copied) => slots[&copied].1.clone(),
                    _ => stored_reference_class(before),
                };
                let caller = match slots.get(slot) {
                    Some((caller, _)) => *caller,
                    None => {
                        let caller = inner.temporary_slot();
                        slots.insert(*slot, (caller, class.clone()));
                        caller
                    }
                };
                if *opcode == 0x3a {
                    method.store_reference(caller, &class);
                } else {
                    method.store_int(caller);
                }
            }
            Op::PushInt(value) => method.push_int(*value),
            Op::PushString(text) => method.ldc_string(text),
            Op::Branch(opcode, target) => {
                let label = labels[target];
                match opcode {
                    0x99 => method.jump_if_zero(IntCompare::Eq, label),
                    0x9a => method.jump_if_zero(IntCompare::Ne, label),
                    0xa7 => method.goto(label),
                    other => unreachable!("branch 0x{other:02x} is not in the stdlib bodies"),
                }
            }
            Op::Invoke(opcode, member) => match opcode {
                0xb6 => method.invoke_virtual(&member.owner, &member.name, &member.descriptor),
                0xb7 => method.invoke_special(&member.owner, &member.name, &member.descriptor),
                0xb8 => method.invoke_static(&member.owner, &member.name, &member.descriptor),
                0xb9 => method.invoke_interface(&member.owner, &member.name, &member.descriptor),
                other => unreachable!("invoke 0x{other:02x} is not in the stdlib bodies"),
            },
            Op::Type(opcode, class) => match opcode {
                0xbb => method.new_object(class),
                0xbd => method.new_reference_array(class),
                0xc0 => method.check_cast(class),
                0xc1 => method.instance_of(class),
                other => unreachable!("type 0x{other:02x} is not in the stdlib bodies"),
            },
            Op::Simple(0xac | 0xb0) => {
                if index != last {
                    method.goto(end);
                }
            }
            Op::Simple(0x00) => method.nop(),
            Op::Simple(0x01) => method.push_null(),
            Op::Simple(0x57) => method.pop(),
            Op::Simple(0x59) => method.dup(),
            Op::Simple(0x5f) => method.swap(),
            Op::Simple(other) => unreachable!("opcode 0x{other:02x} is not in the stdlib bodies"),
            other => unreachable!("{other:?} is not in the stdlib bodies"),
        }
        index += 1;
    }
    method.place(end);
    if function.returns_reference() {
        method.nop();
    }
    close_ended(method, &mut open, u32::MAX);
    method.set_max_locals(u16::from(inner.max_slot));
    result
}

/// The number of instructions of the `checkNotNullParameter` check at `index`, which an inlined
/// body does not repeat: `aload; ldc name; invokestatic Intrinsics.checkNotNullParameter`.
fn intrinsic_check_at(instructions: &[Instruction], index: usize) -> Option<usize> {
    match instructions.get(index..index + 3)? {
        [
            Instruction {
                op: Op::Load(0x19, _),
                ..
            },
            Instruction {
                op: Op::PushString(_),
                ..
            },
            Instruction {
                op: Op::Invoke(0xb8, member),
                ..
            },
        ] if member.owner == INTRINSICS_CLASS && member.name == "checkNotNullParameter" => Some(3),
        _ => None,
    }
}

/// The element slot of the lambda's call at `index`: `aload function; aload element;
/// Function1.invoke`, followed for `all` by the cast and the unboxing of its `Boolean`.
fn predicate_call_at(
    instructions: &[Instruction],
    index: usize,
    function: InlineFunction,
) -> Option<u16> {
    let call = instructions.get(index..index + function.call_length())?;
    let [
        Instruction {
            op: Op::Load(0x19, 1),
            ..
        },
        Instruction {
            op: Op::Load(0x19, element),
            ..
        },
        Instruction {
            op: Op::Invoke(0xb9, invoke),
            ..
        },
        rest @ ..,
    ] = call
    else {
        return None;
    };
    if invoke.owner != "kotlin/jvm/functions/Function1" || invoke.name != "invoke" {
        return None;
    }
    match (function, rest) {
        (InlineFunction::Map, []) => Some(*element),
        (
            InlineFunction::All,
            [
                Instruction {
                    op: Op::Type(0xc0, boolean),
                    ..
                },
                Instruction {
                    op: Op::Invoke(0xb6, unboxing),
                    ..
                },
            ],
        ) if boolean == "java/lang/Boolean" && unboxing.name == "booleanValue" => Some(*element),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::facade_class_name;

    #[test]
    fn facade_names() {
        assert_eq!(facade_class_name("main.kt"), "MainKt");
        assert_eq!(facade_class_name("util.kt"), "UtilKt");
    }
}
