//! Callable references to a member function of a class, used as a function value (`Cookie::keyValue`
//! as an argument), as kotlinc 2.4 compiles them for JVM 8: a `final synthetic` class that extends
//! `FunctionReferenceImpl` and implements `FunctionN`, named after the enclosing method
//! (`MainKt$pick$1`). Its `INSTANCE` is the value, and its `invoke` calls the member. A member whose
//! trailing parameters have defaults that the function type leaves out is called through its
//! `$default` method, and the class extends `AdaptedFunctionReference`.

use std::rc::Rc;

use kt_asm::annotation::AnnotationValue;

use kt_asm::opcodes as op;

use kt_asm::symbols::Constant;

use kt_asm::tree::{AnnotationNode, ClassNode, FieldNode, InnerClassNode, Insn};

use kt_front::symbols::{FunctionSymbol, Owner, PropertySymbol};

use kt_front::types::{Type, TypeArg, TypeParamId};

use kt_metadata::METADATA_VERSION;

use crate::code::{self, Code};

use crate::data::method;

use crate::facade::JAVA_8_MAJOR_VERSION;

use crate::lambda::{
    boxed, function_types, lambda_erased, lambda_interface, lambda_method, lambda_return,
};

use crate::module::Module;

use kt_front::fir::{Capture, Lambda};

mod build_lambda_class;
mod reference_class;
pub use build_lambda_class::*;
pub use reference_class::*;

const SUPER: &str = "kotlin/jvm/internal/FunctionReferenceImpl";

const ADAPTED_SUPER: &str = "kotlin/jvm/internal/AdaptedFunctionReference";

const PROPERTY_SUPER: &str = "kotlin/jvm/internal/PropertyReference1Impl";

const PROPERTY0_SUPER: &str = "kotlin/jvm/internal/PropertyReference0Impl";

const MUTABLE_PROPERTY_SUPER: &str = "kotlin/jvm/internal/MutablePropertyReference1Impl";

const MUTABLE_PROPERTY0_SUPER: &str = "kotlin/jvm/internal/MutablePropertyReference0Impl";

/// The capture of the class's `this` among the captured locals of a lambda class.
const THIS_CAPTURE: kt_front::fir::LocalId = kt_front::fir::LocalId::MAX - 1;

/// The capture of an extension receiver among the captured locals of a lambda class.
const RECEIVER_CAPTURE: kt_front::fir::LocalId = kt_front::fir::LocalId::MAX - 2;

const OBJECT: &str = "Ljava/lang/Object;";

const INTRINSICS: &str = "kotlin/jvm/internal/Intrinsics";

/// The class flags of a reference class: `final`, `super` and `synthetic`.
const CLASS_ACCESS: i32 = op::ACC_FINAL | op::ACC_SUPER | op::ACC_SYNTHETIC;

/// The `InnerClasses` flags of a reference class, which is anonymous: `static final synthetic`.
const INNER_ACCESS: i32 = op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC;

/// The `kotlin.Metadata` kind of a synthetic class, and its extra flags.
const SYNTHETIC_KIND: i32 = 3;

const SYNTHETIC_EXTRA_FLAGS: i32 = 1328;

/// The extra flags of a copy of an inlined body's class, which kotlinc writes for `$inlined$` copies.
const INLINED_COPY_EXTRA_FLAGS: i32 = 816;

/// The extra flags of the class of `enumValueOf`, whose body is inlined: the flags of an inlined copy
/// and the reified one, as kotlinc writes them.
const ENUM_VALUE_OF_EXTRA_FLAGS: i32 = 944;

/// A local function that a reference class calls through its facade's `access$` method (row 15u21a3a).
pub struct LocalTarget {
    /// The local function's method on the file facade (`memoFib$fib`).
    pub method: String,
    /// The locals the function captures, read from the reference's fields `$name`, first in the method's
    /// parameters.
    pub captured: Vec<CapturedField>,
    /// The names of the accessor's parameters: the captured names, then the function's.
    pub names: Vec<String>,
}

/// A captured local of a reference class: a final synthetic field `$name`, set by its constructor.
pub struct CapturedField {
    pub id: kt_front::fir::LocalId,
    pub name: String,
    pub descriptor: String,
    /// The generic `Signature` of the field, when the captured type is generic.
    pub signature: Option<String>,
}

/// The owner of a reference to a function of the `kotlin` package that has no facade, which kotlinc
/// names by the `Kotlin` object of `Intrinsics`.
const ENUM_VALUE_OF_OWNER: &str = "kotlin/jvm/internal/Intrinsics$Kotlin";

/// Where a reference class is named and enclosed: the class it is named after, the part of its name
/// that the method gives (`pick` in `Outer$pick$1`, or `f$pick` for a local), and its enclosing method
/// (none where kotlinc encloses it by the class: a companion's initializer). The arguments of a
/// superclass call are named `Outer$1` and enclosed by `<init>`.
struct Naming {
    outer: String,
    name_part: String,
    method: Option<String>,
}

/// A copy of a reference class in an inlined body: the class it is a copy of, which the source map
/// names.
struct CopyOf {
    source: String,
    /// The inline function that the copy is made from, whose outer class and method the class file
    /// writes first, as kotlinc does before the caller's `EnclosingMethod`.
    header: (String, String, String),
    /// Whether the copy's type is still a type parameter of its function (`xi` 944, as the reference
    /// class of that function has it).
    generic: bool,
}

/// What a reference class is made of.
struct ReferenceClass<'r, 'a> {
    /// Whether the reference is to a constructor, whose `invoke` makes the object.
    constructor: bool,
    /// Whether the reference is bound to a receiver, which its constructor takes.
    bound: bool,
    name: &'r str,
    owner: &'r str,
    owner_interface: bool,
    interface: &'r str,
    superclass: &'r str,
    function: &'r FunctionSymbol<'a>,
    /// The number of the member's parameters that the function type passes; the others are defaults.
    provided: usize,
    /// Whether the function is a top-level function, called as a static method of its facade.
    is_static: bool,
    /// The lambda whose body is the `invoke` of the class, for a library function.
    body: Option<&'r kt_front::fir::Lambda<'a>>,
    /// Whether the function is a top-level function, whose class has the flag `1`.
    facade_owner: bool,
    /// The generic signature of the function type's result, for a reference whose result is a type
    /// parameter (`TT;`); the class is public and reifies its class.
    result_signature: Option<String>,
    /// Whether the reference is in the body of a public inline function, whose class is public.
    public_body: bool,
    /// The source file of the class and its number of lines, for a class whose body is inlined.
    source: Option<(String, u32)>,
    /// The copy of an inlined body's class, when the reference is in an inlined body.
    copy_of: Option<CopyOf>,
    /// Whether the class is reified by its function: its static initializer checks it.
    reifies: bool,
    /// The parameter types of the function type: the receiver, then the parameters.
    params: &'r [Type],
    /// The return type of the function type.
    result_type: &'r Type,
    /// The enclosing class/function's type parameter names in scope, for generic signatures.
    type_names: &'r [(TypeParamId, String)],
    member_descriptor: &'r str,
    line: u32,
    outer: &'r str,
    method: Option<&'r str>,
    enclosing: &'r str,
    /// The local function that `invoke` calls through its facade's `access$` method, with its captured
    /// values in fields (row 15u21a3a).
    local: Option<&'r LocalTarget>,
}
