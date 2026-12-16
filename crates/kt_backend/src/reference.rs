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

/// Whether a reference to the function is a class that calls a local function of the module (kotlinc's
/// `FunctionReferenceImpl` subclass of a local function, `return ::fib`): a source function with no
/// receiver, inline body, default or `vararg` parameter, known to the module.
pub fn is_local_reference(facades: &Module<'_>, function: &FunctionSymbol<'_>) -> bool {
    let Owner::Local(key) = &function.owner else {
        return false;
    };
    matches!(function.origin, kt_front::symbols::Origin::Source { .. })
        && function.receiver.is_none()
        && !function.flags.inline
        && !function.flags.is_static
        && !function.flags.jvm_static
        && facades.local_function(*key).is_some()
        && function.params.iter().all(|parameter| {
            !parameter.has_default
                && parameter.vararg_element.is_none()
                && code::parameter_descriptor(parameter).is_ok()
        })
}

/// The local function that a reference to it is a class of (see `is_local_reference`): its file facade,
/// the target, and the descriptor of the method with the captured values as its first parameters.
pub fn local_reference<'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
) -> Result<Option<(String, LocalTarget, String)>, String> {
    if !is_local_reference(facades, function) {
        return Ok(None);
    }
    let Owner::Local(key) = &function.owner else {
        return Ok(None);
    };
    let Some((owner, method, captures)) = facades.local_function(*key) else {
        return Ok(None);
    };
    let mut captured = Vec::new();
    let mut names = Vec::new();
    for capture in &captures {
        match capture {
            Capture::Local {
                id,
                name,
                ty,
                shared,
            } => {
                if *shared {
                    return Err(format!(
                        "{}: a reference to a local function that captures a `var` is not lowered yet (row 15u21a3a)",
                        function.name
                    ));
                }
                let signature = code::generic_type_signature(ty, &code.type_names)?;
                captured.push(CapturedField {
                    id: *id,
                    name: format!("${name}"),
                    descriptor: code::captured_descriptor(ty, *shared)?,
                    signature: signature.contains('<').then_some(signature),
                });
                names.push(name.clone());
            }
            _ => {
                return Err(format!(
                    "{}: a reference to a local function that takes `this` or a receiver is not lowered yet (row 15u21a3a)",
                    function.name
                ));
            }
        }
    }
    names.extend(
        function
            .params
            .iter()
            .map(|parameter| parameter.name.clone()),
    );
    let descriptor = crate::facade::with_local_captures(
        &code::function_descriptor(function)?,
        &captures,
        &owner,
    )?;
    Ok(Some((
        owner,
        LocalTarget {
            method,
            captured,
            names,
        },
        descriptor,
    )))
}

/// The value of an unbound reference to a member function, which is the `INSTANCE` of its synthetic
/// class, checked to the function type. Returns the descriptor of the function type's interface.
pub fn reference_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    ty: &Type,
    line: u32,
) -> Result<String, String> {
    reference_value(code, facades, function, ty, line, None)
}

/// The owner of a reference to a function of the `kotlin` package that has no facade, which kotlinc
/// names by the `Kotlin` object of `Intrinsics`.
const ENUM_VALUE_OF_OWNER: &str = "kotlin/jvm/internal/Intrinsics$Kotlin";

/// Whether the function is `kotlin.enumValueOf`, the reified built-in whose reference is a class.
fn is_enum_value_of(function: &FunctionSymbol<'_>) -> bool {
    function.name == "enumValueOf"
        && matches!(&function.owner, Owner::Package { package, facade: None } if package == "kotlin")
}

/// Whether an unbound reference to the function is lowered as the lambda that calls it, rather than
/// as a synthetic class: a top-level function, an extension, a static member, or a member with a
/// primitive (or value class) parameter or result, which the class does not take.
/// Whether an unbound reference to a member function takes a value class of the module among its parameters
/// (`Box::sz` for `fun sz(k: Sku)`): kotlinc writes its reference class with `INSTANCE`, whose `invoke` unboxes
/// the value class argument (`checkcast Sku; unbox-impl`) and calls the mangled member. Derived from kotlinc
/// output, probe `gm_sku`.
pub fn is_unbound_member_with_value_class(function: &FunctionSymbol<'_>) -> bool {
    matches!(function.owner, Owner::Class(_))
        && function.receiver.is_none()
        && !function.flags.is_static
        && function
            .params
            .iter()
            .any(|parameter| code::is_module_value_class(&parameter.ty))
}

pub fn needs_lambda(function: &FunctionSymbol<'_>) -> bool {
    if is_static_reference(function)
        || is_library_reference(function)
        || is_builtin_member_reference(function)
    {
        return false;
    }
    if matches!(function.owner, Owner::Package { .. })
        || function.receiver.is_some()
        || function.flags.is_static
    {
        return true;
    }
    // A member of a class, primitive parameter or result included, is a class of its own (probe v1).
    if matches!(function.owner, Owner::Class(_)) {
        return false;
    }
    let Ok(descriptor) = code::function_descriptor(function) else {
        return false;
    };
    let Some(close) = descriptor.rfind(')') else {
        return false;
    };
    // A parameter with a default that the function type leaves out is not passed at all.
    let primitive_parameter = function.params.iter().any(|parameter| {
        !parameter.has_default
            && code::parameter_descriptor(parameter).is_ok_and(|d| !is_reference(&d))
    });
    primitive_parameter || !is_reference(&descriptor[close + 1..])
}

/// Whether a reference to the function is a class of its own, which calls a top-level function of the
/// module: no receiver, no inline body, no default or `vararg` parameter, and reference types only.
pub fn is_static_reference(function: &FunctionSymbol<'_>) -> bool {
    if !matches!(function.owner, Owner::Package { .. })
        || !matches!(function.origin, kt_front::symbols::Origin::Source { .. })
        || function.receiver.is_some()
        || function.flags.inline
        || function.flags.is_static
        || function.flags.jvm_static
    {
        return false;
    }
    function.params.iter().all(|parameter| {
        !parameter.has_default
            && parameter.vararg_element.is_none()
            && code::parameter_descriptor(parameter).is_ok()
    })
}

/// Whether a reference to a function of a library (or built-in) top-level function is a class whose
/// `invoke` is the call its lambda makes: a function of the reference types, with no defaults or type
/// parameters.
pub fn is_library_reference(function: &FunctionSymbol<'_>) -> bool {
    // A static method of a Java class (`UUID::fromString`) is one too, with its platform parameters.
    let java_static = matches!(function.owner, Owner::Class(_))
        && matches!(function.origin, kt_front::symbols::Origin::Java)
        && function.flags.is_static
        && function.receiver.is_none();
    let library_top_level = matches!(
        function.owner,
        Owner::Package {
            facade: Some(_),
            ..
        }
    ) && matches!(
        function.origin,
        kt_front::symbols::Origin::Kotlin | kt_front::symbols::Origin::Builtin
    ) && !function.flags.is_static;
    // An extension of the module (`String::urlDecoded`) is a top-level function with its receiver first.
    let source_extension = matches!(function.owner, Owner::Package { .. })
        && matches!(function.origin, kt_front::symbols::Origin::Source { .. })
        && function.receiver.is_some()
        && !function.flags.inline;
    // `enumValueOf` is reified: its type parameter is the class of the reference's type, which the
    // call takes from the reference's own type arguments.
    let enum_value_of = is_enum_value_of(function);
    if !(java_static || library_top_level || source_extension || enum_value_of)
        || function.flags.jvm_static
        || (!enum_value_of && !function.type_params.is_empty())
    {
        return false;
    }
    // A source extension on a primitive receiver (`Int::times3`) is a class too: its `invoke` takes the receiver
    // unboxed, as the first parameter. Derived from kotlinc output (probe `c`, sweep `y14`).
    let receiver_ok = function.receiver.as_ref().is_none_or(|receiver| {
        code::descriptor(receiver).is_ok_and(|d| is_reference(&d) || source_extension)
    });
    // A Java static method takes primitive parameters too (`Integer::sum`, `(int, int)`), which its class's
    // `invoke` takes as they are and boxes its result. Derived from kotlinc output, `samref15s4i16g`.
    receiver_ok
        && function.params.iter().all(|parameter| {
            !parameter.has_default
                && parameter.vararg_element.is_none()
                && code::parameter_descriptor(parameter)
                    .is_ok_and(|d| java_static || library_top_level || is_reference(&d))
        })
}

/// Whether a reference to an intrinsic member of a primitive class (`Int::plus`, `Int::compareTo`) is a
/// class of its own, whose `invoke` is the member's intrinsic on the unboxed parameters, as a reference to a
/// Java static is. Derived from kotlinc output (`builtinref15s4i16g2`, `builtinref15s4i16g4`): the class's
/// owner is `Integer.TYPE`, its signature `plus(I)I`, and `invoke(II)Integer` is `iadd` then `Integer.valueOf`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:getLambdaMetafactoryArguments
pub fn is_primitive_member_reference(function: &FunctionSymbol<'_>) -> bool {
    let Owner::Class(id) = &function.owner else {
        return false;
    };
    let Some((_, prim)) = primitive_owner(&code::jvm_name(&id.internal_name())) else {
        return false;
    };
    matches!(function.origin, kt_front::symbols::Origin::Builtin)
        && !function.flags.is_static
        && !function.flags.jvm_static
        && function.receiver.is_none()
        && function.type_params.is_empty()
        && function.params.iter().all(|parameter| {
            !parameter.has_default
                && parameter.vararg_element.is_none()
                && code::parameter_descriptor(parameter).is_ok_and(|d| d == prim)
        })
        && function.params.len() == usize::from(!is_unary_primitive_member(function))
        && code::function_descriptor(function).is_ok_and(|descriptor| {
            primitive_member_supported(&code::method_name(function), prim, &descriptor)
        })
}

/// Whether a reference to `String.plus` (`String::plus`, `plus(Any?)`) is a class of its own, whose `invoke`
/// is the string concatenation of its receiver and its argument (a `StringBuilder` of the two appends, as
/// kotlinc's inline body of `String?.plus`). Derived from kotlinc output (`builtinref15s4i16g2`'s `mergeStr`
/// probe): `invoke(String, Object)String`, `checkNotNullParameter` on the receiver as `p0`, `append(String)`,
/// `append(Object)`, `toString`.
pub fn is_string_plus_reference(function: &FunctionSymbol<'_>) -> bool {
    matches!(&function.owner, Owner::Class(id) if id.package == "kotlin" && id.relative == "String")
        && matches!(function.origin, kt_front::symbols::Origin::Builtin)
        && !function.flags.is_static
        && !function.flags.jvm_static
        && function.receiver.is_none()
        && function.type_params.is_empty()
        && function.name == "plus"
        && function.params.len() == 1
        && function.params.iter().all(|parameter| {
            !parameter.has_default
                && parameter.vararg_element.is_none()
                && code::parameter_descriptor(parameter).is_ok_and(|d| d == OBJECT)
        })
        && code::function_descriptor(function)
            .is_ok_and(|descriptor| descriptor == "(Ljava/lang/Object;)Ljava/lang/String;")
}

/// Whether a reference to a builtin member with an intrinsic body is a class of its own (`Int::plus`,
/// `String::plus`), whose `invoke` is that body rather than a call of the member.
pub fn is_builtin_member_reference(function: &FunctionSymbol<'_>) -> bool {
    is_primitive_member_reference(function) || is_string_plus_reference(function)
}

/// Whether an unbound reference to the property is a class of its own: a read-only member property of
/// a source class, which the class reads through its getter. Other properties are lambdas.
pub fn is_member_property(property: &PropertySymbol<'_>) -> bool {
    matches!(property.owner, Owner::Class(_))
        && matches!(
            property.origin,
            kt_front::symbols::Origin::Source { .. }
                | kt_front::symbols::Origin::Kotlin
                | kt_front::symbols::Origin::Builtin
        )
        // A `var` with a private setter is read-only here: kotlinc's class extends `PropertyReference1Impl`.
        && (!property.is_var || is_settable(property) || code::private_setter(property))
        && !property.is_const
        && !property.is_static
        && !property.java_field
        && property.receiver.is_none()
        && property.getter_jvm.as_ref().is_none_or(|(name, _)| {
            name.as_deref()
                .is_none_or(|name| name == code::getter_name(&property.name))
        })
        && property.type_params.is_empty()
        && code::descriptor(&property.ty).is_ok()
}

/// Whether an unbound reference to a top-level property of a source file, or to an extension property of
/// one, is a class of its own: a read-only public property with no type parameters, read through its
/// static getter in the file's facade. Other properties of a file are lambdas.
pub fn is_plain_file_property(property: &PropertySymbol<'_>) -> bool {
    matches!(property.owner, Owner::Package { .. })
        && matches!(property.origin, kt_front::symbols::Origin::Source { .. })
        && (!property.is_var || (property.receiver.is_none() && is_settable(property)))
        && !property.is_const
        && !property.is_static
        && !property.java_field
        // A private one (`::secret`) is read through the facade's `access$getSecret$p` accessor.
        && (property.visibility == kt_front::symbols::Visibility::Public
            || (property.visibility == kt_front::symbols::Visibility::Private
                && property.receiver.is_none()))
        && property.type_params.is_empty()
        && property.getter_jvm.as_ref().is_none_or(|(name, _)| {
            name.as_deref()
                .is_none_or(|name| name == code::getter_name(&property.name))
        })
        && code::descriptor(&property.ty).is_ok()
        && property
            .receiver
            .as_ref()
            .is_none_or(|receiver| code::descriptor(receiver).is_ok())
}

/// Whether a reference to a member property bound to a receiver (`user::name`) is a class of its own
/// that takes the receiver: a read-only member property, as an unbound one is.
pub fn is_bound_member_property(property: &PropertySymbol<'_>) -> bool {
    (is_member_property(property)
        || is_bound_extension_property(property)
        || is_bound_library_property(property))
        && !property.is_var
}

/// Whether a reference to an extension property of a library facade bound to a receiver (`c::code` with
/// a `Char`, `n::sign` with an `Int`) is a class of its own, as a bound extension of a source file is. Its
/// `get` unboxes a primitive receiver field and calls the facade's static getter (row 15r35bt3).
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
fn is_bound_library_property(property: &PropertySymbol<'_>) -> bool {
    matches!(
        property.owner,
        Owner::Package {
            facade: Some(_),
            ..
        }
    ) && matches!(property.origin, kt_front::symbols::Origin::Kotlin)
        && property.receiver.is_some()
        && !property.is_const
        && !property.is_static
        && !property.java_field
        && property.type_params.is_empty()
        && code::descriptor(&property.ty).is_ok()
        && property
            .receiver
            .as_ref()
            .is_some_and(|receiver| code::descriptor(receiver).is_ok())
}

/// Whether a reference to an extension property of a source file bound to a receiver (`user::upper`) is
/// a class of its own that takes the receiver, as a bound member reference is. Its `get` reads the
/// `receiver` field and calls the facade's static getter.
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
fn is_bound_extension_property(property: &PropertySymbol<'_>) -> bool {
    is_plain_file_property(property) && property.receiver.is_some()
}

/// Whether a reference to a `var` is a mutable one whose class this lowering writes: a public source
/// property whose setter is the plain `setX` with no visibility of its own and no `@JvmName`.
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
/// (`mutable = expression.setterFunction != null`).
fn is_settable(property: &PropertySymbol<'_>) -> bool {
    matches!(property.origin, kt_front::symbols::Origin::Source { .. })
        && property.visibility == kt_front::symbols::Visibility::Public
        && property.declaration.is_none_or(|declaration| {
            declaration
                .setter
                .as_ref()
                .is_none_or(|setter| setter.modifiers.keywords.is_empty())
        })
        && property.setter_jvm.as_ref().is_none_or(|(name, _)| {
            name.as_deref()
                .is_none_or(|name| name == code::setter_name(&property.name))
        })
}

/// Where a reference class is named and enclosed: the class it is named after, the part of its name
/// that the method gives (`pick` in `Outer$pick$1`, or `f$pick` for a local), and its enclosing method
/// (none where kotlinc encloses it by the class: a companion's initializer). The arguments of a
/// superclass call are named `Outer$1` and enclosed by `<init>`.
struct Naming {
    outer: String,
    name_part: String,
    method: Option<String>,
}

/// Numbers a bound property reference that is inlined as a lambda (`runIt(c::code)`): kotlinc gives it the
/// method's next reference number, and its inline marker is that number, though no class is written. The
/// marker counter of the method catches up to it.
/// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrInlineCodegen.kt:genValueAndPut
pub fn number_inlined_reference(code: &mut Code<'_>, facades: &Module<'_>) {
    let naming = naming(code);
    let number = facades.next_reference(&naming.outer, &naming.name_part);
    code.method_markers = code.method_markers.max(number - 1);
}

