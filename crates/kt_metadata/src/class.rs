use std::collections::HashMap;

use crate::bit_encoding::encode_bytes;
use crate::package::{
    AliasRef, DEFAULT_FLAGS, FIELD_FUNCTION_TYPE_PARAMETER, FIELD_TYPE_ABBREVIATED_TYPE,
    FIELD_TYPE_ANNOTATION, FIELD_TYPE_ARGUMENT, FIELD_TYPE_PARAMETER_ID, FIELD_TYPE_PARAMETER_NAME,
    FIELD_TYPE_PARAMETER_REIFIED, FIELD_TYPE_PARAMETER_UPPER_BOUND, FunctionSignature,
    LocalDelegatedSignature, MetaAnnotation, TypeArgRef, TypeSignature, ValueParameter,
    abbreviated_type, annotation_message, bound_message, extension_function_annotation,
    local_delegated_message, parameter_flags, return_type_message, type_argument_message,
    type_parameter_message, value_type_message_outer,
};
use crate::proto::Message;
use crate::string_table::StringTable;

// Kotlin: compiler/serialization (ProtoBuf.Class of a class, written by JvmSerializerExtension)

const FIELD_CLASS_FLAGS: u32 = 1;
const FIELD_CLASS_FQ_NAME: u32 = 3;
const FIELD_CLASS_TYPE_PARAMETER: u32 = 5;
const FIELD_TYPE_PARAMETER_VARIANCE: u32 = 4;
/// The `Variance` of an invariant type parameter (`in` is 0, `out` is 1).
const VARIANCE_INVARIANT: i32 = 2;
const FIELD_CLASS_COMPANION_OBJECT_NAME: u32 = 4;
const FIELD_CLASS_SUPERTYPE: u32 = 6;
const FIELD_CLASS_NESTED_CLASS_NAME: u32 = 7;
const FIELD_CLASS_CONSTRUCTOR: u32 = 8;
const FIELD_CLASS_FUNCTION: u32 = 9;
const FIELD_CLASS_PROPERTY: u32 = 10;
const FIELD_CONSTRUCTOR_FLAGS: u32 = 1;
const FIELD_CONSTRUCTOR_VALUE_PARAMETER: u32 = 2;
const FIELD_CONSTRUCTOR_ANNOTATION: u32 = 3;
const FIELD_CLASS_SEALED_SUBCLASS: u32 = 16;
const FIELD_CLASS_ENUM_ENTRY: u32 = 13;
const FIELD_CLASS_JVM_FLAGS: u32 = 104;
const FIELD_CLASS_INLINE_UNDERLYING_PROPERTY: u32 = 17;
const FIELD_CLASS_ANNOTATION: u32 = 25;
const FIELD_ENUM_ENTRY_NAME: u32 = 1;
const FIELD_CONSTRUCTOR_SIGNATURE: u32 = 100;
/// The module name, written only when it is not the default `main`.
const FIELD_MODULE_NAME: u32 = 101;
const FIELD_CLASS_LOCAL_VARIABLE: u32 = 102;
const FIELD_METHOD_SIGNATURE_NAME: u32 = 1;
const FIELD_METHOD_SIGNATURE_DESC: u32 = 2;
const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_JVM_SIGNATURE: u32 = 100;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_FUNCTION_RECEIVER_TYPE: u32 = 5;
const FIELD_FUNCTION_ANNOTATION: u32 = 12;
const FIELD_FUNCTION_VALUE_PARAMETER: u32 = 6;
const FIELD_FUNCTION_FLAGS: u32 = 9;
const FIELD_FUNCTION_VERSION_REQUIREMENT: u32 = 31;
const FIELD_CLASS_VERSION_TABLE: u32 = 32;
const FIELD_VALUE_PARAMETER_VARARG_ELEMENT_TYPE: u32 = 4;
const FIELD_VALUE_PARAMETER_FLAGS: u32 = 1;
const FIELD_PROPERTY_NAME: u32 = 2;
const FIELD_PROPERTY_RECEIVER_TYPE: u32 = 5;
const FIELD_PROPERTY_TYPE_PARAMETER: u32 = 4;
const FIELD_PROPERTY_RETURN_TYPE: u32 = 3;
const FIELD_PROPERTY_SIGNATURE: u32 = 100;
const FIELD_PROPERTY_JVM_FLAGS: u32 = 101;
const FIELD_PROPERTY_BACKING_FIELD_ANNOTATION: u32 = 34;
const FIELD_PROPERTY_FLAGS: u32 = 11;
const FIELD_PROPERTY_GETTER_FLAGS: u32 = 7;
const FIELD_PROPERTY_SETTER_FLAGS: u32 = 8;
const FIELD_PROPERTY_SETTER_PARAMETER: u32 = 6;
const FIELD_PROPERTY_SIGNATURE_FIELD: u32 = 1;
const FIELD_PROPERTY_SIGNATURE_GETTER: u32 = 3;
const FIELD_PROPERTY_SIGNATURE_SETTER: u32 = 4;
const FIELD_PROPERTY_SIGNATURE_SYNTHETIC: u32 = 2;
const FIELD_PROPERTY_SIGNATURE_DELEGATE_METHOD: u32 = 5;
const FIELD_PROPERTY_ANNOTATION: u32 = 14;
const FIELD_TYPE_CLASS_NAME: u32 = 6;
const FIELD_TYPE_OUTER_TYPE: u32 = 10;
const FIELD_TYPE_NULLABLE: u32 = 3;
const FIELD_VALUE_PARAMETER_NAME: u32 = 2;
const FIELD_VALUE_PARAMETER_TYPE: u32 = 3;

