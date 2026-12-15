//! Symbols of classes and their members, whichever their origin: the sources, Kotlin metadata of a
//! class file or of the built-ins, or a Java class file.

use std::rc::Rc;

use kt_parse::ast::{FunctionDeclaration, Parameter, PropertyDeclaration};

use crate::names::ClassId;
use crate::types::{Type, TypeParamId, Variance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Enum,
    EnumEntry,
    Annotation,
    Object,
    Companion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modality {
    Final,
    Open,
    Abstract,
    Sealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Internal,
    Protected,
    Private,
    PrivateToThis,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Declared in source file `file`.
    Source { file: usize },
    /// Read from the Kotlin metadata of a library class file.
    Kotlin,
    /// A built-in class or package member of a `.kotlin_builtins` file.
    Builtin,
    /// A Java class file.
    Java,
}

impl FunctionSymbol<'_> {
    /// Whether the function is `internal` to a library, which this module cannot call.
    pub fn hidden_library_member(&self) -> bool {
        self.visibility == Visibility::Internal
            && matches!(self.origin, Origin::Kotlin | Origin::Builtin | Origin::Java)
    }
}

#[derive(Debug, Clone)]
pub struct TypeParamData {
    pub name: String,
    pub variance: Variance,
    pub reified: bool,
    pub bounds: Vec<Type>,
    /// Whether the bounds are written in the source (`T : Any?` is kept in the metadata; an
    /// implicit `Any?` is not).
    pub written_bounds: bool,
}

#[derive(Debug, Clone)]
pub struct ValueParam {
    pub name: String,
    /// The parameter's type; for a `vararg`, the array type.
    pub ty: Type,
    pub vararg_element: Option<Type>,
    pub has_default: bool,
    pub crossinline: bool,
    pub noinline: bool,
}

/// Where a member is declared: in a class, or at the top level of a package (with the JVM class
/// that holds it, when known).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    Class(ClassId),
    Package {
        package: String,
        /// The facade's internal name, such as `kotlin/collections/CollectionsKt`.
        facade: Option<String>,
    },
    /// A local function or a member of a local or anonymous class, by the checker's key.
    Local(u32),
}

#[derive(Debug, Clone, Default)]
pub struct FunctionFlags {
    pub inline: bool,
    /// The class whose method holds the body of a library function: its multifile part, which the
    /// facade the call names delegates to. Unset for the functions of the module.
    pub body_class: Option<String>,
    pub operator: bool,
    pub infix: bool,
    pub suspend: bool,
    pub external: bool,
    pub tailrec: bool,
    /// A static method (Java static, or `@JvmStatic`).
    pub is_static: bool,
    /// `@JvmStatic`: a member of an object or companion that the JVM has as a static method. It is
    /// still a member for Kotlin, so `is_static` stays false.
    pub jvm_static: bool,
    /// `@JvmOverloads`: the JVM overloads that leave out the trailing defaulted parameters.
    pub jvm_overloads: bool,
    /// `@JvmSynthetic`: the JVM method is `ACC_SYNTHETIC` and kotlinc writes no nullability annotation.
    pub jvm_synthetic: bool,
    /// `@Synchronized`: the JVM method is `synchronized`.
    pub synchronized: bool,
    pub is_override: bool,
    /// The `ReturnValueStatus` of a library function, from its metadata bits 16-17: 0 unspecified, 1 must use,
    /// 2 explicitly ignorable. An override of it inherits it (kotlinc, `FirMustUseReturnValueStatusComponent`).
    pub return_value_status: u8,
    /// `@Throws(...)`: exception classes declared on the JVM method's `Exceptions` attribute.
    pub throws: Vec<ClassId>,
    /// When an overriding method inherits defaults from a supertype with a more general return
    /// type (`LensBuilder.required(): Lens` vs `BiDiLensBuilder.required(): BiDiLens`), holds the
    /// supertype's return type used by the `$default` method's JVM descriptor.
    pub default_return_type: Option<Type>,
    /// When an overriding method inherits defaults, its `owner` is the supertype that declares
    /// the defaults (their `$default` method). This holds the overriding method's own owner, the
    /// class whose body it is inferred and checked in (`this` is that class).
    pub body_owner: Option<Owner>,
}

/// What a function's call tells about its arguments when it returns (a Kotlin contract).
#[derive(Debug, Clone)]
pub struct ContractEffect {
    pub returns: ContractReturn,
    pub condition: ContractCondition,
}

/// The result an effect is conditioned on: `returns()`, `returns(true)`, `returns(false)`,
/// `returns(null)`, or `returnsNotNull()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractReturn {
    Any,
    True,
    False,
    Null,
    NotNull,
}