fn naming(code: &mut Code<'_>) -> Naming {
    let method = code.function_name.clone();
    // A reference that initializes a local is named after the local, and numbered among the
    // references of that name.
    let name_part = match code.reference_local.take() {
        Some(local) => format!("{method}${local}"),
        None => method.clone(),
    };
    match code.reference_scope.clone() {
        Some(scope) => Naming {
            outer: scope,
            name_part,
            method: None,
        },
        None if code.reference_unnamed => Naming {
            outer: code.owner.clone(),
            name_part: String::new(),
            method: Some("<init>".to_owned()),
        },
        None => Naming {
            outer: code.owner.clone(),
            name_part,
            method: Some(code.enclosing_method.clone().unwrap_or(method)),
        },
    }
}

/// The name kotlinc invents for a local class that `kt_front` numbered in a lambda's body, a local's
/// initializer or a delegate (`MainKt$f$g$1$1`, `MainKt$X$2`): the scope, the names of the path, then
/// the number, with its enclosing method (`None` for the class alone). Other classes are named by the
/// method's own counters.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:NameBuilder.build
pub(crate) fn invented_name(
    code: &Code<'_>,
    number: u32,
    path: &str,
) -> Option<(String, Option<(String, String)>)> {
    if number == 0
        || !code.frames.is_empty()
        || code.reference_unnamed
        // An object's delegate is named after its property, even in the object's `<clinit>`.
        || (code.reference_scope.is_some() && code.class_scope.is_none())
        || (path.is_empty()
            && !code.is_lambda
            && code.class_scope.is_none()
            && !code.owner.contains('$'))
    {
        return None;
    }
    let scope = code
        .class_scope
        .clone()
        .unwrap_or_else(|| code.function_name.clone());
    let owner = code.naming_owner.as_ref().unwrap_or(&code.owner);
    let name = if path.is_empty() {
        format!("{owner}${scope}${number}")
    } else {
        format!("{owner}${scope}${path}${number}")
    };
    let enclosing = match &code.scope_enclosing {
        Some(enclosing) => enclosing.clone(),
        None => Some((
            code.enclosing_method
                .clone()
                .unwrap_or_else(|| code.function_name.clone()),
            code.function_descriptor.clone(),
        )),
    };
    Some((name, enclosing))
}

/// A class in a lambda's body is sorted among the `InnerClasses` of its owner by the lambda's method
/// (`MainKt.f$lambda$0`), which is its parent once lambdas are methods, though its `EnclosingMethod`
/// is the function around the lambda.
fn record_lambda_outer(code: &Code<'_>, facades: &Module<'_>, name: &str) {
    if code.is_lambda && code.frames.is_empty() {
        facades.record_outer(
            name.to_owned(),
            code.owner.clone(),
            Some(code.function_name.clone()),
        );
    }
}

fn class_name(outer: &str, name_part: &str, number: u32) -> String {
    if name_part.is_empty() {
        format!("{outer}${number}")
    } else {
        format!("{outer}${name_part}${number}")
    }
}

/// The class of the reference with this ordinal in the body of the inline function that is being
/// expanded, which the owner's compile named: the value is its `INSTANCE`, as the owner's class is.
fn inline_instance(code: &mut Code<'_>, facades: &Module<'_>, ordinal: u32) -> Option<String> {
    if code.frames.is_empty() {
        return None;
    }
    let name = facades.inline_reference(&code.callee_owner, &code.callee, ordinal)?;
    code.insn(Insn::Field(
        op::GETSTATIC,
        name.clone(),
        "INSTANCE".to_owned(),
        format!("L{name};"),
    ));
    Some(format!("L{name};"))
}

/// Records the class of a reference in the body of a public inline function, which its call sites use.
fn record_inline_instance(code: &Code<'_>, facades: &Module<'_>, ordinal: u32, name: &str) {
    if code.frames.is_empty() && code.public_inline {
        facades.record_inline_reference(&code.owner, &code.function_name, ordinal, name);
    }
}
/// The value of an unbound reference to a member property (`TraceId::value`), a top-level property
/// (`::greeting`) or an extension property (`User::upper`): an instance of a synthetic class that
/// extends `PropertyReference1Impl` (a member or an extension) or `PropertyReference0Impl` (a top-level
/// property). Its constructor gives the owner, the name and the getter, and its `get` calls the getter;
/// it is named and enclosed as a function reference is.
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
pub fn property_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &Rc<kt_front::symbols::PropertySymbol<'a>>,
    line: u32,
) -> Result<String, String> {
    property_value(code, facades, property, line, None)
}

/// The value of a reference to a member property bound to a receiver (`user::name`): an instance of a
/// synthetic class that extends `PropertyReference0Impl`, whose constructor takes the receiver first and
/// passes it on. The receiver is kept in the `receiver` field, which the `get` reads. The class has no
/// `INSTANCE`: the reference is made where it is written.
/// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
pub fn bound_property_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &Rc<kt_front::symbols::PropertySymbol<'a>>,
    receiver: &kt_front::fir::Expr<'a>,
    line: u32,
) -> Result<String, String> {
    property_value(code, facades, property, line, Some(receiver))
}

fn property_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    property: &Rc<kt_front::symbols::PropertySymbol<'a>>,
    line: u32,
    bound: Option<&kt_front::fir::Expr<'a>>,
) -> Result<String, String> {
    // A member's owner is its class. A top-level property's owner is the facade of its file, which
    // holds the static getter (`MainKt.getGreeting()`).
    let builtin = matches!(property.origin, kt_front::symbols::Origin::Builtin);
    let (owner, owner_id) = match &property.owner {
        Owner::Class(owner_id) => {
            let owner = if builtin {
                code::jvm_name(&owner_id.internal_name())
            } else {
                owner_id.internal_name()
            };
            (owner, Some(owner_id.clone()))
        }
        Owner::Package {
            facade: library_facade,
            ..
        } => match &property.origin {
            kt_front::symbols::Origin::Source { file } => {
                (facades.facade_of(*file).to_owned(), None)
            }
            // A library extension property is read through its facade's static getter (`CharCodeKt`).
            kt_front::symbols::Origin::Kotlin if library_facade.is_some() => {
                (library_facade.clone().unwrap_or_default(), None)
            }
            _ => {
                return Err(format!(
                    "{}: a reference to a property of a library file is not lowered yet",
                    property.name
                ));
            }
        },
        Owner::Local(_) => {
            return Err(format!(
                "{}: a reference to a property of a local is not lowered yet",
                property.name
            ));
        }
    };
    // A member is read with one parameter (its receiver) unless it is bound; a top-level property
    // without a receiver is read with none, and an extension takes its receiver as the parameter.
    let arity_one = bound.is_none() && (owner_id.is_some() || property.receiver.is_some());
    // A `var` with a private setter has no `set`: its class is the read-only one.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor (`mutable = expression.setterFunction != null`)
    let mutable = property.is_var && !code::private_setter(property);
    // A top-level `var` is written through its static setter; a bound or an extension `var` is not yet.
    if property.is_var
        && (bound.is_some()
            || property.receiver.is_some()
            || (owner_id.is_none() && property.visibility != kt_front::symbols::Visibility::Public))
    {
        return Err(format!(
            "{}: a reference to a `var` of a file or bound to a receiver is not lowered yet",
            property.name
        ));
    }
    let reflect = std::mem::take(&mut code.reference_reflect);
    let ordinal = std::mem::take(&mut code.reference_ordinal);
    code.reference_ordinal = ordinal + 1;
    if bound.is_none()
        && let Some(instance) = inline_instance(code, facades, ordinal)
    {
        return Ok(instance);
    }
    let descriptor = code::descriptor(&property.ty)?;
    let getter = if builtin {
        property.name.clone()
    } else {
        code::getter_name(&property.name)
    };
    let receiver_descriptor = match &property.receiver {
        Some(ty) => Some(code::descriptor(ty)?),
        None => None,
    };
    let getter_descriptor = match &receiver_descriptor {
        Some(receiver) => format!("({receiver}){descriptor}"),
        None => format!("(){descriptor}"),
    };
    let plain_scope = !code.is_lambda
        && code.reference_local.is_none()
        && code.reference_scope.is_none()
        && !code.reference_unnamed
        && code.frames.is_empty();
    let invented = invented_name(
        code,
        code.reference_number.unwrap_or(0),
        &code.reference_path.clone(),
    );
    let naming = naming(code);
    let outer = naming.outer.clone();
    let (name, enclosing) = match invented {
        Some((name, enclosing)) => (name, enclosing),
        None => {
            let number = if let Some(pre) = code.reference_number
                && plain_scope
            {
                facades.reserve_reference(&outer, &naming.name_part, pre);
                pre
            } else {
                facades.next_reference(&outer, &naming.name_part)
            };
            // A reference of the method takes a number of its unnamed markers too: the next inline marker
            // follows it (`C27Kt$main$4` for `Int::plus`, then `$i$a$-sortedByDescending-C27Kt$main$5`).
            // Derived from kotlinc output: probe `c27` (sweep).
            if naming.name_part == code.function_name {
                code.method_markers = code.method_markers.max(number);
            }
            (
                class_name(&outer, &naming.name_part, number),
                naming
                    .method
                    .clone()
                    .map(|method| (method, code.function_descriptor.clone())),
            )
        }
    };
    record_inline_instance(code, facades, ordinal, &name);

    // A `var` is a `KMutableProperty1`: its class extends `MutablePropertyReference1Impl` and also
    // overrides `set`. Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:createKPropertySubclass
    // The superclass is chosen by the count of unbound receivers (`PropertyReference0Impl` when none).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
    let super_name = match (arity_one, mutable) {
        (true, true) => MUTABLE_PROPERTY_SUPER,
        (true, false) => PROPERTY_SUPER,
        (false, true) => MUTABLE_PROPERTY0_SUPER,
        (false, false) => PROPERTY0_SUPER,
    };
    // The constructor of a bound reference takes the receiver first, named `receiver`.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:addConstructor
    let bound_constructor = bound.is_some();
    let constructor_descriptor = if bound_constructor {
        format!("({OBJECT})V")
    } else {
        "()V".to_owned()
    };
    let super_descriptor = if bound_constructor {
        format!("({OBJECT}Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V")
    } else {
        "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V".to_owned()
    };
    let mut init = Code::default();
    let start = init.new_label();
    init.mark(start);
    init.this_local(&name, start);
    init.insn(Insn::Var(op::ALOAD, 0));
    if bound_constructor {
        let receiver = init.anonymous_parameter("receiver", OBJECT, start);
        init.insn(Insn::Var(op::ALOAD, i32::from(receiver)));
    }
    init.insn(Insn::Ldc(Constant::Class(owner.clone())));
    init.insn(Insn::Ldc(Constant::String(property.name.clone())));
    init.insn(Insn::Ldc(Constant::String(format!(
        "{getter}{getter_descriptor}"
    ))));
    // The flags: 1 for a property of a file, 0 for a member.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:fillReflectedPropertyArguments
    init.push_int(i32::from(owner_id.is_none()));
    init.insn(Insn::Method(
        op::INVOKESPECIAL,
        super_name.to_owned(),
        "<init>".to_owned(),
        super_descriptor,
        false,
    ));
    init.op(op::RETURN);
    let end = init.new_label();
    init.mark(end);
    let public = if code.public_inline {
        op::ACC_PUBLIC
    } else {
        0
    };
    let constructor = method(
        public,
        "<init>",
        constructor_descriptor,
        init,
        end,
        Vec::new(),
        Vec::new(),
    );

    let mut get = Code::default();
    let start = get.new_label();
    get.mark(start);
    get.this_local(&name, start);
    let receiver = arity_one.then(|| get.anonymous_parameter("receiver0", OBJECT, start));
    get.line(line);
    // The underlying property of a value class is read from a boxed value with `unbox-impl`.
    let underlying = property.constructor_parameter.is_some()
        && owner_id
            .as_ref()
            .and_then(code::value_class_underlying)
            .is_some_and(|u| u == descriptor);
    match (owner_id.is_some(), receiver) {
        // A member is read through its getter on the receiver (`this.receiver`, when bound).
        (true, slot) => {
            match slot {
                Some(slot) => get.insn(Insn::Var(op::ALOAD, i32::from(slot))),
                None => {
                    get.insn(Insn::Var(op::ALOAD, 0));
                    get.insn(Insn::Field(
                        op::GETFIELD,
                        name.clone(),
                        "receiver".to_owned(),
                        OBJECT.to_owned(),
                    ));
                }
            }
            get.insn(Insn::Type(op::CHECKCAST, owner.clone()));
            get.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                owner.clone(),
                if underlying {
                    "unbox-impl".to_owned()
                } else {
                    getter.clone()
                },
                getter_descriptor.clone(),
                false,
            ));
        }
        // A top-level extension is read through its static getter, which takes the receiver checked to
        // its class.
        (false, Some(slot)) => {
            let receiver_class = receiver_descriptor
                .as_deref()
                .and_then(|d| d.strip_prefix('L'))
                .and_then(|d| d.strip_suffix(';'))
                .ok_or_else(|| {
                    format!(
                        "{}: a receiver that is not a class is not lowered yet",
                        property.name
                    )
                })?
                .to_owned();
            get.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            get.insn(Insn::Type(op::CHECKCAST, receiver_class));
            get.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.clone(),
                getter.clone(),
                getter_descriptor.clone(),
                false,
            ));
        }
        // A bound extension (`user::upper`) reads its receiver field, checked to its class, and calls
        // the facade's static getter.
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
        (false, None) if receiver_descriptor.is_some() => {
            let receiver = receiver_descriptor.as_deref().unwrap_or(OBJECT);
            get.insn(Insn::Var(op::ALOAD, 0));
            get.insn(Insn::Field(
                op::GETFIELD,
                name.clone(),
                "receiver".to_owned(),
                OBJECT.to_owned(),
            ));
            if is_reference(receiver) {
                let receiver_class = receiver
                    .strip_prefix('L')
                    .and_then(|d| d.strip_suffix(';'))
                    .ok_or_else(|| {
                        format!(
                            "{}: a receiver that is not a class is not lowered yet",
                            property.name
                        )
                    })?
                    .to_owned();
                get.insn(Insn::Type(op::CHECKCAST, receiver_class));
            } else {
                // A primitive receiver is unboxed from the `Object` field (`checkcast Character`,
                // `charValue`), as kotlinc reads it.
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
                crate::lambda::unbox_result(&mut get, receiver)?;
            }
            // `Char.code` is `@InlineOnly` and intrinsic: a `Char` is an `int`, so kotlinc expands the getter
            // to no call (`code::expression` does the same for a direct `c.code`).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
            if !(receiver == "C" && property.name == "code") {
                get.insn(Insn::Method(
                    op::INVOKESTATIC,
                    owner.clone(),
                    getter.clone(),
                    getter_descriptor.clone(),
                    false,
                ));
            }
        }
        // A private top-level property is read through the facade's static accessor, which the facade
        // holds (`MainKt.access$getSecret$p()`).
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
        (false, None) if property.visibility == kt_front::symbols::Visibility::Private => {
            facades.request_member_at(
                &owner,
                crate::access::Synthetic::StaticField {
                    field: property.name.clone(),
                    descriptor: descriptor.clone(),
                },
                line,
                code.static_initializer,
            );
            get.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.clone(),
                crate::access::field_accessor(&property.name),
                format!("(){descriptor}"),
                false,
            ));
        }
        // A top-level property is read through its static getter.
        (false, None) => get.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            getter.clone(),
            getter_descriptor.clone(),
            false,
        )),
    }
    let returned = if is_reference(&descriptor) {
        OBJECT.to_owned()
    } else {
        crate::lambda::box_value(&mut get, &descriptor)
    };
    get.return_value(&returned);
    let end = get.new_label();
    get.mark(end);
    let get_method = method(
        op::ACC_PUBLIC,
        "get",
        if arity_one {
            format!("({OBJECT}){OBJECT}")
        } else {
            format!("(){OBJECT}")
        },
        get,
        end,
        Vec::new(),
        Vec::new(),
    );

    // The `set` of a `var`: the receiver cast to its class, the value unboxed to the property's type,
    // and the setter called, at the reference's line.
    let set_method = if mutable && owner_id.is_none() {
        // A top-level `var`: the value is unboxed and passed to the facade's static setter.
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:createKPropertySubclass
        let mut set = Code::default();
        let start = set.new_label();
        set.mark(start);
        set.this_local(&name, start);
        let value = set.anonymous_parameter("value", OBJECT, start);
        set.line(line);
        set.insn(Insn::Var(op::ALOAD, i32::from(value)));
        crate::lambda::unbox_result(&mut set, &descriptor)?;
        set.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.clone(),
            code::setter_name(&property.name),
            format!("({descriptor})V"),
            false,
        ));
        set.op(op::RETURN);
        let end = set.new_label();
        set.mark(end);
        Some(method(
            op::ACC_PUBLIC,
            "set",
            format!("({OBJECT})V"),
            set,
            end,
            Vec::new(),
            Vec::new(),
        ))
    } else if mutable {
        let mut set = Code::default();
        let start = set.new_label();
        set.mark(start);
        set.this_local(&name, start);
        let receiver = set.anonymous_parameter("receiver0", OBJECT, start);
        let value = set.anonymous_parameter("value", OBJECT, start);
        set.line(line);
        set.insn(Insn::Var(op::ALOAD, i32::from(receiver)));
        set.insn(Insn::Type(op::CHECKCAST, owner.clone()));
        set.insn(Insn::Var(op::ALOAD, i32::from(value)));
        crate::lambda::unbox_result(&mut set, &descriptor)?;
        set.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            owner.clone(),
            code::setter_name(&property.name),
            format!("({descriptor})V"),
            false,
        ));
        set.op(op::RETURN);
        let end = set.new_label();
        set.mark(end);
        Some(method(
            op::ACC_PUBLIC,
            "set",
            format!("({OBJECT}{OBJECT})V"),
            set,
            end,
            Vec::new(),
            Vec::new(),
        ))
    } else {
        None
    };

    let mut clinit = Code::default();
    let start = clinit.new_label();
    clinit.mark(start);
    clinit.insn(Insn::Type(op::NEW, name.clone()));
    clinit.op(op::DUP);
    clinit.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    clinit.insn(Insn::Field(
        op::PUTSTATIC,
        name.clone(),
        "INSTANCE".to_owned(),
        format!("L{name};"),
    ));
    clinit.op(op::RETURN);
    let end = clinit.new_label();
    clinit.mark(end);
    let initializer = method(
        op::ACC_STATIC,
        "<clinit>",
        "()V".to_owned(),
        clinit,
        end,
        Vec::new(),
        Vec::new(),
    );

    // A reference in a public inline body has the source map of its file, as a copy does.
    let source = code.public_inline.then(|| {
        let file = facades.file_name(code.file);
        let lines = facades.line_count(code.file);
        format!("SMAP\n{file}\nKotlin\n*S Kotlin\n*F\n+ 1 {file}\n{name}\n*L\n1#1,{lines}:1\n*E\n")
    });
    let class = ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: CLASS_ACCESS | public,
        name: name.clone(),
        signature: None,
        super_name: Some(super_name.to_owned()),
        interfaces: Vec::new(),
        source_file: source.as_ref().map(|_| facades.file_name(code.file)),
        source_debug: source.clone(),
        outer: Some((code.owner.clone(), enclosing)),
        copy_order: false,
        header_outer: None,
        inner_classes: vec![InnerClassNode {
            name: name.clone(),
            outer: None,
            inner: None,
            access: INNER_ACCESS | public,
        }],
        visible_annotations: vec![synthetic_metadata(if source.is_some() {
            ENUM_VALUE_OF_EXTRA_FLAGS
        } else {
            SYNTHETIC_EXTRA_FLAGS
        })],
        invisible_annotations: source
            .map(|text| {
                vec![AnnotationNode {
                    descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
                    values: vec![(
                        "value".to_owned(),
                        AnnotationValue::Array(vec![AnnotationValue::String(text)]),
                    )],
                }]
            })
            .unwrap_or_default(),
        // A bound reference has no singleton: its class is not given an `INSTANCE` or an initializer.
        fields: if bound_constructor {
            Vec::new()
        } else {
            vec![FieldNode {
                access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                name: "INSTANCE".to_owned(),
                descriptor: format!("L{name};"),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            }]
        },
        methods: [
            Some(constructor),
            Some(get_method),
            set_method,
            (!bound_constructor).then_some(initializer),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    facades.add_synthetic(class);
    record_lambda_outer(code, facades, &name);
    match bound {
        None => code.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        )),
        Some(receiver) => {
            code.insn(Insn::Type(op::NEW, name.clone()));
            code.op(op::DUP);
            let pushed = code::expression(code, facades, receiver)?;
            if !is_reference(&pushed) {
                // A primitive receiver is boxed, as the constructor takes an `Object` (`Character.valueOf`).
                crate::lambda::box_value(code, &pushed);
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                name.clone(),
                "<init>".to_owned(),
                format!("({OBJECT})V"),
                false,
            ));
        }
    }
    // A reference that initializes a local without a declared type is typed `KProperty1` (or
    // `KMutableProperty1`) there, and is cast to it. Derived from kotlinc output (fixture
    // `propref15r19c`: `val f = User::name` is `checkcast kotlin/reflect/KProperty1`).
    if reflect {
        let interface = match (arity_one, mutable) {
            (true, true) => "kotlin/reflect/KMutableProperty1",
            (true, false) => "kotlin/reflect/KProperty1",
            (false, true) => "kotlin/reflect/KMutableProperty0",
            (false, false) => "kotlin/reflect/KProperty0",
        };
        code.insn(Insn::Type(op::CHECKCAST, interface.to_owned()));
        return Ok(format!("L{interface};"));
    }
    Ok(format!("L{name};"))
}