/// The modality of a sealed class, which the class flags record.
pub const SEALED_MODALITY: i32 = 3 << 4;
/// The visibility of a protected constructor, which a sealed class's constructor is in the metadata.
pub const PROTECTED_VISIBILITY: i32 = 2 << 1;

/// The visibility of a private constructor, which an `object` has.
pub const PRIVATE_VISIBILITY: i32 = 1 << 1;

/// The class kind of an `object`, in the flags of its class.
pub const OBJECT_KIND: i32 = 5 << 6;

/// The class kind of an `enum class`, in the flags of its class.
pub const ENUM_KIND: i32 = 2 << 6;

/// The class kind of a companion object, in the flags of its class.
pub const COMPANION_KIND: i32 = 6 << 6;

/// The class kind of an interface, in the flags of its class.
pub const INTERFACE_KIND: i32 = 1 << 6;

/// The class kind of an annotation class, in the flags of its class (`ClassKind.ANNOTATION_CLASS`, 4).
pub const ANNOTATION_KIND: i32 = 4 << 6;

/// The JVM class flags of an interface without default bodies, which kotlinc writes as the class's
/// `jvm_class_flags` extension: compiled in JVM default mode, and in compatibility mode.
pub const INTERFACE_JVM_FLAGS: i32 = 3;

/// The abstract modality, in the flags of a class or of an abstract function.
pub const ABSTRACT_MODALITY: i32 = 2 << 4;

/// The flag of an enum class that lists its entries, which kotlinc sets with the enum kind.
pub const ENUM_HAS_ENTRIES: i32 = 1 << 15;

/// The `IS_FUN_INTERFACE` flag of a `fun interface` (`Flags.IS_FUN_INTERFACE`, bit 14).
pub const FUN_INTERFACE: i32 = 1 << 14;

/// The primary constructor of a class: its value parameters and its JVM descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorSignature {
    pub parameters: Vec<ValueParameter>,
    /// The type arguments of the outer class of each parameter that is an inner class type, by index
    /// (empty, or one entry per parameter) (row 15u20j1d).
    pub parameter_outer_arguments: Vec<Vec<TypeArgRef>>,
    pub descriptor: String,
    /// The JVM name of the constructor when it is not `<init>`, such as `constructor-impl` for a
    /// value class.
    pub jvm_name: Option<String>,
    /// The flags of the constructor: its visibility. kotlinc leaves out the default.
    pub flags: i32,
    /// The annotations on the constructor, such as `kotlin/jvm/JvmOverloads`, written only when
    /// they are not empty (with the `hasAnnotations` flag bit).
    pub annotations: Vec<MetaAnnotation>,
}