#[derive(Debug, Clone)]
pub enum ContractCondition {
    /// A parameter (0 the receiver, `i + 1` value parameter `i`) is `null` or of a type; negated
    /// when `!= null` or `!is`.
    Null {
        parameter: usize,
        negated: bool,
    },
    Is {
        parameter: usize,
        negated: bool,
        ty: Type,
    },
    And(Vec<ContractCondition>),
    Or(Vec<ContractCondition>),
    /// A condition rmt does not interpret.
    Other,
}

pub struct FunctionSymbol<'a> {
    pub name: String,
    pub owner: Owner,
    pub type_params: Vec<TypeParamId>,
    pub receiver: Option<Type>,
    pub params: Vec<ValueParam>,
    pub return_type: Type,
    pub visibility: Visibility,
    pub modality: Modality,
    pub flags: FunctionFlags,
    /// The JVM method name and descriptor stated by the metadata or the class file, if any.
    pub jvm_name: Option<String>,
    pub jvm_descriptor: Option<String>,
    pub origin: Origin,
    pub declaration: Option<&'a FunctionDeclaration>,
    /// The effects of the function's contract, from its metadata.
    pub contract: Rc<Vec<ContractEffect>>,
}

pub struct PropertySymbol<'a> {
    pub name: String,
    pub owner: Owner,
    pub type_params: Vec<TypeParamId>,
    pub receiver: Option<Type>,
    pub ty: Type,
    pub is_var: bool,
    pub is_const: bool,
    pub is_jvm_field: bool,
    pub is_lateinit: bool,
    pub visibility: Visibility,
    pub modality: Modality,
    /// A Java field rather than a Kotlin property.
    pub java_field: bool,
    pub is_static: bool,
    pub getter_jvm: Option<(Option<String>, Option<String>)>,
    pub setter_jvm: Option<(Option<String>, Option<String>)>,
    pub field_jvm: Option<(Option<String>, Option<String>)>,
    /// The multifile part class that declares a library property (`kotlin/math/MathKt__MathJVMKt`), whose
    /// `@InlineOnly` getter is private there; the facade is `owner`'s.
    pub part: Option<String>,
    pub origin: Origin,
    pub declaration: Option<&'a PropertyDeclaration>,
    /// A `val`/`var` parameter of a primary constructor.
    pub constructor_parameter: Option<&'a Parameter>,
}

pub struct ClassSymbol<'a> {
    pub id: ClassId,
    pub kind: ClassKind,
    pub modality: Modality,
    pub visibility: Visibility,
    pub is_data: bool,
    pub is_inner: bool,
    pub is_value: bool,
    pub is_fun_interface: bool,
    pub type_params: Vec<TypeParamId>,
    /// The names and variances of the type parameters, as declared (source classes only).
    pub type_param_names: Vec<(String, Variance)>,
    /// Whether a type parameter has a bound, which the back end does not write yet.
    pub type_params_bounded: bool,
    pub supertypes: Vec<Type>,
    pub companion: Option<ClassId>,
    pub nested: Vec<String>,
    pub enum_entries: Vec<String>,
    /// The names of the entries that have a body (an anonymous subclass of the enum, `Op$PLUS`).
    pub enum_entry_bodies: Vec<String>,
    pub constructors: Vec<Rc<FunctionSymbol<'a>>>,
    pub functions: Vec<Rc<FunctionSymbol<'a>>>,
    pub properties: Vec<Rc<PropertySymbol<'a>>>,
    pub origin: Origin,
    /// The internal name of the class file, such as `java/util/Map$Entry`.
    pub jvm_name: String,
}

thread_local! {
    /// The underlying type of each value class read from a library, by internal name.
    static LIBRARY_VALUE_CLASSES: std::cell::RefCell<std::collections::HashMap<String, Type>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Records the underlying type of a value class read from a library (`Duration` is `Long`).
pub fn set_library_value_class(internal: &str, underlying: Type) {
    LIBRARY_VALUE_CLASSES.with(|table| {
        table.borrow_mut().insert(internal.to_owned(), underlying);
    });
}

/// The underlying type of a value class read from a library, by internal name. The unsigned types of
/// the stdlib are known before they are read: a literal (`5u`) is typed by them without a lookup.
pub fn library_value_class(internal: &str) -> Option<Type> {
    LIBRARY_VALUE_CLASSES
        .with(|table| table.borrow().get(internal).cloned())
        .or_else(|| unsigned_underlying(internal))
}

/// The underlying type of an unsigned class of the stdlib (`UInt(val data: Int)`, `ULong(val data: Long)`).
// Derived from the kotlin-stdlib 2.4.21 jar: `javap -p kotlin.UInt` has `private final int data`, and likewise
// `long` for `ULong`, `byte` for `UByte`, `short` for `UShort`.
fn unsigned_underlying(internal: &str) -> Option<Type> {
    let name = match internal {
        "kotlin/UInt" => "Int",
        "kotlin/ULong" => "Long",
        "kotlin/UByte" => "Byte",
        "kotlin/UShort" => "Short",
        _ => return None,
    };
    Some(Type::simple(crate::names::ClassId::new("kotlin", name)))
}