/// The value of a reference to a member function bound to a receiver (`companion::f`, `Tag::of` with
/// the companion object): an instance of the synthetic class, which takes the receiver in its
/// constructor and keeps it in the `receiver` field of `FunctionReferenceImpl`.
pub fn bound_reference_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    ty: &Type,
    receiver: &kt_front::fir::Expr<'a>,
    line: u32,
) -> Result<String, String> {
    reference_value(code, facades, function, ty, line, Some(receiver))
}

/// The value of a reference to a constructor (`::TraceId`): an instance of a synthetic class whose
/// `invoke` makes the object with the constructor.
pub fn constructor_reference_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    constructor: &Rc<FunctionSymbol<'a>>,
    ty: &Type,
    line: u32,
) -> Result<String, String> {
    reference_value_of(code, facades, constructor, ty, line, None, true)
}

/// The value of a reference to a constructor of an inner class bound to its outer instance
/// (`Outer(2)::In`): the synthetic class keeps the outer instance in its `receiver` field.
pub fn bound_constructor_reference_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    constructor: &Rc<FunctionSymbol<'a>>,
    ty: &Type,
    receiver: &kt_front::fir::Expr<'a>,
    line: u32,
) -> Result<String, String> {
    reference_value_of(code, facades, constructor, ty, line, Some(receiver), true)
}

fn reference_value<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    ty: &Type,
    line: u32,
    bound: Option<&kt_front::fir::Expr<'a>>,
) -> Result<String, String> {
    reference_value_of(code, facades, function, ty, line, bound, false)
}

#[allow(clippy::too_many_arguments)]
fn reference_value_of<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &Rc<FunctionSymbol<'a>>,
    ty_in: &Type,
    line: u32,
    bound: Option<&kt_front::fir::Expr<'a>>,
    constructor: bool,
) -> Result<String, String> {
    // A local function is called through its file facade's `access$` method, with its captured values
    // in the reference's fields (row 15u21a3a).
    let local = if bound.is_none() && !constructor {
        local_reference(code, facades, function)?
    } else {
        None
    };
    // An `enumValueOf` reference in an inlined body is a copy of its class, typed with the reified
    // type arguments of the call, and named after the caller (`MainKt$main$$inlined$pick$1`).
    let copy = is_enum_value_of(function) && !code.frames.is_empty();
    let ordinal = std::mem::take(&mut code.reference_ordinal);
    code.reference_ordinal = ordinal + 1;
    if bound.is_none()
        && !copy
        && let Some(instance) = inline_instance(code, facades, ordinal)
    {
        return Ok(instance);
    }
    let reified_ty = copy.then(|| code::substitute_reified(ty_in, &code.reified));
    let ty = reified_ty.as_ref().unwrap_or(ty_in);
    // A top-level function of the module is called as a static method of its facade, and so is a
    // function of a library: its class's `invoke` is the lambda's call.
    let library = is_library_reference(function) && bound.is_none() && !constructor;
    let primitive_member = is_builtin_member_reference(function) && bound.is_none() && !constructor;
    let body_lambda = if library || primitive_member {
        Some(crate::library::reference_lambda(
            function, false, None, ty, line,
        )?)
    } else {
        None
    };
    let is_static = (is_static_reference(function) || library || local.is_some())
        && bound.is_none()
        && !constructor;
    // A bound extension of a top-level function (`s::startsWith`) is called as a static method of its
    // facade with the bound value as its receiver, so it has no declaring class.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt:FunctionReferenceBuilder.superClass
    let bound_extension = bound.is_some()
        && !constructor
        && matches!(function.owner, Owner::Package { .. })
        && function.receiver.is_some();
    let facade = match (
        &function.owner,
        &function.origin,
        is_static || bound_extension,
    ) {
        _ if local.is_some() => local.as_ref().map(|(owner, _, _)| owner.clone()),
        (
            Owner::Package {
                facade: Some(facade),
                ..
            },
            _,
            true,
        ) if library || bound_extension => Some(facade.clone()),
        (_, kt_front::symbols::Origin::Source { file }, true) => Some(
            facades
                .get(*file)
                .ok_or_else(|| format!("{}: the file of the function is unknown", function.name))?
                .clone(),
        ),
        _ => None,
    };
    let declaring = match &function.owner {
        Owner::Class(declaring) => Some(declaring),
        _ if is_static || bound_extension => None,
        _ => {
            return Err(format!(
                "{}: a reference to a function that is not a member of a class is not lowered yet",
                function.name
            ));
        }
    };
    // A `@JvmStatic` member of a companion is called on the companion, as a bound reference does.
    // A bound extension takes the defaults of its parameters through `$default`, as a member does, so it is
    // not `is_library_reference` (which refuses a default), but its receiver and parameters are references.
    let bound_extension_ok = bound_extension
        && function.receiver.as_ref().is_some()
        && function
            .params
            .iter()
            .all(|parameter| parameter.vararg_element.is_none());
    if (function.receiver.is_some() && !is_library_reference(function) && !bound_extension_ok)
        || (function.flags.jvm_static && bound.is_none())
    {
        return Err(format!(
            "{}: a reference to an extension or a static member is not lowered yet",
            function.name
        ));
    }
    let (params, result_type) = match ty {
        Type::Class { id, args, .. }
            if id.package == "kotlin.reflect" && id.relative.starts_with("KFunction") =>
        {
            let mut types = args
                .iter()
                .map(|argument| match argument {
                    TypeArg::Type(_, argument) => Ok(argument.clone()),
                    TypeArg::Star => {
                        Err("a star-projected reference type is not lowered yet".to_owned())
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            let returned = types
                .pop()
                .ok_or_else(|| "a function reference type has no result".to_owned())?;
            (types, returned)
        }
        other => function_types(other)?,
    };
    // The function type takes the receiver, then the first parameters, unless the reference is bound
    // to its receiver; the rest must have defaults.
    // An unbound inner constructor takes its outer instance as its first parameter, as an unbound member
    // does, so it passes one parameter fewer than the function type has (fixture `inner15u20h`).
    let inner_unbound = constructor
        && bound.is_none()
        && matches!(&function.owner, Owner::Class(id) if facades.is_inner(&id.internal_name()));
    let provided = if bound.is_some() || (constructor && !inner_unbound) || is_static {
        params.len()
    } else {
        params.len().saturating_sub(1)
    };
    let omitted = function.params.get(provided..).unwrap_or_default();
    if body_lambda.is_none()
        && ((params.is_empty() && bound.is_none())
            || provided > function.params.len()
            || omitted
                .iter()
                .any(|parameter| !parameter.has_default || parameter.vararg_element.is_some()))
    {
        return Err(format!(
            "{}: a reference with a different number of parameters is not lowered yet",
            function.name
        ));
    }
    let (owner, owner_interface) = match (&facade, declaring) {
        _ if is_enum_value_of(function) => (ENUM_VALUE_OF_OWNER.to_owned(), false),
        (Some(facade), _) => (facade.clone(), false),
        (None, Some(declaring)) => {
            // A bound reference to an inherited member (e.g. `provider::invoke` on
            // `CredentialsProvider : () -> T?`) targets the receiver's class, unless the member
            // is private to its declaring class.
            let target = match bound {
                // A constructor is made of its own class, whatever its bound receiver is.
                Some(receiver)
                    if !constructor
                        && function.visibility != kt_front::symbols::Visibility::Private =>
                {
                    match receiver.ty() {
                        Type::Class { id, .. } => id,
                        _ => declaring.clone(),
                    }
                }
                _ => declaring.clone(),
            };
            (
                code::jvm_name(&target.internal_name()),
                code::owner_is_interface(facades, &target),
            )
        }
        // Not reached from user input: the lowering builds a reference with a declaring class or a facade.
        (None, None) => unreachable!("a reference has a declaring class or a facade"),
    };
    // A local function's descriptor takes its captured values first.
    let member_descriptor = match &local {
        Some((_, _, descriptor)) => descriptor.clone(),
        None => code::function_descriptor(function)?,
    };
    // An inner class's constructor takes its outer instance first (`<init>(LOuter;I)V`), as the reference
    // names it. Derived from kotlinc output (fixture `bound15u20h`: `FunctionReferenceImpl.<init>` gets
    // `"<init>(LOuter;I)V"`).
    let member_descriptor = match &function.owner {
        Owner::Class(id) if constructor && facades.is_inner(&id.internal_name()) => {
            format!(
                "(L{};{}",
                code::outer_class_name(id)?,
                &member_descriptor[1..]
            )
        }
        _ => member_descriptor,
    };
    // A constructor's JVM descriptor returns `void`, whatever the type of the object it makes.
    let member_descriptor = if constructor {
        let close = member_descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        format!("{}V", &member_descriptor[..=close])
    } else {
        member_descriptor
    };
    let interface = format!("kotlin/jvm/functions/Function{}", params.len());
    // A reference that initializes a local is typed `kotlin/reflect/KFunction` there, as kotlinc
    // types it, and is not cast to its function interface.
    let reflect = std::mem::take(&mut code.reference_reflect);
    // `enumValueOf` is a reified built-in: its class needs the reification check, and its signatures
    // write the function type's result as the type parameter. A copy has the call's type instead.
    let enum_value = is_enum_value_of(function);
    let result_signature = if enum_value {
        Some(code::generic_type_signature(
            &result_type,
            &code.type_names,
        )?)
    } else {
        None
    };
    // A copy is in the source file of the inline function that holds the reference.
    let source_file = if copy { code.callee_file } else { code.file };
    let source = (enum_value || code.public_inline).then(|| {
        (
            facades.file_name(source_file),
            facades.line_count(source_file),
        )
    });
    // A reference whose type is still a type parameter of the function (a copy in an inline body that
    // has no call type) is reified by the function, as the reference class is.
    let reifies = enum_value && (!copy || matches!(result_type, Type::Param { .. }));
    let class_reifies = enum_value && !copy;
    if reifies {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "needClassReification".to_owned(),
            "()V".to_owned(),
            false,
        ));
    }
    let (root, root_owner, root_descriptor) = code.outermost_callee();
    let mut enclosing_descriptor = code.function_descriptor.clone();
    let (name, method) = if copy {
        let (prefix, enclosing) = code
            .initializer_copy
            .clone()
            .unwrap_or_else(|| (code.function_name.clone(), code.function_name.clone()));
        let name = facades.inlined_name(&code.owner, &prefix, &copy_root(code, &root));
        (name, Some(enclosing))
    } else {
        let plain_scope = !code.is_lambda
            && code.reference_local.is_none()
            && code.reference_scope.is_none()
            && !code.reference_unnamed
            && code.frames.is_empty();
        let invented = invented_name(
            code,
            code.reference_number.unwrap_or(0),
            &code.reference_path.clone(),
        );
        let naming = naming(code);
        let outer = naming.outer.clone();
        let (name, method) = match invented {
            Some((name, enclosing)) => {
                if let Some((_, descriptor)) = &enclosing {
                    enclosing_descriptor = descriptor.clone();
                }
                (name, Some(enclosing.map(|(method, _)| method)))
            }
            None => {
                let number = if let Some(pre) = code.reference_number
                    && plain_scope
                {
                    facades.reserve_reference(&outer, &naming.name_part, pre);
                    pre
                } else {
                    facades.next_reference(&outer, &naming.name_part)
                };
                // A reference of the method takes a number of its unnamed markers too (see above).
                if naming.name_part == code.function_name {
                    code.method_markers = code.method_markers.max(number);
                }
                (
                    class_name(&outer, &naming.name_part, number),
                    naming.method.map(Some),
                )
            }
        };
        if bound.is_none() {
            record_inline_instance(code, facades, ordinal, &name);
        }
        (name, method.flatten())
    };
    // A copy is named for the class of the inlined function's reference (`MainKt$pick$1`).
    let copy_of = copy.then(|| CopyOf {
        source: format!("{}${}$1", code.callee_owner, code.callee),
        header: (root_owner, root, root_descriptor),
        generic: matches!(result_type, Type::Param { .. }),
    });
    let class = reference_class(
        &ReferenceClass {
            constructor,
            bound: bound.is_some(),
            name: &name,
            owner: &owner,
            owner_interface,
            interface: &interface,
            superclass: if omitted.is_empty() {
                SUPER
            } else {
                ADAPTED_SUPER
            },
            function,
            provided,
            params: &params,
            result_type: &result_type,
            type_names: &code.type_names,
            member_descriptor: &member_descriptor,
            line,
            outer: &code.owner,
            method: method.as_deref(),
            copy_of,
            reifies: class_reifies,
            enclosing: &enclosing_descriptor,
            is_static,
            body: body_lambda.as_ref(),
            facade_owner: matches!(function.owner, Owner::Package { .. }) && !enum_value,
            result_signature,
            public_body: code.public_inline,
            source,
            local: local.as_ref().map(|(_, target, _)| target),
        },
        facades,
    )?;
    facades.add_synthetic(class);
    record_lambda_outer(code, facades, &name);
    match bound {
        None if local
            .as_ref()
            .is_none_or(|(_, target, _)| target.captured.is_empty()) =>
        {
            code.insn(Insn::Field(
                op::GETSTATIC,
                name.clone(),
                "INSTANCE".to_owned(),
                format!("L{name};"),
            ))
        }
        None => {
            // A reference to a local function with captured values is made with them, in the order of its
            // fields (`new AKt$memoFib$1; dup; aload_0; invokespecial`, derived from kotlinc output, probe `a`).
            let captured: Vec<kt_front::fir::LocalId> = local
                .as_ref()
                .map(|(_, target, _)| target.captured.iter().map(|field| field.id).collect())
                .unwrap_or_default();
            let descriptors: String = local
                .as_ref()
                .map(|(_, target, _)| {
                    target
                        .captured
                        .iter()
                        .map(|field| field.descriptor.as_str())
                        .collect()
                })
                .unwrap_or_default();
            code.insn(Insn::Type(op::NEW, name.clone()));
            code.op(op::DUP);
            for id in captured {
                code::load_capture(code, id)?;
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                name.clone(),
                "<init>".to_owned(),
                format!("({descriptors})V"),
                false,
            ));
        }
        Some(receiver) => {
            code.insn(Insn::Type(op::NEW, name.clone()));
            code.op(op::DUP);
            // The receiver of a bound reference is checked for `null`. A local is loaded, checked and
            // loaded again, as kotlinc does; another value is checked on a copy.
            let local = matches!(receiver, kt_front::fir::Expr::GetLocal { .. });
            let checked = matches!(receiver.ty(), Type::Flexible(..))
                || matches!(receiver.ty(), Type::Class { nullable: true, .. });
            let pushed = code::expression(code, facades, receiver)?;
            if !is_reference(&pushed) && pushed != "V" {
                // A primitive receiver is boxed, as the constructor takes an `Object` (`Integer.valueOf`).
                // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt:FunctionReferenceBuilder.build
                crate::lambda::box_value(code, &pushed);
            }
            if !checked {
                // A value of a Kotlin type that is not null is not checked.
            } else if local {
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
                code::expression(code, facades, receiver)?;
            } else if let Some(text) = code::platform_text(receiver) {
                code.op(op::DUP);
                code.insn(Insn::Ldc(Constant::String(text)));
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNullExpressionValue".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            } else {
                code.op(op::DUP);
                code.insn(Insn::Method(
                    op::INVOKESTATIC,
                    "kotlin/jvm/internal/Intrinsics".to_owned(),
                    "checkNotNull".to_owned(),
                    "(Ljava/lang/Object;)V".to_owned(),
                    false,
                ));
            }
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                name.clone(),
                "<init>".to_owned(),
                format!("({OBJECT})V"),
                false,
            ));
        }
    }
    if reflect {
        code.insn(Insn::Type(
            op::CHECKCAST,
            "kotlin/reflect/KFunction".to_owned(),
        ));
        return Ok("Lkotlin/reflect/KFunction;".to_owned());
    }
    // The singleton of an unbound reference is its own class, which implements the function type. A
    // reified `enumValueOf` reference is read as that type, as kotlinc casts it; a library reference is not.
    if enum_value {
        code.insn(Insn::Type(op::CHECKCAST, interface.clone()));
        return Ok(format!("L{interface};"));
    }
    if bound.is_none() {
        return Ok(format!("L{name};"));
    }
    code.insn(Insn::Type(op::CHECKCAST, interface.clone()));
    Ok(format!("L{interface};"))
}