/// A property with a backing field and a getter, as the metadata describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertySignature {
    /// A constructor property of an enum: kotlinc numbers it before the enum entries, while the other
    /// properties come after them with the body members.
    pub enum_constructor: bool,
    /// The id of the property's first type parameter: the class's type parameters are numbered before it
    /// (`X` of `class Holder<X>` is 0, the `T` of `val <T> List<T>.m` is 1; probe `pn`, kotlinc output).
    pub type_parameter_offset: u32,
    /// The type is a JDK member's enhanced result: its type arguments carry `EnhancedNullability`.
    pub enhanced: bool,
    /// The source line of the property's declaration, which orders its strings among the members
    /// (0 for a constructor property, which comes first).
    pub declared: u32,
    /// The position of the declaration within its file, which orders the members of one line.
    pub order: u32,
    /// Whether the property has a backing field, which its JVM signature names.
    pub has_field: bool,
    /// The name of the backing field, when it is not the property's (`payload$delegate`).
    pub field_name: Option<String>,
    /// The synthetic `getX$delegate` method's name and descriptor, for a delegate that is another property's field
    /// (`by data`), which has no field of its own (row 15r44a1a3a).
    pub delegate_method: Option<(String, String)>,
    /// The getter's flags when the getter is written (not the default), such as `70` for a public
    /// getter that is not the default; 0 for the default getter.
    pub getter_flags: i32,
    /// The setter's flags when the setter is not the default, such as `66` for a `private set` (the
    /// notDefault bit and the setter's visibility); 0 for the default setter or no setter.
    pub setter_flags: i32,
    /// Whether the accessors' flags are written even when they are 0: kotlinc writes the `0` of an `internal`
    /// `@JvmStatic` companion property's getter and setter explicitly (derived from kotlinc output, probe `b1`).
    pub explicit_accessor_flags: bool,
    /// The name of the setter's parameter when the setter is not the default, so the parameter (with the
    /// property's type) is written: `value` for a `private set`, the setter's own name for a setter with a body.
    pub setter_parameter: Option<String>,
    /// The type arguments of the property's type, such as `kotlin/String` in `List<String>`.
    pub arguments: Vec<TypeArgRef>,
    /// The type arguments of the outer class of the property's type, when it is an inner class of a generic
    /// class (`Outer<U>` of `Outer<U>.In`), written in its `outer_type` (row 15u20j1b).
    pub outer_arguments: Vec<TypeArgRef>,
    /// The name of the type parameter that the property's type is, when it is one.
    pub type_parameter: Option<crate::package::TypeParamRef>,
    /// The JVM descriptor of the field, when it is not the one the type gives (a type parameter's
    /// erasure, `Ljava/lang/Object;`).
    pub field_descriptor: Option<String>,
    /// The flags of the property, when they are not the public default (`518`): a private property
    /// has `514`, and 0 means the default.
    pub flags: i32,
    pub name: String,
    /// JVM internal name of the property type, such as `kotlin/String`.
    pub class_name: String,
    pub nullable: bool,
    pub alias: Option<AliasRef>,
    pub extension: bool,
    /// The receiver of an extension property (`String` of `val String.twice`), written as `receiver_type` (field 5),
    /// after the return type (derived from kotlinc output, probe `f1`, row 15r44a5f).
    pub receiver: Option<ValueParameter>,
    /// The type arguments of the outer class of the receiver when it is an inner class of a generic class
    /// (`Outer<String>` of `Outer<String>.In`), written in its `outer_type` (row 15u20j1e1).
    pub receiver_outer_arguments: Vec<TypeArgRef>,
    /// Backing-field annotations, such as `kotlin/jvm/JvmField` (field 34).
    pub backing_field_annotations: Vec<MetaAnnotation>,
    /// A platform type (`ThreadLocal<MessageDigest!>!`), written whole in place of the class, its
    /// nullability and its arguments: the lower bound, the upper bound, then the capabilities.
    pub flexible: Option<TypeArgRef>,
    /// JVM property flags (field 101), such as `1` (`IS_MOVED_FROM_INTERFACE_COMPANION`).
    pub jvm_flags: i32,
    pub getter_name: String,
    pub getter_descriptor: String,
    /// The setter of a `var` that has one (`setX`), and its descriptor; empty when there is none.
    pub setter_name: String,
    pub setter_descriptor: String,
    /// The annotations on the property, such as `kotlin/jvm/JvmStatic` (`Property.annotation`, field 14).
    pub annotations: Vec<MetaAnnotation>,
    /// The synthetic `getX$annotations()V` method that holds the annotations, named by the getter's
    /// name (`JvmPropertySignature.synthetic_method`, field 2); `None` when there is none.
    pub synthetic_method: Option<String>,
    /// The type parameters of a member extension property (`T` of `val <T> List<T>.middle`), written after the
    /// return type (`Property.type_parameter`, field 4), as a top-level property's are.
    pub type_parameters: Vec<crate::package::TypeParameterSignature>,
}

/// Encodes the `Class` message of a class with the given superclass, which is `kotlin/Any` for a
/// class that extends nothing. Returns the `d1` and `d2` strings of `kotlin.Metadata`.
///
/// Strings are numbered in the order kotlinc requests them: the constructor, then the properties,
/// then the functions, then the companion object's name. The messages themselves are written in
/// field-number order.
/// The `Property` message of a property, numbering its strings.
fn property_type_message(strings: &mut StringTable, property: &PropertySignature) -> Message {
    match &property.type_parameter {
        _ if property.flexible.is_some() => crate::package::argument_type_message(
            strings,
            property.flexible.as_ref().expect("checked"),
            false,
        ),
        Some(reference) => {
            let mut ty = Message::new();
            if property.nullable {
                ty.int32(FIELD_TYPE_NULLABLE, 1);
            }
            type_parameter_message(&mut ty, strings, reference);
            ty
        }
        None => {
            let mut ty = Message::new();
            if property.nullable {
                ty.int32(FIELD_TYPE_NULLABLE, 1);
            }
            let class_name = strings.class_name_index(&property.class_name);
            for argument in &property.arguments {
                // Kotlin: core/metadata.jvm (JvmSerializerExtension): an enhanced result's type
                // arguments carry `EnhancedNullability` (derived from kotlinc output: the outer
                // `Optional` has none, its `String` argument has the annotation).
                let type_argument = if property.enhanced {
                    crate::package::enhanced_type_argument_message(strings, argument)
                } else {
                    type_argument_message(strings, argument)
                };
                ty.message(FIELD_TYPE_ARGUMENT, type_argument);
            }
            ty.int32(FIELD_TYPE_CLASS_NAME, class_name);
            if let Some(outer) = crate::package::outer_type_message(
                strings,
                &property.class_name,
                &property.outer_arguments,
            ) {
                ty.message(FIELD_TYPE_OUTER_TYPE, outer);
            }
            if property.extension {
                ty.message(
                    FIELD_TYPE_ANNOTATION,
                    extension_function_annotation(strings),
                );
            }
            if let Some(alias) = &property.alias {
                ty.message(
                    FIELD_TYPE_ABBREVIATED_TYPE,
                    abbreviated_type(strings, alias),
                );
            }
            ty
        }
    }
}