/// Whether a descriptor is an object or an array, which is what a reference class can pass.
/// The result of the function type's `invoke` for a member's result: `Unit` for a unit, the wrapper of a
/// primitive, and the member's own type for a reference.
/// The type of a function type's parameter or result in its generic signature: a value class is its
/// class, any other type is its wrapper.
fn reference_type(ty: &Type) -> Result<String, String> {
    // A nullable value class is its class too (`Function1<Email, Email>` for `(Email?) -> Email?`; derived from kotlinc
    // output, fixture `fnbridge15u35g2bdb`).
    if let Type::Class { id, .. } = ty
        && code::value_class_underlying(id).is_some()
    {
        return Ok(format!("L{};", id.internal_name()));
    }
    Ok(boxed(&code::descriptor(ty)?))
}

fn invoked_result(member_return: &str) -> String {
    match member_return {
        "V" => "Lkotlin/Unit;".to_owned(),
        primitive if !is_reference(primitive) => crate::lambda::boxed(primitive),
        reference => reference.to_owned(),
    }
}

fn is_reference(descriptor: &str) -> bool {
    descriptor.starts_with('L') || descriptor.starts_with('[')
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

/// The boxed Java wrapper class and JVM primitive descriptor for a Kotlin primitive receiver class
/// (e.g. `kotlin/Int` -> `("java/lang/Integer", "I")`), for primitive callable references like `Int::toString`.
fn primitive_owner(owner: &str) -> Option<(&'static str, &'static str)> {
    match owner {
        "kotlin/Int" => Some(("java/lang/Integer", "I")),
        "kotlin/Long" => Some(("java/lang/Long", "J")),
        "kotlin/Boolean" => Some(("java/lang/Boolean", "Z")),
        "kotlin/Float" => Some(("java/lang/Float", "F")),
        "kotlin/Double" => Some(("java/lang/Double", "D")),
        "kotlin/Char" => Some(("java/lang/Character", "C")),
        "kotlin/Short" => Some(("java/lang/Short", "S")),
        "kotlin/Byte" => Some(("java/lang/Byte", "B")),
        _ => None,
    }
}

/// Whether a member of a primitive receiver has an intrinsic that a bound reference can call (row 15r35bt2):
/// the arithmetic operators of `Int`, `Long` and `Double`, `compareTo` of `Int` and `Long`, `toString`, and the
/// unary members of `Int` (`unaryPlus`, `unaryMinus`, `inv`, row 15u14a9b).
fn primitive_member_supported(name: &str, prim: &str, descriptor: &str) -> bool {
    match name {
        "inc" | "dec" | "unaryPlus" | "unaryMinus" | "inv" => prim == "I" && descriptor == "()I",
        "compareTo" => matches!((prim, descriptor), ("I", "(I)I") | ("J", "(J)I")),
        "toString" => descriptor == "()Ljava/lang/String;" && matches!(prim, "I" | "J" | "D"),
        _ => {
            descriptor == format!("({prim}){prim}") && primitive_member_opcode(name, prim).is_some()
        }
    }
}

/// Whether the member is a unary intrinsic of a primitive receiver (`Int::inc`, no parameter).
fn is_unary_primitive_member(function: &FunctionSymbol<'_>) -> bool {
    matches!(
        function.name.as_str(),
        "inc" | "dec" | "unaryPlus" | "unaryMinus" | "inv"
    )
}

/// The JVM operator of an arithmetic member of a primitive receiver (`Int.plus` is `iadd`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:binaryOp
fn primitive_member_opcode(name: &str, prim: &str) -> Option<i32> {
    Some(match (prim, name) {
        ("I", "plus") => op::IADD,
        ("I", "minus") => op::ISUB,
        ("I", "times") => op::IMUL,
        ("I", "div") => op::IDIV,
        ("I", "rem") => op::IREM,
        ("J", "plus") => op::LADD,
        ("J", "minus") => op::LSUB,
        ("J", "times") => op::LMUL,
        ("J", "div") => op::LDIV,
        ("J", "rem") => op::LREM,
        ("D", "plus") => op::DADD,
        ("D", "minus") => op::DSUB,
        ("D", "times") => op::DMUL,
        ("D", "div") => op::DDIV,
        ("D", "rem") => op::DREM,
        _ => return None,
    })
}

/// The body of `invoke` for a bound member of a primitive receiver, after the unboxed receiver and the
/// parameters are pushed: the intrinsic, not a call to `kotlin/Int` (which is not a runtime class).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt:FunctionReferenceBuilder.createInvokeMethod
fn primitive_member_operation(code: &mut Code<'_>, name: &str, prim: &str) {
    match name {
        // Derived from kotlinc output (`refunary15u14a9b`): `Int::unaryMinus` is `ineg`, `Int::inv` is `iconst_m1; ixor`,
        // `Int::unaryPlus` is no instruction (its `invoke` returns the parameter).
        "unaryMinus" => code.op(op::INEG),
        "inv" => {
            code.op(op::ICONST_M1);
            code.op(op::IXOR);
        }
        "unaryPlus" => {}
        "compareTo" => code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "compare".to_owned(),
            format!("({prim}{prim})I"),
            false,
        )),
        "toString" => code.insn(Insn::Method(
            op::INVOKESTATIC,
            "java/lang/String".to_owned(),
            "valueOf".to_owned(),
            format!("({prim})Ljava/lang/String;"),
            false,
        )),
        _ => {
            code.op(
                primitive_member_opcode(name, prim).expect("checked by primitive_member_supported")
            )
        }
    }
}

fn reference_class<'a>(
    class: &ReferenceClass<'_, 'a>,
    facades: &Module<'a>,
) -> Result<ClassNode, String> {
    let name = class.name;
    let function = class.function;
    // A bound extension of a top-level function: a static method of its facade, bound to the receiver.
    let bound_extension = class.bound
        && matches!(function.owner, Owner::Package { .. })
        && function.receiver.is_some();
    let jvm_name = if class.constructor {
        "<init>".to_owned()
    } else if let Some(local) = class.local {
        local.method.clone()
    } else {
        code::method_name(function)
    };
    // A member of a value class takes its receiver as the underlying value, in a static `-impl` method.
    let value_receiver = match &function.owner {
        Owner::Class(id)
            if !class.bound
                && !class.constructor
                && !class.is_static
                && class.body.is_none()
                && function.receiver.is_none() =>
        {
            code::value_class_underlying(id)
        }
        _ => None,
    };
    // A constructor of a value class is its static `constructor-impl`, which returns the underlying
    // value (`constructor-impl(Ljava/lang/String;)Ljava/lang/String;`), boxed by the bridge.
    let value_constructor = if class.constructor {
        match &function.owner {
            Owner::Class(id) => code::value_class_underlying(id),
            _ => None,
        }
    } else {
        None
    };
    let descriptor = match (&value_receiver, &value_constructor) {
        (Some(underlying), _) => format!("({underlying}{}", &class.member_descriptor[1..]),
        (None, Some(underlying)) => {
            let close = class
                .member_descriptor
                .rfind(')')
                .expect("a descriptor has a closing parenthesis");
            format!("{}{underlying}", &class.member_descriptor[..=close])
        }
        (None, None) => class.member_descriptor.to_owned(),
    };
    let descriptor = descriptor.as_str();
    // A bound member of a primitive receiver (`n::plus`): the reference's owner is the wrapper's `TYPE`, and
    // `invoke` is the member's intrinsic on the unboxed receiver field (row 15r35bt2).
    let bound_primitive = if class.bound
        && !class.constructor
        && !class.is_static
        && class.body.is_none()
        && function.receiver.is_none()
    {
        primitive_owner(class.owner)
    } else {
        None
    };
    if let Some((_, prim)) = bound_primitive
        && !primitive_member_supported(&jvm_name, prim, descriptor)
    {
        return Err(format!(
            "{}: a bound reference to a member `{jvm_name}` of a primitive receiver is not lowered yet (row 15r35bt2)",
            function.name
        ));
    }
    let member_return = if let Some(underlying) = &value_constructor {
        underlying.clone()
    } else if class.constructor {
        format!("L{};", class.owner)
    } else {
        descriptor[descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis")
            + 1..]
            .to_owned()
    };

    // A primitive member's body is its intrinsic, so the class names the wrapper's `TYPE` as its owner too.
    let primitive_receiver = if !class.bound
        && !class.constructor
        && !class.is_static
        && (class.body.is_none() || is_primitive_member_reference(function))
        && function.receiver.is_none()
    {
        primitive_owner(class.owner)
    } else {
        None
    };
    // The parameters of `invoke`: the receiver, then the parameters that the function type passes.
    // An unbound inner constructor takes its outer instance first, as `invoke(LOuter;I)` (fixture `inner15u20h`:
    // `aload_1; ldc "p0"; checkNotNullParameter`, then `new In; dup; aload_1; iload_2; invokespecial`).
    let inner_unbound = class.constructor
        && !class.bound
        && matches!(&function.owner, Owner::Class(id) if facades.is_inner(&id.internal_name()));
    let mut parameters = if class.bound || (class.constructor && !inner_unbound) || class.is_static
    {
        Vec::new()
    } else if inner_unbound {
        let Owner::Class(id) = &function.owner else {
            unreachable!("an inner constructor is a class member");
        };
        vec![(format!("L{};", code::outer_class_name(id)?), true)]
    } else if let Some(underlying) = &value_receiver {
        vec![(underlying.clone(), false)]
    } else if let Some((_, prim_desc)) = primitive_receiver {
        vec![(prim_desc.to_owned(), false)]
    } else {
        vec![(format!("L{};", class.owner), true)]
    };
    let mut unboxed: Vec<Option<String>> = parameters
        .iter()
        .enumerate()
        .map(|(index, _)| (index == 0 && value_receiver.is_some()).then(|| class.owner.to_owned()))
        .collect();
    let skipped =
        usize::from(inner_unbound || (!class.bound && !class.constructor && !class.is_static));
    // A body's parameters are the function type's, the receiver among them.
    if let Some(lambda) = class.body {
        let (types, _) = function_types(&lambda.ty)?;
        parameters.clear();
        for ty in &types {
            let descriptor = code::descriptor(ty)?;
            // A primitive parameter of a Java static (`Integer::sum`) is passed as it is, not null-checked.
            parameters.push((
                descriptor.clone(),
                is_reference(&descriptor)
                    && matches!(
                        ty,
                        Type::Class {
                            nullable: false,
                            ..
                        }
                    ),
            ));
        }
    }
    for (value, ty) in function
        .params
        .iter()
        .zip(class.params.iter().skip(skipped))
        .take(if class.body.is_some() {
            0
        } else {
            class.provided
        })
    {
        let value_descriptor = code::parameter_descriptor(value)?;
        // A primitive parameter is not null-checked.
        let non_null = !code::is_nullable(ty) && is_reference(&value_descriptor);
        parameters.push((value_descriptor, non_null));
        // A value class parameter of the function type is passed to the mangled `invoke` as its underlying value, so the
        // bridge casts the erased argument to the class and unboxes it (`checkcast Qty; unbox-impl`, as kotlinc writes
        // it; derived from kotlinc output, probe `gt_qty`).
        unboxed.resize(parameters.len() - 1, None);
        unboxed.push(match ty {
            Type::Class {
                id,
                nullable: false,
                ..
            } if code::value_class_underlying(id).is_some() => Some(id.internal_name()),
            // A nullable value class over a reference is unboxed null-safely by the bridge (row 15u35g2bdb, same as the
            // lambda path, row 15u35g2bd; derived from kotlinc output: `checkcast Email; dup; ifnull; unbox-impl`).
            Type::Class {
                id, nullable: true, ..
            } if code::value_class_underlying(id).is_some_and(|d| d.starts_with('L')) => {
                Some(format!("?{}", id.internal_name()))
            }
            _ => None,
        });
    }
    // The function type's result is an object: a unit member's result is `Unit`, and a primitive's is
    // its wrapper.
    // A value class result is the underlying value in the mangled `invoke`, and the bridge boxes it.
    let raw_type = if value_constructor.is_some() {
        class.result_type
    } else {
        &class.function.return_type
    };
    let raw_result = value_constructor.is_some()
        || (member_return != "V" && code::is_value_class_type(&class.function.return_type));
    // A nullable value class over a reference result is boxed null-safely by the bridge (row 15u35g2bdb; derived from
    // kotlinc output, fixture `fnbridge15u35g2bdb`: `dup; ifnull; box-impl; goto; pop; aconst_null`).
    let nullable_reference_result = member_return != "V"
        && matches!(&class.function.return_type, Type::Class { id, nullable: true, .. }
            if code::value_class_underlying(id).is_some_and(|d| d.starts_with('L')));
    // When the member's erased return is `Object` (e.g. `CredentialsProvider<Credentials>::invoke`),
    // and the function type expects a concrete reference class (`Credentials`), `invoke` returns
    // that class with a `checkcast`, and the generic `Object invoke(...)` is a bridge to it.
    let specialized_return = if !raw_result
        && member_return == OBJECT
        && class.result_signature.is_none()
        && code::scoped_type_parameter(class.result_type, class.type_names).is_none()
    {
        code::descriptor(class.result_type)
            .ok()
            .filter(|desc| desc.starts_with('L') && desc.ends_with(';') && desc != OBJECT)
    } else {
        None
    };
    let invoked_return = if raw_result {
        member_return.clone()
    } else if let Some(specialized) = &specialized_return {
        specialized.clone()
    // A library function with a primitive parameter (`println(Int)`) is a class whose `invoke` returns `void`, as its
    // bridge returns `Unit.INSTANCE` (derived from kotlinc output, probe `p2`: `invoke(I)V`).
    } else if member_return == "V"
        && (class.body.is_none() || parameters.iter().any(|(d, _)| !is_reference(d)))
    {
        "V".to_owned()
    } else {
        invoked_result(&member_return)
    };
    let invoke_descriptor = invoke_descriptor_of(&parameters, &invoked_return);
    let erased = format!("({}){OBJECT}", OBJECT.repeat(parameters.len()));

    let mut arguments = Vec::new();
    let mut invoke_param_sigs = Vec::new();
    let mut invoke_needs_signature = false;
    for (index, ty) in class.params.iter().enumerate() {
        // A type parameter in scope is written as `T<name>;`, and a generic parameter in its generic form
        // with declaration-site wildcards (`List<+RouteMatcher<...>>`).
        let is_param_generic = matches!(ty, Type::Class { args, .. } if !args.is_empty());
        let arg = if let Some(param_name) = code::scoped_type_parameter(ty, class.type_names) {
            invoke_needs_signature = true;
            format!("T{param_name};")
        } else if is_param_generic {
            invoke_needs_signature = true;
            code::parameter_generic_descriptor(ty, class.type_names, facades)?
        } else {
            reference_type(ty)?
        };
        if let Some((param_desc, _)) = parameters.get(index) {
            if code::scoped_type_parameter(ty, class.type_names).is_some() || is_param_generic {
                invoke_param_sigs.push(arg.clone());
            } else {
                invoke_param_sigs.push(param_desc.clone());
            }
        }
        arguments.push(arg);
    }
    let is_result_generic =
        matches!(class.result_type, Type::Class { args, .. } if !args.is_empty());
    let result_arg = match &class.result_signature {
        Some(signature) => signature.clone(),
        None if code::scoped_type_parameter(class.result_type, class.type_names).is_some() => {
            invoke_needs_signature = true;
            format!(
                "T{};",
                code::scoped_type_parameter(class.result_type, class.type_names)
                    .expect("checked above")
            )
        }
        None if is_result_generic => {
            invoke_needs_signature = true;
            code::supertype_argument_generic(class.result_type, class.type_names, facades)?
        }
        None if raw_result || nullable_reference_result => reference_type(raw_type)?,
        None if invoked_return == "V" => "Lkotlin/Unit;".to_owned(),
        None => invoked_return.clone(),
    };
    let invoke_result_sig = if let Some(param_name) =
        code::scoped_type_parameter(class.result_type, class.type_names)
    {
        format!("T{param_name};")
    } else if is_result_generic {
        code::generic_descriptor(class.result_type, class.type_names)?
    } else {
        invoked_return.clone()
    };
    arguments.push(result_arg);
    let signature = format!(
        "L{};L{}<{}>;",
        class.superclass,
        class.interface,
        arguments.concat()
    );

    let public = if class.result_signature.is_some() || class.public_body {
        op::ACC_PUBLIC
    } else {
        0
    };
    let mut init = Code::default();
    let start = init.new_label();
    init.mark(start);
    init.this_local(name, start);
    // The captured values are stored in their fields before the superclass constructor, as kotlinc does.
    let captured_fields: &[CapturedField] =
        class.local.map_or(&[], |local| local.captured.as_slice());
    for field in captured_fields {
        let slot = init.anonymous_parameter(&field.name, &field.descriptor, start);
        init.insn(Insn::Var(op::ALOAD, 0));
        init.insn(Insn::Var(
            code::load_opcode(&field.descriptor),
            i32::from(slot),
        ));
        init.insn(Insn::Field(
            op::PUTFIELD,
            name.to_owned(),
            field.name.clone(),
            field.descriptor.clone(),
        ));
    }
    init.insn(Insn::Var(op::ALOAD, 0));
    init.push_int(class.params.len() as i32);
    if class.bound {
        let receiver = init.anonymous_parameter("receiver0", OBJECT, start);
        init.insn(Insn::Var(op::ALOAD, i32::from(receiver)));
    }
    if let Some((wrapper, _)) = primitive_receiver.or(bound_primitive) {
        init.insn(Insn::Field(
            op::GETSTATIC,
            wrapper.to_owned(),
            "TYPE".to_owned(),
            "Ljava/lang/Class;".to_owned(),
        ));
    } else if class.local.is_some() {
        // A local function's owner is the `Kotlin` object of `Intrinsics`, as kotlinc names it (probe `a`).
        init.insn(Insn::Ldc(Constant::Class(ENUM_VALUE_OF_OWNER.to_owned())));
    } else {
        init.insn(Insn::Ldc(Constant::Class(class.owner.to_owned())));
    }
    init.insn(Insn::Ldc(Constant::String(function.name.clone())));
    let signature_name = if value_constructor.is_some() {
        "constructor-impl"
    } else {
        jvm_name.as_str()
    };
    init.insn(Insn::Ldc(Constant::String(format!(
        "{signature_name}{descriptor}"
    ))));
    // The last argument is the flags: `1` for a top-level function, which has no owner class.
    init.push_int(i32::from(class.facade_owner));
    init.insn(Insn::Method(
        op::INVOKESPECIAL,
        class.superclass.to_owned(),
        "<init>".to_owned(),
        if class.bound {
            "(ILjava/lang/Object;Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V"
                .to_owned()
        } else {
            "(ILjava/lang/Class;Ljava/lang/String;Ljava/lang/String;I)V".to_owned()
        },
        false,
    ));
    init.op(op::RETURN);
    let end = init.new_label();
    init.mark(end);
    let mut constructor = method(
        public,
        "<init>",
        if !captured_fields.is_empty() {
            format!(
                "({})V",
                captured_fields
                    .iter()
                    .map(|field| field.descriptor.as_str())
                    .collect::<String>()
            )
        } else if class.bound {
            format!("({OBJECT})V")
        } else {
            "()V".to_owned()
        },
        init,
        end,
        Vec::new(),
        Vec::new(),
    );
    // A generic captured value is a generic parameter of the constructor (`(Ljava/util/HashMap<...>;)V`).
    if captured_fields
        .iter()
        .any(|field| field.signature.is_some())
    {
        constructor.signature = Some(format!(
            "({})V",
            captured_fields
                .iter()
                .map(|field| field
                    .signature
                    .as_deref()
                    .unwrap_or(field.descriptor.as_str()))
                .collect::<String>()
        ));
    }

    let mut invoke = Code::default();
    let start = invoke.new_label();
    invoke.mark(start);
    invoke.this_local(name, start);
    let body_slots = class.body.is_none();
    if let Some(lambda) = class.body {
        // A Java method's platform parameters are not checked for null.
        let checked = !matches!(class.function.origin, kt_front::symbols::Origin::Java);
        crate::lambda::lower_reference_invoke(
            &mut invoke,
            facades,
            lambda,
            checked,
            invoked_return == "V",
        )?;
    }
    if body_slots {
        let mut slots = Vec::new();
        for (index, (parameter, _)) in parameters.iter().enumerate() {
            slots.push(invoke.anonymous_parameter(&format!("p{index}"), parameter, start));
        }
        for (index, (slot, (_, non_null))) in slots.iter().zip(&parameters).enumerate() {
            if *non_null {
                invoke.insn(Insn::Var(op::ALOAD, i32::from(*slot)));
                invoke.insn(Insn::Ldc(Constant::String(format!("p{index}"))));
                invoke.insn(Insn::Method(
                    op::INVOKESTATIC,
                    INTRINSICS.to_owned(),
                    "checkNotNullParameter".to_owned(),
                    "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                    false,
                ));
            }
        }
        // A bound constructor of an inner class: its outer instance is read into a temporary before the `new`
        // (derived from kotlinc output, fixture `bound15u20h`: `aload_0; getfield; checkcast Outer; astore_2;
        // new In; dup; aload_2; iload_1; invokespecial In.<init>(LOuter;I)V`).
        let inner_bound = class.bound
            && class.constructor
            && value_constructor.is_none()
            && matches!(&function.owner, Owner::Class(id) if facades.is_inner(&id.internal_name()));
        if !class.bound {
            invoke.line(class.line);
        }
        if class.constructor && value_constructor.is_none() && !inner_bound {
            invoke.insn(Insn::Type(op::NEW, class.owner.to_owned()));
            invoke.op(op::DUP);
        }
        if class.bound {
            // The bound receiver is read from the `receiver` field, which `FunctionReferenceImpl` has, on
            // the line of the reference.
            invoke.insn(Insn::Var(op::ALOAD, 0));
            invoke.insn(Insn::Field(
                op::GETFIELD,
                name.to_owned(),
                "receiver".to_owned(),
                OBJECT.to_owned(),
            ));
            // A bound extension's receiver is cast to the extension's receiver class, not to its facade.
            // A primitive receiver is unboxed from the `Object` field, as kotlinc does (`Number.intValue`).
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt:FunctionReferenceBuilder.createInvokeMethod
            let receiver_descriptor = function
                .receiver
                .as_ref()
                .and_then(|receiver| code::descriptor(receiver).ok())
                .filter(|descriptor| !is_reference(descriptor));
            if let Some(descriptor) = receiver_descriptor.filter(|_| bound_extension) {
                crate::lambda::unbox_result(&mut invoke, &descriptor)?;
            } else if let Some((_, prim)) = bound_primitive {
                // The field is the boxed receiver: `checkcast Number`, `intValue` (`unbox_result`), as kotlinc has it.
                crate::lambda::unbox_result(&mut invoke, prim)?;
            } else {
                let receiver_class = match (&function.owner, &function.receiver) {
                    (Owner::Package { .. }, Some(Type::Class { id, .. })) => {
                        code::jvm_name(&id.internal_name())
                    }
                    // A bound inner constructor's receiver is its outer instance.
                    (Owner::Class(id), None) if class.constructor => code::outer_class_name(id)?,
                    _ => class.owner.to_owned(),
                };
                invoke.insn(Insn::Type(op::CHECKCAST, receiver_class.clone()));
                if inner_bound {
                    let slot = invoke.temporary(&format!("L{receiver_class};"));
                    invoke.insn(Insn::Var(op::ASTORE, i32::from(slot)));
                    invoke.line(class.line);
                    invoke.insn(Insn::Type(op::NEW, class.owner.to_owned()));
                    invoke.op(op::DUP);
                    invoke.insn(Insn::Var(op::ALOAD, i32::from(slot)));
                }
            }
            if !inner_bound {
                invoke.line(class.line);
            }
        }
        // A local function's captured values are read from the fields, before the parameters (`aload_0;
        // getfield $cache`, derived from kotlinc output, probe `a`).
        for field in captured_fields {
            invoke.insn(Insn::Var(op::ALOAD, 0));
            invoke.insn(Insn::Field(
                op::GETFIELD,
                name.to_owned(),
                field.name.clone(),
                field.descriptor.clone(),
            ));
        }
        for (slot, (parameter, _)) in slots.iter().zip(&parameters) {
            invoke.insn(Insn::Var(code::load_opcode(parameter), i32::from(*slot)));
        }
        // The omitted parameters are placeholders that the `$default` method ignores, under their bit of
        // the mask.
        let mut mask = 0;
        for (index, parameter) in function.params.iter().enumerate().skip(class.provided) {
            code::placeholder(&mut invoke, &code::descriptor(&parameter.ty)?)?;
            mask |= 1 << index;
        }
        if bound_extension {
            // A bound extension is a static method of its facade, whose parameters are the receiver and
            // the function type's, and its defaults are the `$default` method with the `mask` (no owner
            // parameter, as a static method has none).
            if mask == 0 {
                invoke.insn(Insn::Method(
                    op::INVOKESTATIC,
                    class.owner.to_owned(),
                    jvm_name.clone(),
                    descriptor.to_owned(),
                    false,
                ));
            } else {
                invoke.push_int(mask);
                invoke.op(op::ACONST_NULL);
                invoke.insn(Insn::Method(
                    op::INVOKESTATIC,
                    class.owner.to_owned(),
                    format!("{jvm_name}$default"),
                    format!(
                        "({}I{OBJECT}){member_return}",
                        &descriptor[1..descriptor
                            .rfind(')')
                            .expect("a descriptor has a closing parenthesis")]
                    ),
                    false,
                ));
            }
        } else if let Some((_, prim)) = bound_primitive {
            primitive_member_operation(&mut invoke, &jvm_name, prim);
        } else if let Some((_, prim_desc)) = primitive_receiver
            && jvm_name == "toString"
            && descriptor == "()Ljava/lang/String;"
        {
            let value_of_arg = match prim_desc {
                "B" | "S" => "I",
                other => other,
            };
            invoke.insn(Insn::Method(
                op::INVOKESTATIC,
                "java/lang/String".to_owned(),
                "valueOf".to_owned(),
                format!("({value_of_arg})Ljava/lang/String;"),
                false,
            ));
        } else if class.is_static || value_receiver.is_some() || value_constructor.is_some() {
            // A local function is private to its file: `invoke` calls its `access$` method, which the facade
            // gets from the request (`Synthetic::StaticCall`, as kotlinc's `SyntheticAccessorLowering`).
            let target = match class.local {
                Some(local) => {
                    facades.request_member_at(
                        class.owner,
                        crate::access::Synthetic::StaticCall {
                            name: local.method.clone(),
                            descriptor: descriptor.to_owned(),
                            names: local.names.clone(),
                        },
                        class.line,
                        false,
                    );
                    crate::access::call_accessor(&local.method)
                }
                None => jvm_name.clone(),
            };
            invoke.insn(Insn::Method(
                op::INVOKESTATIC,
                class.owner.to_owned(),
                if value_constructor.is_some() {
                    "constructor-impl".to_owned()
                } else {
                    target
                },
                descriptor.to_owned(),
                false,
            ));
        } else if mask == 0 && class.constructor {
            invoke.insn(Insn::Method(
                op::INVOKESPECIAL,
                class.owner.to_owned(),
                "<init>".to_owned(),
                descriptor.to_owned(),
                false,
            ));
        } else if mask == 0
            && function.visibility == kt_front::symbols::Visibility::Private
            && !class.owner_interface
        {
            let mut names = Vec::new();
            if function.receiver.is_some() {
                names.push("$receiver".to_owned());
            }
            names.extend(function.params.iter().map(|p| p.name.clone()));
            facades.request_member_at(
                class.owner,
                crate::access::Synthetic::Call {
                    name: jvm_name.clone(),
                    descriptor: descriptor.to_owned(),
                    names,
                },
                u32::MAX,
                false,
            );
            let accessor_descriptor = format!("(L{};{}", class.owner, &descriptor[1..]);
            invoke.insn(Insn::Method(
                op::INVOKESTATIC,
                class.owner.to_owned(),
                crate::access::call_accessor(&jvm_name),
                accessor_descriptor,
                false,
            ));
        } else if mask == 0 {
            let opcode = if class.owner_interface {
                op::INVOKEINTERFACE
            } else {
                op::INVOKEVIRTUAL
            };
            invoke.insn(Insn::Method(
                opcode,
                class.owner.to_owned(),
                jvm_name.clone(),
                descriptor.to_owned(),
                class.owner_interface,
            ));
        } else {
            invoke.push_int(mask);
            invoke.op(op::ACONST_NULL);
            invoke.insn(Insn::Method(
                op::INVOKESTATIC,
                class.owner.to_owned(),
                format!("{jvm_name}$default"),
                format!(
                    "(L{};{}I{OBJECT}){member_return}",
                    class.owner,
                    &descriptor[1..descriptor
                        .rfind(')')
                        .expect("a descriptor has a closing parenthesis")]
                ),
                class.owner_interface,
            ));
        }
        // The member's result is made the function type's: `void` stays `void`, a primitive is boxed.
        let returned = match member_return.as_str() {
            "V" if invoked_return == "V" => "V".to_owned(),
            "V" => {
                invoke.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    "Lkotlin/Unit;".to_owned(),
                ));
                invoked_return.clone()
            }
            primitive if !is_reference(primitive) && !raw_result => {
                crate::code::box_for(&mut invoke, primitive, &class.function.return_type)
            }
            _ => {
                if let Some(specialized) = &specialized_return {
                    let target = &specialized[1..specialized.len() - 1];
                    invoke.insn(Insn::Type(op::CHECKCAST, target.to_owned()));
                    specialized.clone()
                } else {
                    member_return.clone()
                }
            }
        };
        invoke.return_value(&returned);
    }
    let end = invoke.new_label();
    invoke.mark(end);
    // A function type's `invoke` of a value class result is mangled with its signature, as kotlinc names it.
    let invoke_name = match crate::mangle::suffix(class.params.iter(), &class.function.return_type)
    {
        Some(suffix) => format!("invoke-{suffix}"),
        None => "invoke".to_owned(),
    };
    let mut invoke_method = method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &invoke_name,
        invoke_descriptor.clone(),
        invoke,
        end,
        Vec::new(),
        Vec::new(),
    );
    if let Some(result) = &class.result_signature {
        let close = invoke_descriptor
            .rfind(')')
            .expect("a descriptor has a closing parenthesis");
        invoke_method.signature = Some(format!("{}{result}", &invoke_descriptor[..=close]));
    } else if invoke_needs_signature {
        invoke_method.signature = Some(format!(
            "({}){invoke_result_sig}",
            invoke_param_sigs.concat()
        ));
    }

    // The bridge of the function type's `invoke` is left out when the member already has its erasure.
    let bridge = if erased == invoke_descriptor {
        None
    } else {
        Some(crate::class::function_bridge_named(
            name,
            class.line,
            &erased,
            (&invoke_name, &invoke_descriptor),
            &parameters
                .iter()
                .map(|(parameter, _)| parameter.clone())
                .collect::<Vec<_>>(),
            &unboxed,
            (raw_result || nullable_reference_result).then_some(raw_type),
        )?)
    };

    // An unbound reference is a singleton: its `INSTANCE` is made by the static initializer.
    let mut clinit = Code::default();
    let start = clinit.new_label();
    clinit.mark(start);
    if class.reifies {
        clinit.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "needClassReification".to_owned(),
            "()V".to_owned(),
            false,
        ));
    }
    clinit.insn(Insn::Type(op::NEW, name.to_owned()));
    clinit.op(op::DUP);
    clinit.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    clinit.insn(Insn::Field(
        op::PUTSTATIC,
        name.to_owned(),
        "INSTANCE".to_owned(),
        format!("L{name};"),
    ));
    clinit.op(op::RETURN);
    let end = clinit.new_label();
    clinit.mark(end);
    let initializer = method(
        op::ACC_STATIC,
        "<clinit>",
        "()V".to_owned(),
        clinit,
        end,
        Vec::new(),
        Vec::new(),
    );

    let source_text = class.source.as_ref().map(|(file, lines)| {
        let simple = class
            .copy_of
            .as_ref()
            .map_or(name, |copy| copy.source.as_str());
        format!(
            "SMAP\n{file}\nKotlin\n*S Kotlin\n*F\n+ 1 {file}\n{simple}\n*L\n1#1,{lines}:1\n*E\n"
        )
    });
    Ok(ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: if class.result_signature.is_some() || class.public_body {
            CLASS_ACCESS | op::ACC_PUBLIC
        } else {
            CLASS_ACCESS
        },
        name: name.to_owned(),
        signature: Some(signature),
        super_name: Some(class.superclass.to_owned()),
        interfaces: vec![class.interface.to_owned()],
        source_file: class.source.as_ref().map(|(file, _)| file.clone()),
        source_debug: source_text.clone(),
        outer: Some((
            class.outer.to_owned(),
            class
                .method
                .map(|method| (method.to_owned(), class.enclosing.to_owned())),
        )),
        copy_order: class.copy_of.is_some(),
        header_outer: class.copy_of.as_ref().map(|copy| {
            (
                copy.header.0.clone(),
                Some((copy.header.1.clone(), copy.header.2.clone())),
            )
        }),
        inner_classes: {
            let mut entries = vec![InnerClassNode {
                name: name.to_owned(),
                outer: None,
                inner: None,
                access: if class.result_signature.is_some() || class.public_body {
                    op::ACC_PUBLIC | INNER_ACCESS
                } else {
                    INNER_ACCESS
                },
            }];
            // A local function's class names the `Kotlin` object of `Intrinsics` as its owner class (its `ldc`).
            if class.result_signature.is_some() || class.local.is_some() {
                entries.push(InnerClassNode {
                    name: ENUM_VALUE_OF_OWNER.to_owned(),
                    outer: Some(INTRINSICS.to_owned()),
                    inner: Some("Kotlin".to_owned()),
                    access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                });
                // A copy, or a class of a public inline body, lists its classes by name, as kotlinc writes them.
                if class.copy_of.is_some() || class.public_body {
                    entries.sort_by(|a, b| a.name.cmp(&b.name));
                }
            }
            entries
        },
        visible_annotations: vec![synthetic_metadata(
            if class.copy_of.as_ref().is_some_and(|copy| copy.generic) {
                ENUM_VALUE_OF_EXTRA_FLAGS
            } else if class.copy_of.is_some() {
                INLINED_COPY_EXTRA_FLAGS
            } else if class.source.is_some() {
                ENUM_VALUE_OF_EXTRA_FLAGS
            } else {
                SYNTHETIC_EXTRA_FLAGS
            },
        )],
        invisible_annotations: source_text
            .map(|text| {
                vec![AnnotationNode {
                    descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
                    values: vec![(
                        "value".to_owned(),
                        AnnotationValue::Array(vec![AnnotationValue::String(text)]),
                    )],
                }]
            })
            .unwrap_or_default(),
        fields: if !captured_fields.is_empty() {
            captured_fields
                .iter()
                .map(|field| FieldNode {
                    access: op::ACC_FINAL | op::ACC_SYNTHETIC,
                    name: field.name.clone(),
                    descriptor: field.descriptor.clone(),
                    signature: field.signature.clone(),
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                })
                .collect()
        } else if class.bound {
            Vec::new()
        } else {
            vec![FieldNode {
                access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                name: "INSTANCE".to_owned(),
                descriptor: format!("L{name};"),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            }]
        },
        methods: {
            let mut methods = vec![constructor, invoke_method];
            methods.extend(bridge);
            if !class.bound && captured_fields.is_empty() {
                methods.push(initializer);
            }
            methods
        },
    })
}