/// The `Property` message of a property, numbering its strings. A non-default setter's `value` parameter
/// is numbered before the property's name (kotlinc's `propertyProto` serializes the setter first).
/// Kotlin: compiler/serialization/src/org/jetbrains/kotlin/serialization/DescriptorSerializer.kt:propertyProto
fn property_message(strings: &mut StringTable, property: &PropertySignature) -> Message {
    let mut message = Message::new();
    // A setter's `value` of a type parameter (`var <T> List<T>.lastT: T`) is typed by the `T` that the name and the
    // return type number after it: kotlinc numbers `value`, `lastT`, `T` (derived from kotlinc output, probe `v1`).
    // Any other type is numbered before the name, as before.
    // The `value` of such a setter is written by the type parameter's id (`Class`), not by its name (`7` of the
    // parameter, kotlinc output, probe `v1`).
    let own_parameter = match &property.type_parameter {
        Some(crate::package::TypeParamRef::Name(name)) => property
            .type_parameters
            .iter()
            .position(|parameter| &parameter.name == name),
        _ => None,
    };
    let deferred_value_type = own_parameter.is_some();
    let mut setter_value = property.setter_parameter.as_ref().map(|name| {
        let mut value = Message::new();
        value.int32(FIELD_VALUE_PARAMETER_NAME, strings.string_index(name));
        if !deferred_value_type {
            value.message(
                FIELD_VALUE_PARAMETER_TYPE,
                property_type_message(strings, property),
            );
        }
        value
    });
    message.int32(FIELD_PROPERTY_NAME, strings.string_index(&property.name));
    message.message(
        FIELD_PROPERTY_RETURN_TYPE,
        property_type_message(strings, property),
    );
    if let Some(mut value) = setter_value.take() {
        if let Some(index) = own_parameter {
            let mut ty = Message::new();
            if property.nullable {
                ty.int32(FIELD_TYPE_NULLABLE, 1);
            }
            let id = property.type_parameter_offset as i32 + index as i32;
            crate::package::type_parameter_message(
                &mut ty,
                strings,
                &crate::package::TypeParamRef::Class(id),
            );
            value.message(FIELD_VALUE_PARAMETER_TYPE, ty);
        }
        message.message(FIELD_PROPERTY_SETTER_PARAMETER, value);
    }
    // Kotlin: core/metadata/src/metadata.proto:Property.type_parameter (field 4), numbered after the return type.
    for (index, parameter) in property.type_parameters.iter().enumerate() {
        let mut type_parameter = Message::new();
        let id = property.type_parameter_offset as usize + index;
        type_parameter.int32(FIELD_TYPE_PARAMETER_ID, id as i32);
        type_parameter.int32(
            FIELD_TYPE_PARAMETER_NAME,
            strings.string_index(&parameter.name),
        );
        for bound in &parameter.upper_bounds {
            type_parameter.message(
                FIELD_TYPE_PARAMETER_UPPER_BOUND,
                bound_message(strings, bound),
            );
        }
        message.message(FIELD_PROPERTY_TYPE_PARAMETER, type_parameter);
    }
    // The receiver's `outer_type` carries the outer type's arguments (derived from kotlinc output, probe `proprecv`
    // of row 15u20j1e1: `Outer<String>.In` writes `outer_type` `Outer<String>`), as a function's receiver does.
    if let Some(receiver) = &property.receiver {
        message.message(
            FIELD_PROPERTY_RECEIVER_TYPE,
            value_type_message_outer(strings, receiver, &property.receiver_outer_arguments),
        );
    }
    if property.getter_flags != 0 || property.explicit_accessor_flags {
        message.int32(FIELD_PROPERTY_GETTER_FLAGS, property.getter_flags);
    }
    // A `@JvmField` var has no setter method, but its setter flags are written even when they are `0` (`internal`;
    // derived from kotlinc output, probes `p9`, `p10`). The `kotlin/jvm/JvmField` backing annotation marks it.
    let jvm_var = !property.backing_field_annotations.is_empty() && property.flags & (1 << 8) != 0;
    if property.setter_flags != 0
        || (property.explicit_accessor_flags && (!property.setter_name.is_empty() || jvm_var))
    {
        message.int32(FIELD_PROPERTY_SETTER_FLAGS, property.setter_flags);
    }
    if property.flags != 0 {
        message.int32(FIELD_PROPERTY_FLAGS, property.flags);
    }
    // The getter's names are numbered before the field's, as kotlinc numbers them.
    // A private property has no getter, which its metadata does not name.
    // The synthetic method of the annotations is numbered before the getter, as kotlinc numbers it.
    let synthetic = property
        .synthetic_method
        .as_ref()
        .map(|name| method_signature(strings, name, "()V"));
    // A delegate that is another property's field (`by data`) has a synthetic `getX$delegate(C)` instead of a field of its
    // own, numbered before the getter's names (derived from kotlinc output, probe `m1`; `package.rs` numbers it the same way).
    let delegate_method = property
        .delegate_method
        .as_ref()
        .map(|(name, descriptor)| method_signature(strings, name, descriptor));
    let getter = (!property.getter_name.is_empty())
        .then(|| method_signature(strings, &property.getter_name, &property.getter_descriptor));
    // The setter's names are numbered after the getter's, before the field's.
    let setter = (!property.setter_name.is_empty())
        .then(|| method_signature(strings, &property.setter_name, &property.setter_descriptor));
    // The field's name is the property's, which kotlinc leaves out. A delegate's field (`name$delegate`) is numbered
    // before the annotations (derived from kotlinc output, fixture `jvmstaticdel15r44a5b1`).
    let field = match &property.field_descriptor {
        Some(descriptor) => {
            let mut field = Message::new();
            if let Some(name) = &property.field_name {
                field.int32(FIELD_METHOD_SIGNATURE_NAME, strings.string_index(name));
            }
            field.int32(
                FIELD_METHOD_SIGNATURE_DESC,
                strings.string_index(descriptor),
            );
            field
        }
        None => Message::new(),
    };
    // The backing-field annotations (field 34) are numbered after the field's name and descriptor, before the
    // property's annotations. Derived from kotlinc output (probes `a`-`e` of row 15r44a5g1b1b2: `x`, `""`,
    // `Ljava/lang/Integer;`, `Lkotlin/jvm/JvmField;`; upstream `JvmSerializerExtension` not fetched, no network).
    for annotation in &property.backing_field_annotations {
        message.message(
            FIELD_PROPERTY_BACKING_FIELD_ANNOTATION,
            annotation_message(strings, annotation),
        );
    }
    // The annotations are numbered after the setter and the field, and written in field 14 (sorted by the field number).
    for annotation in &property.annotations {
        message.message(
            FIELD_PROPERTY_ANNOTATION,
            annotation_message(strings, annotation),
        );
    }
    let mut jvm = Message::new();
    if property.has_field {
        jvm.message(FIELD_PROPERTY_SIGNATURE_FIELD, field);
    }
    if let Some(getter) = getter {
        jvm.message(FIELD_PROPERTY_SIGNATURE_GETTER, getter);
    }
    if let Some(setter) = setter {
        jvm.message(FIELD_PROPERTY_SIGNATURE_SETTER, setter);
    }
    if let Some(synthetic) = synthetic {
        jvm.message(FIELD_PROPERTY_SIGNATURE_SYNTHETIC, synthetic);
    }
    if let Some(method) = delegate_method {
        jvm.message(FIELD_PROPERTY_SIGNATURE_DELEGATE_METHOD, method);
    }
    message.message(FIELD_PROPERTY_SIGNATURE, jvm);
    if property.jvm_flags != 0 {
        message.int32(FIELD_PROPERTY_JVM_FLAGS, property.jvm_flags);
    }
    message
}