/// The descriptor of `invoke`: the receiver and the passed parameters, and the member's result.
fn invoke_descriptor_of(parameters: &[(String, bool)], returned: &str) -> String {
    let parameters: String = parameters
        .iter()
        .map(|(parameter, _)| parameter.as_str())
        .collect();
    format!("({parameters}){returned}")
}

/// The `kotlin.Metadata` of a synthetic class: its kind and version, and no data.
fn synthetic_metadata(extra_flags: i32) -> AnnotationNode {
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|version| AnnotationValue::Int(*version))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(SYNTHETIC_KIND)),
            ("xi".to_owned(), AnnotationValue::Int(extra_flags)),
        ],
    }
}

/// A lambda of a public inline function's body, as kotlinc compiles it: a class of the owner (`SB$f$1`),
/// with a final field for each captured local, a constructor that stores them, and an `invoke` with the
/// body and its bridge to the erased `FunctionN.invoke`. The value is a new instance, checked to the
/// function type's interface.
pub fn lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, true)
}

/// Whether the lambda's Kotlin SAM returns `kotlin.Result` (`fun interface H { fun handle(x: Int): Result<String> }`):
/// its method is mangled (`handle-IoAF18A`) and returns the underlying value (`lambda.rs`, `mangled_sam_result`).
pub(crate) fn sam_result_is_kotlin_result(lambda: &Lambda<'_>) -> bool {
    lambda.sam.as_ref().is_some_and(|(_, sam)| {
        sam.origin != kt_front::symbols::Origin::Java
            && matches!(&sam.return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
    })
}

/// The class of a SAM conversion of a generic `fun interface` whose result is a value class over a reference
/// (`Maker<Sku> { seed -> Sku(..) }`): kotlinc writes it as a class with `INSTANCE`, the mangled method
/// (`make-2lwTowY`) and a bridge that boxes its result (derived from kotlinc output, probe `samref15u40c5a`).
pub fn sam_value_class_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, false)
}

/// The class of a lambda whose result is `Nothing`, which kotlinc makes a class rather than an `invokedynamic`
/// method: it is not public, and its interface is raw (no generic signature).
pub fn nothing_lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    number: u32,
    ordinal: u32,
) -> Result<String, String> {
    let name = invented_name(code, lambda.local_number, &lambda.local_path).map_or_else(
        || format!("{}${}${number}", code.owner, code.function_name),
        |(name, _)| name,
    );
    build_lambda_class(code, facades, lambda, name, None, ordinal, false)
}

/// The name of an inline function in the names of its copies: a call that passes a defaulted argument is
/// named with `$default` (`special$$inlined$enum$default$1`), as kotlinc names it.
fn copy_root(code: &Code<'_>, root: &str) -> String {
    if code.outermost_defaulted() {
        format!("{root}$default")
    } else {
        root.to_owned()
    }
}

/// The copy, in a call of a public inline function, of the class of a reified lambda of its owner (`Main$main$$inlined$ci$1`):
/// the class of the owner's lambda with the caller's type arguments, enclosed by the caller's method.
fn lambda_copy<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    owner_class: &str,
    ordinal: u32,
) -> Result<String, String> {
    let (root, root_owner, root_descriptor) = code.outermost_callee();
    let prefix = code
        .initializer_copy
        .as_ref()
        .map_or(code.function_name.clone(), |(prefix, _)| prefix.clone());
    let name = facades.inlined_name(&code.owner, &prefix, &copy_root(code, &root));
    build_lambda_class(
        code,
        facades,
        lambda,
        name,
        Some((owner_class.to_owned(), (root_owner, root, root_descriptor))),
        ordinal,
        true,
    )
}

fn build_lambda_class<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    name: String,
    copy_of: Option<(String, (String, String, String))>,
    ordinal: u32,
    public: bool,
) -> Result<String, String> {
    // A copy has the caller's types for the reified type parameters of the function in its signatures; its
    // descriptors keep the erasure of the owner's types, as kotlinc's copy does.
    let lambda_ty = match &copy_of {
        Some(_) => code::substitute_reified(&lambda.ty, &code.reified),
        None => lambda.ty.clone(),
    };
    let source_class = copy_of.as_ref().map(|(source, _)| source.clone());
    let header = copy_of.as_ref().map(|(_, header)| header.clone());
    let (parameters, ret) = function_types(&lambda.ty)?;
    let (generic_parameters_ty, generic_ret) = function_types(&lambda_ty)?;
    let interface = lambda_interface(lambda, &lambda_ty)?;
    let interface_name = interface[1..interface.len() - 1].to_owned();
    // A parameter of type `Nothing` is `java.lang.Void`, as kotlinc declares it (`invoke(Ljava/lang/Void;)`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/MethodSignatureMapper.kt:mapType (derived from kotlinc output, probe `j2`)
    let descriptors = parameters
        .iter()
        .map(|ty| {
            if code::is_nothing(ty) {
                Ok("Ljava/lang/Void;".to_owned())
            } else {
                code::descriptor(ty)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A class lambda's `invoke` overrides the generic `FunctionN.invoke`, so its primitive result is the
    // wrapper (`invoke(I)Integer`), and a `Unit` result is `void` (`invoke(I)V`). Derived from kotlinc
    // output (probes `k1`-`k7`, `c3`-`c5`); the upstream rule was not fetched.
    // A Kotlin SAM's method with a primitive result that is not a type parameter keeps the primitive
    // (`test-txdesME(String)Z`, derived from kotlinc output, probe `tag`), as its interface declares it.
    let sam_primitive = lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| !crate::lambda::returns_type_parameter(&sam.return_type));
    let return_descriptor = match &ret {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => "V".to_owned(),
        _ if sam_primitive && lambda_return(&ret)?.len() == 1 => lambda_return(&ret)?,
        _ => boxed(&lambda_return(&ret)?),
    };
    let method_descriptor = format!("({}){return_descriptor}", descriptors.concat());
    let erased = lambda_erased(lambda, parameters.len())?;

    let mut captured = Vec::new();
    // The generic signatures of the captured values: the field's, and the constructor parameter's with
    // declaration-site wildcards (`Function1<-TOUT;+TNEXT;>`).
    let mut field_signatures = Vec::new();
    let mut parameter_signatures = Vec::new();
    // The captured extension receivers: their place among the captures, their key and type.
    let mut receivers: Vec<(usize, u32, Type)> = Vec::new();
    // A copy's fields and constructor have no generic signatures: kotlinc's regenerated class declares
    // them with a null signature.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields
    let generic_captures = public && copy_of.is_none();
    // The captured locals of the lambda parameters' lambdas that the copy takes (`inlined_captures`), which the
    // call reads in the caller's frame.
    let mut inlined_captures: Vec<kt_front::fir::LocalId> = Vec::new();
    for capture in &lambda.captures {
        match capture {
            // A lambda parameter of the inline function being expanded is not a field of the copy, but the
            // locals that the argument's lambda captures are: the copy takes them as `$<name>$inlined`, after
            // the captures before it (derived from kotlinc output, `subscribecap15u37i`: `final synthetic
            // $online$inlined`, passed by the call as `aload_1`).
            // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:generateConstructorAndFields (derived from kotlinc output)
            Capture::Local { id, .. } if code.params.contains_key(id) => {
                if copy_of.is_some()
                    && let Some((_, argument)) = code.params.get(id).cloned()
                {
                    for inner in &argument.captures {
                        let Capture::Local {
                            id: inner_id,
                            name: inner_name,
                            ty: inner_ty,
                            ..
                        } = inner
                        else {
                            continue;
                        };
                        if code.params.contains_key(inner_id)
                            || captured.iter().any(|(known, _, _)| known == inner_id)
                        {
                            continue;
                        }
                        // The caller's local is not in this expansion's slots: its type is the capture's.
                        let descriptor = code::descriptor(inner_ty)?;
                        field_signatures.push(descriptor.clone());
                        parameter_signatures.push(descriptor.clone());
                        captured.push((*inner_id, format!("${inner_name}$inlined"), descriptor));
                        inlined_captures.push(*inner_id);
                    }
                }
            }
            Capture::Local {
                id, name: local, ..
            } => {
                let descriptor = code::local_descriptor(code, *id)?;
                match code.types.get(id) {
                    Some(ty) if generic_captures => {
                        field_signatures.push(code::generic_type_signature(ty, &code.type_names)?);
                        parameter_signatures.push(
                            if matches!(ty, Type::Class { args, .. } if !args.is_empty()) {
                                code::parameter_generic_descriptor(ty, &code.type_names, facades)?
                            } else {
                                code::generic_type_signature(ty, &code.type_names)?
                            },
                        );
                    }
                    _ => {
                        field_signatures.push(descriptor.clone());
                        parameter_signatures.push(descriptor.clone());
                    }
                }
                captured.push((*id, format!("${local}"), descriptor));
            }
            // The `this` of the function's class is kept in `this$0`, and passed as `$receiver`.
            Capture::This if public => {
                let class = code
                    .this_class
                    .clone()
                    .ok_or_else(|| "a lambda captures `this` in a static method".to_owned())?;
                let descriptor = format!("L{class};");
                let scope = facades.class_type_scope(&class);
                let signature = if scope.is_empty() || !generic_captures {
                    descriptor.clone()
                } else {
                    let arguments: String = scope
                        .iter()
                        .map(|(_, param)| format!("T{param};"))
                        .collect();
                    format!("L{class}<{arguments}>;")
                };
                field_signatures.push(signature.clone());
                parameter_signatures.push(signature);
                captured.push((THIS_CAPTURE, "this$0".to_owned(), descriptor));
            }
            // The extension receiver of the function is kept in `$this_<function>`, and passed as
            // `$receiver`.
            Capture::Receiver { key, ty } if public => {
                let field = crate::code::receiver_capture_name(code, *key)?;
                let descriptor = code::descriptor(ty)?;
                if !generic_captures {
                    field_signatures.push(descriptor.clone());
                    parameter_signatures.push(descriptor.clone());
                    receivers.push((captured.len(), *key, ty.clone()));
                    captured.push((RECEIVER_CAPTURE, field, descriptor));
                    continue;
                }
                field_signatures.push(code::generic_type_signature(ty, &code.type_names)?);
                parameter_signatures.push(
                    if matches!(ty, Type::Class { args, .. } if !args.is_empty()) {
                        code::parameter_generic_descriptor(ty, &code.type_names, facades)?
                    } else {
                        code::generic_type_signature(ty, &code.type_names)?
                    },
                );
                receivers.push((captured.len(), *key, ty.clone()));
                captured.push((RECEIVER_CAPTURE, field, descriptor));
            }
            _ => {
                return Err(
                    "a lambda of a public inline body captures other than locals".to_owned(),
                );
            }
        }
    }
    let captured_descriptors = captured
        .iter()
        .map(|(_, _, descriptor)| descriptor.as_str())
        .collect::<String>();
    let constructor_descriptor = format!("({captured_descriptors})V");
    let constructor_signature = format!("({})V", parameter_signatures.concat());
    // A class whose signature names a reified type parameter of the function needs it reified where it
    // is made, as its body's reified operations do.
    let signature_reifies = public
        && code.type_names.iter().any(|(id, param)| {
            facades.is_reified(*id)
                && (field_signatures
                    .iter()
                    .any(|signature| signature.contains(&format!("T{param};")))
                    || code::generic_type_signature(&lambda_ty, &code.type_names)
                        .is_ok_and(|signature| signature.contains(&format!("T{param};"))))
        });

    // A copy is in the source file of the inline function that holds the lambda, with that file's
    // lines and source map, as kotlinc regenerates the class it copies (`SourceFile` "BiDiMapping.kt").
    let body_file = if copy_of.is_some() {
        code.callee_file
    } else {
        code.file
    };
    let stash = facades.begin_body(body_file);
    let lowered = lower_lambda_invoke(
        code,
        facades,
        lambda,
        &name,
        copy_of.as_ref().map(|(source, _)| source.as_str()),
        &captured,
        &receivers
            .iter()
            .map(|(at, key, _)| (*key, captured[*at].1.clone(), captured[*at].2.clone()))
            .collect::<Vec<_>>(),
        &descriptors,
        &parameters,
        &return_descriptor,
        &method_descriptor,
        &generic_parameters_ty,
        &generic_ret,
    );
    let source_name = source_class.clone().unwrap_or_else(|| name.clone());
    let smap = crate::source_map(
        facades,
        body_file,
        &source_name,
        &facades.file_name(body_file),
        facades.line_count(body_file),
        None,
    );
    facades.end_body(body_file, stash);
    let (mut invoke, mut methods, reified, reified_enum) = lowered?;
    // A Kotlin SAM whose result is `kotlin.Result` has a mangled method whose signature keeps the generic parameters
    // and erases the result to `Object` (`(LEvent<LPayload;>;)Ljava/lang/Object;`, sweep `d40`); with no generic
    // parameter it has none (probe `p3`). Derived from kotlinc output.
    if sam_result_is_kotlin_result(lambda) {
        invoke.signature = invoke.signature.take().and_then(|signature| {
            let end = signature.rfind(')')?;
            signature[..=end]
                .contains('<')
                .then(|| format!("{}Ljava/lang/Object;", &signature[..=end]))
        });
    }
    // A lambda over value classes has the mangled `invoke` of the underlying values (`invoke-0_IN3yc`),
    // which its bridge unboxes the arguments for and boxes the result of.
    // A Java SAM's parameter is a platform type (`Flexible`); its lower bound is the value class (derived from kotlinc
    // output, probe `target/probe-15u35g2bcaba`: `compare-3l-vTnI`).
    let plain_parameters: Vec<Type> = parameters
        .iter()
        .map(|ty| match ty {
            // A platform type is nullable for the mangling (`LTag?;`, probe `target/probe-15u35g2bcaba`).
            Type::Flexible(lower, _) => {
                let mut plain = lower.as_ref().clone();
                if let Type::Class { nullable, .. } = &mut plain {
                    *nullable = true;
                }
                plain
            }
            other => other.clone(),
        })
        .collect();
    let mangled = crate::mangle::suffix(plain_parameters.iter(), &ret);
    let value = mangled.is_some();
    if let Some(suffix) = &mangled {
        // A SAM conversion's method is the SAM's name, mangled (`make-2lwTowY`, row 15u40c5a). A SAM whose own
        // name is mangled already (`test-txdesME`, row 15u40e1b1) keeps it, and needs no bridge when its
        // erasure is the method's (kotlinc writes one method there).
        let sam_mangled = lambda_method(lambda).ends_with(&format!("-{suffix}"));
        invoke.name = if sam_mangled && lambda.sam.is_some() {
            lambda_method(lambda)
        } else {
            format!("{}-{suffix}", lambda_method(lambda))
        };
        invoke.signature = None;
        let same_method = lambda.sam.is_some() && sam_mangled && erased == method_descriptor;
        let unboxed: Vec<Option<String>> = plain_parameters
            .iter()
            .map(|ty| match ty {
                Type::Class {
                    id,
                    nullable: false,
                    ..
                } if code::value_class_underlying(id).is_some() => Some(id.internal_name()),
                // A nullable value class over a reference is unboxed null-safely by the bridge (row 15u35g2bd; derived
                // from kotlinc output, probe `target/probe-15u35g2bd/g`: `checkcast Email; dup; ifnull; unbox-impl`).
                Type::Class {
                    id, nullable: true, ..
                } if code::value_class_underlying(id).is_some_and(|d| d.starts_with('L')) => {
                    Some(format!("?{}", id.internal_name()))
                }
                _ => None,
            })
            .collect();
        let invoke_name = invoke.name.clone();
        methods.push(invoke);
        match &lambda.sam {
            _ if same_method => {}
            // A SAM conversion's bridge has the SAM's name and erased parameters (`make(I)Object`), and boxes its
            // value class result (`box-impl`), as the bridge of an override does (derived from kotlinc output, probe
            // `samref15u40c5a`).
            Some((_, sam)) => methods.push(crate::class::override_bridge_with(
                &name,
                lambda.line,
                &lambda_method(lambda),
                &invoke_name,
                &erased,
                &method_descriptor,
                &sam.params
                    .iter()
                    .map(|p| p.name.clone())
                    .collect::<Vec<_>>(),
                false,
                &unboxed,
                crate::mangle::is_value(&ret).then_some(&ret),
            )?),
            None => methods.push(crate::class::function_bridge_named(
                &name,
                code.current_call_line.unwrap_or(lambda.line),
                &erased,
                (&invoke_name, &method_descriptor),
                &descriptors,
                &unboxed,
                crate::mangle::is_value(&ret).then_some(&ret),
            )?),
        }
    } else {
        methods.push(invoke);
        if erased != method_descriptor {
            let bridge_line = code.current_call_line.unwrap_or(lambda.line);
            match &lambda.sam {
                // A SAM conversion's bridge is on the conversion's own line, also in a copy (kotlinc: `line 7: 0`).
                Some((_, sam)) => methods.push(crate::class::sam_bridge(
                    &name,
                    lambda.line,
                    &erased,
                    (&lambda_method(lambda), &method_descriptor),
                    &sam.params
                        .iter()
                        .map(|p| p.name.clone())
                        .collect::<Vec<_>>(),
                )?),
                None => methods.push(crate::class::function_bridge_named(
                    &name,
                    bridge_line,
                    &erased,
                    ("invoke", &method_descriptor),
                    &descriptors,
                    &[],
                    None,
                )?),
            }
        }
    }

    let mut init = Code::default();
    let start = init.new_label();
    init.mark(start);
    init.this_local(&name, start);
    let mut slots = Vec::new();
    for (id, field, descriptor) in &captured {
        let parameter = if *id == THIS_CAPTURE || *id == RECEIVER_CAPTURE {
            "$receiver"
        } else {
            field.as_str()
        };
        // The copy's constructor lists no parameter of an inlined capture in its table (kotlinc's `<init>` of
        // `MainKt$main$$inlined$subscribe$1` has `this` only; derived from kotlinc output, `subscribecap15u37i`).
        if inlined_captures.contains(id) {
            slots.push(init.unlisted_parameter(descriptor));
        } else {
            slots.push(init.anonymous_parameter(parameter, descriptor, start));
        }
    }
    for ((_, field, descriptor), slot) in captured.iter().zip(&slots) {
        init.insn(Insn::Var(op::ALOAD, 0));
        init.load(descriptor, *slot);
        init.insn(Insn::Field(
            op::PUTFIELD,
            name.clone(),
            field.clone(),
            descriptor.clone(),
        ));
    }
    init.insn(Insn::Var(op::ALOAD, 0));
    init.insn(Insn::Method(
        op::INVOKESPECIAL,
        "java/lang/Object".to_owned(),
        "<init>".to_owned(),
        "()V".to_owned(),
        false,
    ));
    init.op(op::RETURN);
    let init_end = init.new_label();
    init.mark(init_end);
    let mut constructor = method(
        if public { op::ACC_PUBLIC } else { 0 },
        "<init>",
        constructor_descriptor.clone(),
        init,
        init_end,
        Vec::new(),
        Vec::new(),
    );
    if constructor_signature != constructor_descriptor {
        constructor.signature = Some(constructor_signature);
    }
    let mut all_methods = vec![constructor];
    all_methods.extend(methods);
    // A lambda without captures is one instance, which the class keeps in `INSTANCE`.
    // A copy that takes an inline function's lambda parameter is made at each call, as kotlinc makes it.
    let takes_inline_parameter = lambda.captures.iter().any(
        |capture| matches!(capture, Capture::Local { id, .. } if code.params.contains_key(id)),
    );
    let singleton = captured.is_empty() && !takes_inline_parameter;
    if singleton {
        let mut clinit = Code::default();
        let start = clinit.new_label();
        clinit.mark(start);
        // A copy that still has reified operations (made in another reified inline function) is
        // reified where it is used, not in its own initializer.
        if reified_enum && source_class.is_none() {
            clinit.insn(Insn::Method(
                op::INVOKESTATIC,
                INTRINSICS.to_owned(),
                "needClassReification".to_owned(),
                "()V".to_owned(),
                false,
            ));
        }
        clinit.insn(Insn::Type(op::NEW, name.clone()));
        clinit.op(op::DUP);
        clinit.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            "()V".to_owned(),
            false,
        ));
        clinit.insn(Insn::Field(
            op::PUTSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
        clinit.op(op::RETURN);
        let clinit_end = clinit.new_label();
        clinit.mark(clinit_end);
        all_methods.push(method(
            op::ACC_STATIC,
            "<clinit>",
            "()V".to_owned(),
            clinit,
            clinit_end,
            Vec::new(),
            Vec::new(),
        ));
    }

    let source_file = facades.file_name(body_file);
    let source_name = source_class.clone().unwrap_or_else(|| name.clone());
    let source = smap.unwrap_or_else(|| {
        format!(
            "SMAP\n{source_file}\nKotlin\n*S Kotlin\n*F\n+ 1 {source_file}\n{source_name}\n*L\n1#1,{}:1\n*E\n",
            facades.line_count(body_file)
        )
    });
    let class = ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: if public {
            op::ACC_PUBLIC | op::ACC_FINAL | op::ACC_SUPER
        } else {
            op::ACC_FINAL | op::ACC_SUPER
        },
        name: name.clone(),
        // A class lambda with a `Nothing` result has no generic signature: its supertype has `Nothing` in an
        // `out` position (`hasNothingInNonContravariantPosition`). A `Nothing` parameter is `in`, so its
        // signature is written (`Function1<*Ljava/lang/Integer;>`, derived from kotlinc output, probe `j2`).
        // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericType
        // A SAM whose interface is not generic (`TagPred`) has no generic signature either: its class is
        // `implements TagPred` alone (derived from kotlinc output, probe `tagpred`, row 15u40e1b1).
        // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/mapping/IrTypeMapper.kt:writeGenericType
        signature: (public
            || (value || !code::is_nothing(&ret))
                && !lambda.sam.as_ref().is_some_and(|(owner, _)| {
                    sam_interface_type_names(facades, &owner.internal_name()).is_empty()
                }))
        .then(|| {
            let supertype = match &lambda.sam {
                Some((owner, _)) => sam_supertype(facades, &owner.internal_name(), &interface_name),
                // A `Nothing` parameter is `in Nothing`, which kotlinc writes as `*` (derived from kotlinc
                // output, probe `j2`: `Function1<*Ljava/lang/Integer;>`).
                None if parameters.iter().any(code::is_nothing) => {
                    // A type argument is a wrapper or a reference (`Int` is `Integer`).
                    let argument = |ty: &Type| -> Result<String, String> {
                        let text =
                            code::generic_argument_descriptor(ty, &code.type_names, facades)?;
                        Ok(if text.starts_with(['L', '[']) {
                            text
                        } else {
                            boxed(&text)
                        })
                    };
                    let mut text = format!("Ljava/lang/Object;L{interface_name}<");
                    for parameter in &parameters {
                        if code::is_nothing(parameter) {
                            text.push('*');
                        } else {
                            text.push_str(&argument(parameter)?);
                        }
                    }
                    text.push_str(&argument(&ret)?);
                    text.push_str(">;");
                    text
                }
                None => format!(
                    "Ljava/lang/Object;{}",
                    code::supertype_generic(&lambda_ty, &code.type_names, Some(facades))?
                ),
            };
            Ok::<_, String>(supertype)
        })
        .transpose()?,
        super_name: Some("java/lang/Object".to_owned()),
        interfaces: vec![interface_name],
        source_file: Some(source_file.clone()),
        source_debug: public.then(|| source.clone()),
        outer: Some((
            code.owner.clone(),
            match invented_name(code, lambda.local_number, &lambda.local_path) {
                Some((_, enclosing)) if source_class.is_none() => enclosing,
                // A copy made in a property's getter or initializer is enclosed by that method
                // (`getALLOW`, `<clinit>`).
                _ => Some((
                    code.initializer_copy
                        .as_ref()
                        .filter(|_| source_class.is_some())
                        .map_or_else(|| code.function_name.clone(), |(_, method)| method.clone()),
                    code.function_descriptor.clone(),
                )),
            },
        )),
        copy_order: header.is_some(),
        header_outer: header.map(|(owner, method, descriptor)| (owner, Some((method, descriptor)))),
        inner_classes: vec![InnerClassNode {
            name: name.clone(),
            outer: None,
            inner: None,
            access: if public {
                op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL
            } else {
                op::ACC_STATIC | op::ACC_FINAL
            },
        }],
        visible_annotations: vec![synthetic_metadata(if !public {
            SYNTHETIC_EXTRA_FLAGS
        } else if source_class.is_some() && !reified {
            INLINED_COPY_EXTRA_FLAGS
        } else {
            ENUM_VALUE_OF_EXTRA_FLAGS
        })],
        invisible_annotations: if public {
            vec![AnnotationNode {
                descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
                values: vec![(
                    "value".to_owned(),
                    AnnotationValue::Array(vec![AnnotationValue::String(source)]),
                )],
            }]
        } else {
            Vec::new()
        },
        fields: if singleton {
            // A SAM conversion's class with the functional interface's type parameters is generic, so its `INSTANCE`
            // has the class as its generic type (`LMainKt$main$m$1<TT;>;`; derived from kotlinc output, probe `samref15u40c5a`).
            let instance_signature = lambda.sam.as_ref().and_then(|(owner, _)| {
                let scope = sam_interface_type_names(facades, &owner.internal_name());
                (!scope.is_empty()).then(|| {
                    let arguments: String =
                        scope.iter().map(|param| format!("T{param};")).collect();
                    format!("L{name}<{arguments}>;")
                })
            });
            vec![FieldNode {
                access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                name: "INSTANCE".to_owned(),
                descriptor: format!("L{name};"),
                signature: instance_signature,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            }]
        } else {
            captured
                .iter()
                .zip(&field_signatures)
                .map(|((_, field, descriptor), signature)| FieldNode {
                    access: op::ACC_FINAL | op::ACC_SYNTHETIC,
                    name: field.clone(),
                    descriptor: descriptor.clone(),
                    signature: (signature != descriptor).then(|| signature.clone()),
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                })
                .collect()
        },
        methods: all_methods,
    };
    if source_class.is_none() {
        facades.record_inline_lambda(
            &code.owner,
            &code.function_name,
            ordinal,
            &name,
            reified || signature_reifies,
        );
    }
    // The outer class lists the lambda's class even where its code is dead (after `TODO()`, `f<Nothing, Int>(TODO()) { 1 }`),
    // as kotlinc's class file does: the class is generated when the lambda is met (derived from kotlinc output, probe `j2`).
    if !code.inline_refs.contains(&name) {
        code.inline_refs.push(name.clone());
    }
    facades.add_synthetic(class);

    if (reified || signature_reifies) && (source_class.is_none() || reified) {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            INTRINSICS.to_owned(),
            "needClassReification".to_owned(),
            "()V".to_owned(),
            false,
        ));
    }
    if singleton {
        code.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
    } else {
        code.insn(Insn::Type(op::NEW, name.clone()));
        code.op(op::DUP);
        for (index, (id, _, _)) in captured.iter().enumerate() {
            if *id == THIS_CAPTURE {
                crate::code::load_current_this(code)?;
            } else if let Some((_, key, ty)) = receivers.iter().find(|(at, _, _)| *at == index) {
                crate::code::load_receiver(code, *key, ty)?;
            } else if inlined_captures.contains(id) {
                // The caller's local of an inlined argument's lambda is read in the caller's frame (its id is the
                // caller's, which the expansion's own locals may share).
                code.swap_with_caller();
                let loaded = crate::code::load_local(code, *id);
                code.swap_with_caller();
                loaded?;
            } else {
                crate::code::load_local(code, *id)?;
            }
        }
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            constructor_descriptor,
            false,
        ));
    }
    // The new object is passed as its class, not cast to its function interface (derived from kotlinc output, probe
    // `d`: `Bus.subscribe` has `new Bus$subscribe$1; dup; aload_1; invokespecial; invokeinterface List.add`).
    Ok(format!("L{name};"))
}