/// The `Constructor` message of a constructor, numbering its strings.
fn constructor_message(strings: &mut StringTable, constructor: &ConstructorSignature) -> Message {
    let mut message = Message::new();
    // The flag `hasAnnotations` (bit 0) is set when the constructor has annotations.
    let flags = if constructor.annotations.is_empty() {
        constructor.flags
    } else {
        constructor.flags | 1
    };
    if flags != DEFAULT_FLAGS {
        message.int32(FIELD_CONSTRUCTOR_FLAGS, flags);
    }
    for (index, parameter) in constructor.parameters.iter().enumerate() {
        let outer = constructor
            .parameter_outer_arguments
            .get(index)
            .map_or(&[][..], Vec::as_slice);
        let value = value_parameter(strings, parameter, outer);
        message.message(FIELD_CONSTRUCTOR_VALUE_PARAMETER, value);
    }
    // A constructor with no JVM method (an annotation class's, which has no `<init>`, derived from kotlinc
    // output: `B\u0000` in `Mark`'s `d1`, no `<init>` in `d2`) has no signature.
    let signature = if constructor.descriptor.is_empty() {
        None
    } else {
        let name = constructor.jvm_name.as_deref().unwrap_or("<init>");
        Some(method_signature(strings, name, &constructor.descriptor))
    };
    // The annotations are numbered after the signature, as kotlinc requests them.
    for annotation in &constructor.annotations {
        let value = annotation_message(strings, annotation);
        message.message(FIELD_CONSTRUCTOR_ANNOTATION, value);
    }
    if let Some(signature) = signature {
        message.message(FIELD_CONSTRUCTOR_SIGNATURE, signature);
    }
    message
}

/// The `Function` message of a function, numbering its strings.
fn function_message(
    strings: &mut StringTable,
    function: &FunctionSignature,
    definitely_not_null_index: i32,
) -> Message {
    let mut message = Message::new();
    message.int32(FIELD_FUNCTION_NAME, strings.string_index(&function.name));
    message.message(
        FIELD_FUNCTION_RETURN_TYPE,
        return_type_message(strings, function),
    );
    // The type parameters follow the return type, each with its name and its bounds, as the file's
    // functions write them.
    for (index, parameter) in function.type_parameters.iter().enumerate() {
        let mut type_parameter = Message::new();
        let id = function.type_parameter_offset as usize + index;
        type_parameter.int32(FIELD_TYPE_PARAMETER_ID, id as i32);
        type_parameter.int32(
            FIELD_TYPE_PARAMETER_NAME,
            strings.string_index(&parameter.name),
        );
        if parameter.reified {
            type_parameter.int32(FIELD_TYPE_PARAMETER_REIFIED, 1);
        }
        for bound in &parameter.upper_bounds {
            let ty = bound_message(strings, bound);
            type_parameter.message(FIELD_TYPE_PARAMETER_UPPER_BOUND, ty);
        }
        message.message(FIELD_FUNCTION_TYPE_PARAMETER, type_parameter);
    }
    if let Some(receiver) = &function.receiver {
        let receiver_type =
            value_type_message_outer(strings, receiver, &function.receiver_outer_arguments);
        message.message(FIELD_FUNCTION_RECEIVER_TYPE, receiver_type);
    }
    for (index, parameter) in function.parameters.iter().enumerate() {
        let outer = function
            .parameter_outer_arguments
            .get(index)
            .map_or(&[][..], Vec::as_slice);
        let value = value_parameter(strings, parameter, outer);
        message.message(FIELD_FUNCTION_VALUE_PARAMETER, value);
    }
    // The flag `hasAnnotations` (bit 0) is set when the function has annotations.
    let flags = if function.annotations.is_empty() {
        function.flags
    } else {
        function.flags | 1
    };
    if flags != DEFAULT_FLAGS {
        message.int32(FIELD_FUNCTION_FLAGS, flags);
    }
    if function.jvm_name.is_some() || function.jvm_descriptor.is_some() {
        let mut signature = Message::new();
        if let Some(name) = &function.jvm_name {
            signature.int32(FIELD_METHOD_SIGNATURE_NAME, strings.string_index(name));
        }
        if let Some(descriptor) = &function.jvm_descriptor {
            signature.int32(
                FIELD_METHOD_SIGNATURE_DESC,
                strings.string_index(descriptor),
            );
        }
        message.message(FIELD_FUNCTION_JVM_SIGNATURE, signature);
    }
    for annotation in &function.annotations {
        let value = crate::package::annotation_message(strings, annotation);
        message.message(FIELD_FUNCTION_ANNOTATION, value);
    }
    // An inline function with a function type parameter requires the version 1.1 of the compiler, as kotlinc marks it.
    if function.version_requirement {
        message.int32(FIELD_FUNCTION_VERSION_REQUIREMENT, 0);
    }
    if function.definitely_not_null {
        message.int32(
            FIELD_FUNCTION_VERSION_REQUIREMENT,
            definitely_not_null_index,
        );
    }
    message
}