/// The generic signature of the supertype of a SAM conversion's class: the functional interface, raw, under the
/// type parameters of the SAM constructor, which are the interface's own (`<A:Ljava/lang/Object;B:...>` for
/// `Get<A, B>`, derived from kotlinc output, fixture `inlclass15g6fb2`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
/// The type parameter names of a SAM's interface: a Kotlin interface's declared names, or a Java interface's
/// (`Comparator` is `T`). A lambda class of a generic interface takes them as its own (derived from kotlinc
/// output, probes `p3`, `p5`: `MainKt$main$1<T>` with `<T:Ljava/lang/Object;>Ljava/lang/Object;Ljava/util/Comparator;`,
/// the name of the Java declaration, not of the callee's type parameter).
fn sam_interface_type_names(facades: &Module<'_>, owner: &str) -> Vec<String> {
    let source = facades.class_type_scope(owner);
    if source.is_empty() {
        facades.classpath_type_param_names(owner)
    } else {
        source.into_iter().map(|(_, param)| param).collect()
    }
}

fn sam_supertype(facades: &Module<'_>, owner: &str, interface: &str) -> String {
    let parameters: String = sam_interface_type_names(facades, owner)
        .iter()
        .map(|param| format!("{param}:Ljava/lang/Object;"))
        .collect();
    let parameters = if parameters.is_empty() {
        String::new()
    } else {
        format!("<{parameters}>")
    };
    format!("{parameters}Ljava/lang/Object;L{interface};")
}

/// The `invoke` of a lambda class: its body, lowered in the class (with the captured fields of its own
/// class), and the methods of the nested lambdas. Returns the flags of the body's reified operations too.
#[allow(clippy::too_many_arguments)]
fn lower_lambda_invoke<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    name: &str,
    copy_source: Option<&str>,
    captured: &[(kt_front::fir::LocalId, String, String)],
    receivers: &[(u32, String, String)],
    descriptors: &[String],
    parameters: &[Type],
    return_descriptor: &str,
    method_descriptor: &str,
    generic_parameters: &[Type],
    generic_ret: &Type,
) -> Result<
    (
        kt_asm::tree::MethodNode,
        Vec<kt_asm::tree::MethodNode>,
        bool,
        bool,
    ),
    String,
> {
    let mut body = code.lambda_child(name);
    // A SAM whose result is `kotlin.Result` is mangled (`handle-IoAF18A`) and returns the underlying value, not its
    // box (`lambda.rs`, `mangled_sam_result`; derived from kotlinc output, probe `p3`).
    body.sam_mangled_result = sam_result_is_kotlin_result(lambda);
    if copy_source.is_some() {
        body.file = code.callee_file;
        // The call-site lambda's lines are the caller's: the copy's source map names the caller's file as a source
        // of its own, with virtual lines from the copy's file counter (`+ 2 main.kt p/MainKt`, `5:7`). The source
        // is registered only when one of its lines maps (see below).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output for the second source)
        body.copied_lines = Some(crate::code::BodyLines::new(
            facades.line_counter(body.file),
            0,
            0,
        ));
        // The copy's markers name the inline function it is copied from, and its locals the caller's names.
        body.callee = code.callee.clone();
        // The caller's names are kept apart from the copy's own: the two functions' ids collide (`_` of the
        // SAM lambda and `it` of the call site share an id), so the call-site lambda's body swaps them in
        // (`Code::swap_names_with_caller`).
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
        body.caller_names = code.frames.last().map(|frame| frame.names.clone());
        // The copies made in one caller method number their top-level markers from one counter (`$i$a$-inl-MainKt$useIt$1`,
        // then `$i$a$-inlSam-MainKt$useIt$2`), so the copy starts from the caller's counters and gives them back.
        // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform (derived from kotlinc output)
    }
    // The inline lambda parameters the lambda captures are called in its body as the call passes them.
    for capture in &lambda.captures {
        if let Capture::Local { id, .. } = capture
            && let Some(inlined) = code.params.get(id).cloned()
        {
            body.params.insert(*id, inlined);
        }
    }
    // A body names its markers after the method of its class (`ci$lambda$0` for `SB$ci$1`): a copy after the
    // owner's class and method, as the owner's body does.
    // A copy is numbered as the class it copies (`StringBiDiMappings$caseInsensitiveEnum$1`).
    let number = copy_source
        .unwrap_or(name)
        .rsplit('$')
        .next()
        .and_then(|number| number.parse::<u32>().ok())
        .unwrap_or(1);
    let (owner, function) = match copy_source {
        Some(_) => (code.callee_owner.clone(), code.callee.clone()),
        None => (code.owner.clone(), code.function_name.clone()),
    };
    body.owner = owner;
    body.function_name = format!("{function}$lambda${}", number.saturating_sub(1));
    // The counters of the copy's own base (its markers, numbered in its body) are its own, not the caller's.
    let own_base = body.marker_base();
    if copy_source.is_some() {
        body.top_marker_counts = code
            .top_marker_counts
            .iter()
            .filter(|(base, _)| **base != own_base)
            .map(|(base, count)| (base.clone(), *count))
            .collect();
    }
    let start = body.new_label();
    body.mark(start);
    body.this_local(name, start);
    body.captured_fields = captured
        .iter()
        .filter(|(id, _, _)| *id != THIS_CAPTURE && *id != RECEIVER_CAPTURE)
        .map(|(id, field, descriptor)| (*id, (field.clone(), descriptor.clone())))
        .collect();
    // A captured `this` is read from the class's `this$0` field.
    if let Some((_, field, descriptor)) = captured.iter().find(|(id, _, _)| *id == THIS_CAPTURE) {
        let outer = descriptor[1..descriptor.len() - 1].to_owned();
        body.outer_field = Some((outer, field.clone(), descriptor.clone()));
        body.this_class = Some(name.to_owned());
        body.this_slot = Some(0);
    }
    // A captured extension receiver is read from its field.
    if !receivers.is_empty() {
        body.receiver = None;
        for (key, field, descriptor) in receivers {
            body.receiver_fields
                .insert(*key, (field.clone(), descriptor.clone()));
        }
        body.this_class = Some(name.to_owned());
        body.this_slot = Some(0);
    }
    for (id, descriptor) in lambda.parameters.iter().zip(descriptors) {
        // An unused parameter (`_`) has no entry in the table.
        if body.names.get(id).map(String::as_str) == Some("_") {
            body.unnamed_parameter(*id, descriptor);
        } else {
            body.parameter(*id, descriptor, start);
        }
    }
    // A Java SAM's platform parameter over a reference value class is a nullable value: its property reads are
    // null-safely boxed and checked (`Code::platform_nullable_value_locals`; derived from kotlinc output, probe
    // `target/probe-15u35g2bcabaab/p1`).
    if lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| sam.origin == kt_front::symbols::Origin::Java)
    {
        for (id, ty) in lambda.parameters.iter().zip(parameters) {
            if let Type::Flexible(lower, _) = ty
                && let Type::Class {
                    id: class_id,
                    nullable: false,
                    ..
                } = lower.as_ref()
                && code::value_class_underlying(class_id).is_some_and(|d| d.starts_with('L'))
            {
                body.platform_nullable_value_locals.insert(*id);
            }
        }
    }
    // A non-null reference parameter is checked on entry, as a parameter of a function is.
    for (id, ty) in lambda.parameters.iter().zip(parameters) {
        let Some((slot, descriptor)) = body.slots.get(id).cloned() else {
            continue;
        };
        // So is a type parameter with a non-null bound (`TARGET : Any`).
        if descriptor.starts_with('L')
            && (matches!(
                ty,
                Type::Class {
                    nullable: false,
                    ..
                }
            ) || (matches!(ty, Type::Param { .. }) && !code::is_nullable(ty)))
        {
            let name = match body.names.get(id).map(String::as_str) {
                Some("_") => "<unused var>".to_owned(),
                Some(name) => name.to_owned(),
                None => String::new(),
            };
            body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            body.insn(Insn::Ldc(Constant::String(name)));
            body.insn(Insn::Method(
                op::INVOKESTATIC,
                INTRINSICS.to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    crate::lambda::lower_body(
        &mut body,
        facades,
        &lambda.body,
        return_descriptor,
        lambda.line,
    )?;
    // The method's counters go back to the caller, which numbers the next copy after them.
    if copy_source.is_some() {
        for (base, count) in std::mem::take(&mut body.top_marker_counts) {
            if base != own_base {
                code.top_marker_counts.insert(base, count);
            }
        }
    }
    // The call-site lines of the copy are committed to the copy's file, as an expansion commits its lines.
    if let Some(lines) = body.copied_lines.take() {
        let mut runs = lines.into_runs();
        if !runs.is_empty() {
            let source = facades.source_id(
                body.file,
                &facades.file_name(code.file),
                facades.facade_of(code.file),
            );
            for run in &mut runs {
                run.source = source;
            }
            facades.commit_runs(body.file, 0, &runs);
        }
    }
    let end = body.new_label();
    body.mark(end);
    let reified = body.reified_marker;
    let reified_enum = body.reified_enum;
    let methods = std::mem::take(&mut body.lambdas);
    let mut invoke = method(
        op::ACC_PUBLIC | op::ACC_FINAL,
        &lambda_method(lambda),
        method_descriptor.to_owned(),
        body,
        end,
        Vec::new(),
        Vec::new(),
    );
    // A parameter's type has its declaration-site wildcards (`List<+TT;>`). A copy's are the owner's,
    // written for its type parameters, with the caller's types put in the signature for its reified
    // ones (`List<+Lorg/http4k/filter/ZipkinTraces;>` though the class is final), as kotlinc remaps the
    // signatures of the class it regenerates.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:doTransform
    let mut generic = String::new();
    for (index, ty) in generic_parameters.iter().enumerate() {
        let original = parameters.get(index).filter(|_| copy_source.is_some());
        generic.push_str(&match original {
            Some(original @ Type::Class { args, .. }) if !args.is_empty() => {
                reified_signature(code, facades, original)?
            }
            _ if matches!(ty, Type::Class { args, .. } if !args.is_empty()) => {
                code::parameter_generic_descriptor(ty, &code.type_names, facades)?
            }
            _ => code::generic_type_signature(ty, &code.type_names)?,
        });
    }
    // The result of a class lambda's `invoke` is the wrapper of a primitive (`invoke(I)Integer`), so its
    // signature is the wrapper too, and the method has no `Signature` of its own (probes `k1`, `k4`).
    let mut ret_signature = code::generic_type_signature(generic_ret, &code.type_names)?;
    if return_descriptor.starts_with('L') && !ret_signature.starts_with('L') {
        ret_signature = boxed(&ret_signature);
    }
    let generic_method = format!("({generic}){ret_signature}");
    if generic_method != method_descriptor {
        invoke.signature = Some(generic_method);
    }
    Ok((invoke, methods, reified, reified_enum))
}

/// The parameter signature of a type of an inline function's lambda in a copy of its class: the owner's
/// signature, its declaration-site wildcards chosen for the reified type parameters, which are then
/// replaced by the caller's types.
fn reified_signature(code: &Code<'_>, facades: &Module<'_>, ty: &Type) -> Result<String, String> {
    let mut scope = code.type_names.clone();
    for (index, (id, _)) in code.reified.iter().enumerate() {
        scope.push((*id, format!("\u{0}{index}")));
    }
    let mut text = code::parameter_generic_descriptor(ty, &scope, facades)?;
    for (index, (_, argument)) in code.reified.iter().enumerate() {
        let replacement = code::generic_type_signature(argument, &code.type_names)?;
        text = text.replace(&format!("T\u{0}{index};"), &replacement);
    }
    Ok(text)
}

/// The instance of a lambda of a public inline function, in a call of it (an expansion of its body): the
/// class the owner made for the lambda with this ordinal, which the call uses (a non-reified one), or of
/// which it makes a copy (a reified one, with the caller's type arguments). None when the owner made no class.
pub fn inline_lambda_instance<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    ordinal: u32,
) -> Result<Option<String>, String> {
    let Some((owner_class, reified)) =
        facades.inline_lambda(&code.callee_owner, &code.callee, ordinal)
    else {
        return Ok(None);
    };
    // A lambda that captures a lambda parameter of the inline function being expanded is copied at the call, as
    // kotlinc regenerates it: the parameter has no field in the copy, its calls inline the lambda the call passes.
    let captures_inline_parameter = lambda.captures.iter().any(
        |capture| matches!(capture, Capture::Local { id, .. } if code.params.contains_key(id)),
    );
    if reified || captures_inline_parameter {
        return lambda_copy(code, facades, lambda, &owner_class, ordinal).map(Some);
    }
    let name = owner_class;
    lambda_interface(lambda, &lambda.ty)?;
    let mut captured = Vec::new();
    for capture in &lambda.captures {
        let Capture::Local { id, .. } = capture else {
            return Ok(None);
        };
        captured.push((*id, code::local_descriptor(code, *id)?));
    }
    if captured.is_empty() {
        code.insn(Insn::Field(
            op::GETSTATIC,
            name.clone(),
            "INSTANCE".to_owned(),
            format!("L{name};"),
        ));
    } else {
        code.insn(Insn::Type(op::NEW, name.clone()));
        code.op(op::DUP);
        for (id, _) in &captured {
            code::load_local(code, *id)?;
        }
        let descriptor = format!(
            "({})V",
            captured
                .iter()
                .map(|(_, descriptor)| descriptor.as_str())
                .collect::<String>()
        );
        code.insn(Insn::Method(
            op::INVOKESPECIAL,
            name.clone(),
            "<init>".to_owned(),
            descriptor,
            false,
        ));
    }
    // The new object is passed as its class: a lambda passed to a generic `add` is not cast to its function
    // interface (derived from kotlinc output, probe `d`: `Bus.subscribe` has `new Bus$subscribe$1; dup; aload_1;
    // invokespecial; invokeinterface List.add` with no `checkcast Function1`).
    Ok(Some(format!("L{name};")))
}