#[allow(clippy::too_many_arguments)]
pub fn encode_class(
    internal_name: &str,
    class_flags: i32,
    superclass: &str,
    superclass_arguments: &[TypeArgRef],
    superclass_alias: Option<&AliasRef>,
    // The outer class of an inner superclass, written as the supertype's outer type (`open inner class A` of `Outer`),
    // with the outer type's arguments first (`Outer<String>.In`, probe `sup`).
    superclass_outer: Option<(&str, &[TypeArgRef])>,
    // The superclass is a local class of a function (the superclass of an anonymous object of a local class):
    // its name is a plain local name (`StringTable::local_superclass_name_index`).
    superclass_local: bool,
    interfaces: &[(String, Vec<TypeArgRef>, Option<AliasRef>)],
    // How many of the interfaces are declared before the superclass: the supertypes are written in
    // declaration order (`class A : I1, Base(), I2` lists `I1`, `Base`, `I2`).
    interfaces_before_superclass: usize,
    constructor: Option<&ConstructorSignature>,
    secondary_constructors: &[ConstructorSignature],
    properties: &[PropertySignature],
    functions: &[FunctionSignature],
    sealed_subclasses: &[String],
    enum_entries: &[String],
    companion_object: Option<&str>,
    nested: &[String],
    module_name: Option<&str>,
    jvm_class_flags: i32,
    local: bool,
    type_parameters: &[(String, i32, Vec<TypeSignature>)],
    value_property: Option<&str>,
    annotations: &[MetaAnnotation],
    // The outer class of each inner class of the module, which a type of an inner class is written with.
    outers: &HashMap<String, String>,
    // The id of the first type parameter: an inner class's own parameters come after the outer class's, which
    // kotlinc numbers first (`V` is `TP#1` after `U` in `Outer<U>.Wrap<V>`, probe `u5b`). Zero otherwise.
    type_parameter_base: i32,
    // The local delegated properties of the member functions (`class_local_variable`, field 102), in order.
    local_delegates: &[LocalDelegatedSignature],
) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::with_outers(outers);
    let mut class = Message::new();
    let class_flags = if annotations.is_empty() {
        class_flags
    } else {
        class_flags | 1
    };
    if class_flags != DEFAULT_FLAGS {
        class.int32(FIELD_CLASS_FLAGS, class_flags);
    }
    // A nested class is named by its class id (`LMode$Memory;`); a local class keeps its plain name.
    let fq_name = if local {
        strings.local_class_name_index(internal_name)
    } else {
        strings.nested_class_index(internal_name)
    };
    class.int32(FIELD_CLASS_FQ_NAME, fq_name);
    // A local class names itself in the string table's local names first, before its supertypes name theirs
    // (`[0, 1]` for `P2Kt$g$S : P2Kt$g$O`, derived from kotlinc output, probe `p2`; row 15h258b).
    if local && !strings.local_names.contains(&fq_name) {
        strings.local_names.push(fq_name);
    }
    for (id, (name, variance, bounds)) in type_parameters.iter().enumerate() {
        let mut parameter = Message::new();
        parameter.int32(FIELD_TYPE_PARAMETER_ID, type_parameter_base + id as i32);
        parameter.int32(FIELD_TYPE_PARAMETER_NAME, strings.string_index(name));
        // The variance is written unless it is invariant, which is the default (`2`).
        if *variance != VARIANCE_INVARIANT {
            parameter.int32(FIELD_TYPE_PARAMETER_VARIANCE, *variance);
        }
        for bound in bounds {
            let ty = bound_message(&mut strings, bound);
            parameter.message(FIELD_TYPE_PARAMETER_UPPER_BOUND, ty);
        }
        class.message(FIELD_CLASS_TYPE_PARAMETER, parameter);
    }
    // A class with interfaces and no superclass has no `Any` supertype: kotlinc lists the interfaces.
    let (interfaces_first, interfaces_after) =
        interfaces.split_at(interfaces_before_superclass.min(interfaces.len()));
    let push_interface =
        |class: &mut Message,
         strings: &mut StringTable,
         (interface, arguments, alias): &(String, Vec<TypeArgRef>, Option<AliasRef>)| {
            let mut supertype = Message::new();
            let interface_index = strings.class_name_index(interface);
            for argument in arguments {
                let type_argument = type_argument_message(strings, argument);
                supertype.message(FIELD_TYPE_ARGUMENT, type_argument);
            }
            supertype.int32(FIELD_TYPE_CLASS_NAME, interface_index);
            if let Some(alias) = alias {
                supertype.message(
                    FIELD_TYPE_ABBREVIATED_TYPE,
                    abbreviated_type(strings, alias),
                );
            }
            class.message(FIELD_CLASS_SUPERTYPE, supertype);
        };
    for interface in interfaces_first {
        push_interface(&mut class, &mut strings, interface);
    }
    if superclass != "kotlin/Any" || interfaces.is_empty() {
        let mut supertype = Message::new();
        let superclass_index = if superclass_local {
            strings.local_superclass_name_index(superclass)
        } else {
            strings.class_name_index(superclass)
        };
        for argument in superclass_arguments {
            let type_argument = type_argument_message(&mut strings, argument);
            supertype.message(FIELD_TYPE_ARGUMENT, type_argument);
        }
        supertype.int32(FIELD_TYPE_CLASS_NAME, superclass_index);
        if let Some((outer, outer_arguments)) = superclass_outer {
            // Derived from kotlinc output (probe `e1`, `inner class B : A(5)`: the supertype's `outer_type` is `Outer`).
            // The outer class is numbered before its arguments' strings, as `outer_type_message` does (probe `sup`).
            let mut outer_type = Message::new();
            let outer_index = strings.class_name_index(outer);
            for argument in outer_arguments {
                let type_argument = type_argument_message(&mut strings, argument);
                outer_type.message(FIELD_TYPE_ARGUMENT, type_argument);
            }
            outer_type.int32(FIELD_TYPE_CLASS_NAME, outer_index);
            supertype.message(FIELD_TYPE_OUTER_TYPE, outer_type);
        }
        if let Some(alias) = superclass_alias {
            supertype.message(
                FIELD_TYPE_ABBREVIATED_TYPE,
                abbreviated_type(&mut strings, alias),
            );
        }
        class.message(FIELD_CLASS_SUPERTYPE, supertype);
    }
    for interface in interfaces_after {
        push_interface(&mut class, &mut strings, interface);
    }

    let primary_message =
        constructor.map(|constructor| constructor_message(&mut strings, constructor));
    let secondary_messages: Vec<Message> = secondary_constructors
        .iter()
        .map(|constructor| constructor_message(&mut strings, constructor))
        .collect();

    // When an enum has constructor properties (declared on the class header), kotlinc numbers those
    // properties BEFORE the enum entries, and then numbers the enum entries before the body members.
    // Members of one line are ordered by their position in the file (`order`), as kotlinc's
    // `declared` list is in declaration order (`declarations` of the class).
    let mut members: Vec<(u32, u32, u8, usize)> = properties
        .iter()
        .enumerate()
        .map(|(index, property)| (property.declared, property.order, 0, index))
        .chain(
            functions
                .iter()
                .enumerate()
                .map(|(index, function)| (function.declared, function.order, 1, index)),
        )
        .collect();
    // The members that the class does not declare (`declared == u32::MAX`: the members of `Any` of
    // a data class, the delegated members) come after the declared ones, the functions first.
    // Kotlin: compiler/fir/fir-serialization/src/org/jetbrains/kotlin/fir/serialization/FirElementSerializer.kt:collectDeclarations
    // (`nonDeclared.sortedWith(FirCallableDeclarationComparator)`, a function before a property).
    members.sort_by_key(|(declared, order, kind, _)| {
        (
            *declared,
            *order,
            if *declared == u32::MAX {
                1 - *kind
            } else {
                *kind
            },
        )
    });
    let mut property_messages = Vec::with_capacity(properties.len());
    let mut function_messages = Vec::with_capacity(functions.len());
    let (inline_any, _) = crate::package::version_requirements_used(functions);
    let definitely_not_null_index = i32::from(inline_any);
    let entry_messages: Vec<Message> = if enum_entries.is_empty() {
        for (_, _, kind, index) in members {
            if kind == 0 {
                property_messages.push(property_message(&mut strings, &properties[index]));
            } else {
                function_messages.push(function_message(
                    &mut strings,
                    &functions[index],
                    definitely_not_null_index,
                ));
            }
        }
        Vec::new()
    } else {
        for (_, _, kind, index) in &members {
            if *kind == 0 && properties[*index].enum_constructor {
                property_messages.push(property_message(&mut strings, &properties[*index]));
            }
        }
        let entries = enum_entries
            .iter()
            .map(|entry| {
                let mut message = Message::new();
                message.int32(FIELD_ENUM_ENTRY_NAME, strings.string_index(entry));
                message
            })
            .collect();
        // The body members (body properties and functions) come after the entries, in declaration order
        // (derived from kotlinc output: `enumbody15u14b15b`, `zz` after `A` and `B`).
        for (_, _, kind, index) in &members {
            if *kind == 0 && !properties[*index].enum_constructor {
                property_messages.push(property_message(&mut strings, &properties[*index]));
            } else if *kind == 1 {
                function_messages.push(function_message(
                    &mut strings,
                    &functions[*index],
                    definitely_not_null_index,
                ));
            }
        }
        entries
    };

    if let Some(message) = primary_message {
        class.message(FIELD_CLASS_CONSTRUCTOR, message);
    }
    for message in secondary_messages {
        class.message(FIELD_CLASS_CONSTRUCTOR, message);
    }
    for message in function_messages {
        class.message(FIELD_CLASS_FUNCTION, message);
    }
    // The version requirement of an inline function with a function type parameter is in the class's table.
    let (inline_any, dnn_any) = crate::package::version_requirements_used(functions);
    if inline_any || dnn_any {
        class.message(
            FIELD_CLASS_VERSION_TABLE,
            crate::package::version_requirement_table(inline_any, dnn_any),
        );
    }
    for message in property_messages {
        class.message(FIELD_CLASS_PROPERTY, message);
    }
    for message in entry_messages {
        class.message(FIELD_CLASS_ENUM_ENTRY, message);
    }
    // The nested classes are numbered first, in declaration order, so the companion's name (which is
    // one of them) keeps its place in that list (`Tree`: `Node`, `Builder`, `Companion`, probe c03).
    let nested_indices: Vec<i32> = nested
        .iter()
        .map(|name| strings.string_index(name))
        .collect();
    if let Some(name) = companion_object {
        let index = strings.string_index(name);
        class.int32(FIELD_CLASS_COMPANION_OBJECT_NAME, index);
    }
    if !nested.is_empty() {
        class.packed_int32s(FIELD_CLASS_NESTED_CLASS_NAME, &nested_indices);
    }
    if !sealed_subclasses.is_empty() {
        let indices: Vec<i32> = sealed_subclasses
            .iter()
            .map(|name| strings.nested_class_index(name))
            .collect();
        class.packed_int32s(FIELD_CLASS_SEALED_SUBCLASS, &indices);
    }
    // The class's `class_local_variable` (JvmProtoBuf, field 102 of Class): derived from kotlinc 2.4.21 output
    // (`K` of `lazymember15u35a2`), with the same message as the file facade's `local_delegated_property`.
    for local in local_delegates {
        class.message(
            FIELD_CLASS_LOCAL_VARIABLE,
            local_delegated_message(&mut strings, local),
        );
    }
    if let Some(module) = module_name {
        class.int32(FIELD_MODULE_NAME, strings.string_index(module));
    }
    if jvm_class_flags != 0 {
        class.int32(FIELD_CLASS_JVM_FLAGS, jvm_class_flags);
    }
    // The underlying property of a value class, and its class annotations (`JvmInline`).
    if let Some(property) = value_property {
        class.int32(
            FIELD_CLASS_INLINE_UNDERLYING_PROPERTY,
            strings.string_index(property),
        );
    }
    for annotation in annotations {
        class.message(
            FIELD_CLASS_ANNOTATION,
            annotation_message(&mut strings, annotation),
        );
    }
    let mut data = strings.serialize_records();
    data.extend(class.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}

fn value_parameter(
    strings: &mut StringTable,
    parameter: &ValueParameter,
    outer_arguments: &[TypeArgRef],
) -> Message {
    let mut value = Message::new();
    let flags = parameter_flags(parameter);
    if flags != 0 {
        value.int32(FIELD_VALUE_PARAMETER_FLAGS, flags);
    }
    value.int32(
        FIELD_VALUE_PARAMETER_NAME,
        strings.string_index(&parameter.name),
    );
    value.message(
        FIELD_VALUE_PARAMETER_TYPE,
        value_type_message_outer(strings, parameter, outer_arguments),
    );
    if let Some(element) = &parameter.vararg_element {
        value.message(
            FIELD_VALUE_PARAMETER_VARARG_ELEMENT_TYPE,
            bound_message(strings, element),
        );
    }
    value
}

pub(crate) fn method_signature(strings: &mut StringTable, name: &str, descriptor: &str) -> Message {
    let mut signature = Message::new();
    signature.int32(FIELD_METHOD_SIGNATURE_NAME, strings.string_index(name));
    signature.int32(
        FIELD_METHOD_SIGNATURE_DESC,
        strings.string_index(descriptor),
    );
    signature
}
