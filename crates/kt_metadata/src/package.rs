use std::collections::HashMap;

use crate::bit_encoding::encode_bytes;
use crate::proto::Message;
use crate::string_table::StringTable;

// Kotlin: compiler/serialization (ProtoBuf.Package of a file facade, written by JvmSerializerExtension)

/// Metadata version of the pinned compiler, 2.4.0. Written as `mv` in `kotlin.Metadata` and as the
/// version header of `.kotlin_module` files.
pub const METADATA_VERSION: [i32; 3] = [2, 4, 0];

const FIELD_PACKAGE_FUNCTION: u32 = 3;
const FIELD_PACKAGE_PROPERTY: u32 = 4;
const FIELD_PROPERTY_NAME: u32 = 2;
const FIELD_PROPERTY_RETURN_TYPE: u32 = 3;
const FIELD_PROPERTY_TYPE_PARAMETER: u32 = 4;
const FIELD_PROPERTY_RECEIVER_TYPE: u32 = 5;
const FIELD_PROPERTY_FLAGS: u32 = 11;
const FIELD_PROPERTY_GETTER_FLAGS: u32 = 7;
const FIELD_PROPERTY_SETTER_FLAGS: u32 = 8;
const FIELD_PROPERTY_SETTER_PARAMETER: u32 = 6;
const FIELD_PROPERTY_JVM_SIGNATURE: u32 = 100;
const FIELD_PROPERTY_JVM_FIELD: u32 = 1;
/// `JvmPropertySignature.delegateMethod` (field 5, as kotlinc's `getX$delegate` of a by-property delegate).
const FIELD_PROPERTY_JVM_DELEGATE_METHOD: u32 = 5;
const FIELD_PROPERTY_BACKING_FIELD_ANNOTATION: u32 = 34;
const FIELD_PROPERTY_JVM_GETTER: u32 = 3;
const FIELD_PROPERTY_JVM_SETTER: u32 = 4;
/// The flags of a public top-level `val` with a getter, which kotlinc leaves out.
const PROPERTY_DEFAULT_FLAGS: i32 = 518;
/// The `hasConstant` flag of a property with a literal initializer.
const HAS_CONSTANT_BIT: i32 = 1 << 13;
/// The field's descriptor in a `JvmFieldSignature` (the name is left out when it is the property's).
const FIELD_METHOD_SIGNATURE_DESC: u32 = 2;
/// The `isConst` flag of a `const val` property (`Flags.IS_CONST`, bit 11).
const IS_CONST_BIT: i32 = 1 << 11;
/// The `isVar` and `hasSetter` flags of a `var`.
const IS_VAR_BIT: i32 = 1 << 8;
const HAS_SETTER_BIT: i32 = 1 << 10;
/// The flags of a private top-level `val`: private visibility, and a getter that is not written.
const PRIVATE_PROPERTY_FLAGS: i32 = 514;
const FIELD_FUNCTION_NAME: u32 = 2;
const FIELD_FUNCTION_RETURN_TYPE: u32 = 3;
const FIELD_FUNCTION_VALUE_PARAMETER: u32 = 6;
const FIELD_FUNCTION_RECEIVER_TYPE: u32 = 5;
const FIELD_VALUE_PARAMETER_NAME: u32 = 2;
const FIELD_VALUE_PARAMETER_TYPE: u32 = 3;
const FIELD_VALUE_PARAMETER_VARARG_ELEMENT_TYPE: u32 = 4;
const FIELD_ARGUMENT_PROJECTION: u32 = 1;
/// The `out` projection of the element type of a `vararg` parameter, which is `Array<out T>`.
const FIELD_TYPE_CLASS_NAME: u32 = 6;
/// `Type.outer_type`: the type of the outer class of an inner class.
const FIELD_TYPE_OUTER_TYPE: u32 = 10;
pub(crate) const FIELD_TYPE_ARGUMENT: u32 = 2;
pub(crate) const FIELD_ARGUMENT_TYPE: u32 = 2;
const FIELD_TYPE_NULLABLE: u32 = 3;
/// `Type.flags` (field 1): the definitely-not-null flag is `Flags.getTypeFlags(false, true)`, 2.
const FIELD_TYPE_FLAGS: u32 = 1;
const TYPE_FLAGS_DEFINITELY_NOT_NULL: i32 = 2;
const FIELD_TYPE_FLEXIBLE_CAPABILITIES: u32 = 4;
const FIELD_TYPE_FLEXIBLE_UPPER_BOUND: u32 = 5;
pub(crate) const FIELD_TYPE_ABBREVIATED_TYPE: u32 = 13;
pub(crate) const FIELD_TYPE_ANNOTATION: u32 = 100;
const FIELD_TYPE_ALIAS_NAME: u32 = 12;
const FIELD_PACKAGE_TYPE_ALIAS: u32 = 5;
const FIELD_TYPE_ALIAS_NAME_FIELD: u32 = 2;
const FIELD_TYPE_ALIAS_UNDERLYING_TYPE: u32 = 4;
const FIELD_TYPE_ALIAS_EXPANDED_TYPE: u32 = 6;
const FIELD_TYPE_ALIAS_FLAGS: u32 = 1;
const FIELD_TYPE_ALIAS_TYPE_PARAMETER: u32 = 3;
const FIELD_TYPE_ALIAS_ANNOTATION: u32 = 8;
const FIELD_FUNCTION_FLAGS: u32 = 9;
const FIELD_FUNCTION_ANNOTATION: u32 = 12;
const FIELD_ANNOTATION_ID: u32 = 1;
const FIELD_ANNOTATION_ARGUMENT: u32 = 2;
const FIELD_ARGUMENT_NAME: u32 = 1;
const FIELD_ARGUMENT_VALUE: u32 = 2;
const FIELD_VALUE_TYPE: u32 = 1;
const FIELD_VALUE_STRING: u32 = 5;
const FIELD_VALUE_CLASS_ID: u32 = 6;
const FIELD_VALUE_ENUM_VALUE_ID: u32 = 7;
const FIELD_VALUE_ANNOTATION: u32 = 8;
const FIELD_VALUE_ARRAY_ELEMENT: u32 = 9;
const VALUE_TYPE_STRING: i32 = 8;
const VALUE_TYPE_ENUM: i32 = 10;
const VALUE_TYPE_ANNOTATION: i32 = 11;
const VALUE_TYPE_ARRAY: i32 = 12;
const FIELD_FUNCTION_VERSION_REQUIREMENT: u32 = 31;
const FIELD_PACKAGE_VERSION_TABLE: u32 = 32;
/// The local delegated properties of a file facade (`JvmProtoBuf.localDelegatedProperties`), a `Property` each.
const FIELD_PACKAGE_LOCAL_DELEGATED_PROPERTY: u32 = 102;
/// The flags of a local delegated `val`: `hasGetter`, the `LOCAL` visibility (5, shifted by one) and `isDelegated`
/// (`33290`, kotlinc's `localdelegate15u35a`).
const LOCAL_DELEGATED_PROPERTY_FLAGS: i32 = 512 | (5 << 1) | (1 << 15);

/// The `Property` message of a local delegated property, in a file facade's (`JvmProtoBuf.localDelegatedProperties`,
/// field 102 of the package) or a class's (`class_local_variable`, field 102 of the class) metadata.
pub(crate) fn local_delegated_message(
    strings: &mut StringTable,
    local: &LocalDelegatedSignature,
) -> Message {
    let mut property = Message::new();
    property.int32(FIELD_PROPERTY_NAME, strings.string_index(&local.name));
    property.message(
        FIELD_PROPERTY_RETURN_TYPE,
        value_type_message(strings, &local.ty),
    );
    let flags = if local.mutable {
        LOCAL_DELEGATED_PROPERTY_FLAGS | 256 | 1024
    } else {
        LOCAL_DELEGATED_PROPERTY_FLAGS
    };
    property.int32(FIELD_PROPERTY_FLAGS, flags);
    property
}

/// A local delegated property of a file (`val numbers by lazy { .. }`): its name and the type its getter returns.
pub struct LocalDelegatedSignature {
    /// A `var`: its flags have `isVar` (256) and `hasSetter` (1024), as kotlinc writes them (probe `w`: `33290` for a `val`, `34570` for a `var`).
    pub mutable: bool,
    pub name: String,
    pub ty: ValueParameter,
}
/// The module name, written only when it is not the default `main`.
const FIELD_MODULE_NAME: u32 = 101;
const FIELD_TABLE_REQUIREMENT: u32 = 1;
const FIELD_REQUIREMENT_VERSION: u32 = 1;
const FIELD_REQUIREMENT_KIND: u32 = 6;
const INLINE_VERSION_REQUIREMENT: i32 = 6425;
const INLINE_VERSION_KIND: i32 = 1;
pub(crate) const FIELD_FUNCTION_TYPE_PARAMETER: u32 = 4;
const FIELD_FUNCTION_JVM_SIGNATURE: u32 = 100;
pub(crate) const FIELD_TYPE_PARAMETER_ID: u32 = 1;
pub(crate) const FIELD_TYPE_PARAMETER_NAME: u32 = 2;
pub(crate) const FIELD_TYPE_PARAMETER_REIFIED: u32 = 3;
pub(crate) const FIELD_TYPE_PARAMETER_UPPER_BOUND: u32 = 5;
/// The name of the type parameter a `Type` refers to.
pub(crate) const FIELD_TYPE_PARAMETER_NAME_REFERENCE: u32 = 9;
/// The `Type` field of a type parameter of the class (its index), as opposed to a parameter of the
/// function, which is referred to by name.
const FIELD_TYPE_PARAMETER: u32 = 7;

/// A type argument in a metadata type: a class by its name, or a type parameter, with the
/// projection (`in` or `out`) that the use gives it, when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeArgRef {
    Class {
        name: String,
        nullable: bool,
        alias: Option<Box<AliasRef>>,
        parameter_name: Option<String>,
        /// The type arguments of the outer class of an inner class of a generic class (`Outer<U>` of
        /// `Outer<U>.In`), written in its `outer_type`; empty for any other class (row 15u20j1c).
        outer_arguments: Vec<TypeArgRef>,
    },
    /// A class with its own type arguments, such as `Pair<String, String>` in `List<Pair<...>>`.
    Generic {
        class: String,
        nullable: bool,
        arguments: Vec<TypeArgRef>,
        alias: Option<Box<AliasRef>>,
        parameter_name: Option<String>,
        extension: bool,
    },
    Param {
        reference: TypeParamRef,
        nullable: bool,
        parameter_name: Option<String>,
        /// A definitely-not-null type parameter (`T & Any`): `Type.flags = 2`.
        definitely_not_null: bool,
    },
    Projected {
        projection: i32,
        argument: Box<TypeArgRef>,
    },
    /// A star projection (`Class<*>`): a projection with no type.
    Star,
    /// A type that carries `EnhancedNullability` (an inferred argument taken from a Java `toString()`).
    Enhanced { argument: Box<TypeArgRef> },
    /// A platform type (`Event!`): the lower bound's type, with the upper bound and the
    /// `kotlin.jvm.PlatformType` capabilities.
    Flexible {
        lower: Box<TypeArgRef>,
        upper: Box<TypeArgRef>,
    },
}

/// The projection of a type argument as the metadata writes it: `in` is 0, `out` is 1.
pub const PROJECTION_IN: i32 = 0;
pub const PROJECTION_OUT: i32 = 1;
pub const PROJECTION_STAR: i32 = 3;

pub(crate) fn parameter_name_annotation(strings: &mut StringTable, name: &str) -> Message {
    let class_id = strings.class_name_index("kotlin/ParameterName");
    let key = strings.string_index("name");
    let val = strings.string_index(name);
    let mut value = Message::new();
    value.int32(FIELD_VALUE_TYPE, VALUE_TYPE_STRING);
    value.int32(FIELD_VALUE_STRING, val);
    let mut argument = Message::new();
    argument.int32(FIELD_ARGUMENT_NAME, key);
    argument.message(FIELD_ARGUMENT_VALUE, value);
    let mut annotation = Message::new();
    annotation.int32(FIELD_ANNOTATION_ID, class_id);
    annotation.message(FIELD_ANNOTATION_ARGUMENT, argument);
    annotation
}

pub(crate) fn enhanced_nullability_annotation(strings: &mut StringTable) -> Message {
    let mut annotation = Message::new();
    annotation.int32(
        FIELD_ANNOTATION_ID,
        strings.class_name_index("kotlin/jvm/internal/EnhancedNullability"),
    );
    annotation
}

/// The `TypeArgument` of an enhanced result's argument: its type carries `EnhancedNullability`.
pub(crate) fn enhanced_type_argument_message(
    strings: &mut StringTable,
    argument: &TypeArgRef,
) -> Message {
    if matches!(argument, TypeArgRef::Star | TypeArgRef::Projected { .. }) {
        return type_argument_message(strings, argument);
    }
    let mut type_argument = Message::new();
    let mut argument_type = argument_type_message(strings, argument, false);
    argument_type.message(
        FIELD_TYPE_ANNOTATION,
        enhanced_nullability_annotation(strings),
    );
    type_argument.message(FIELD_ARGUMENT_TYPE, argument_type);
    type_argument
}

pub(crate) fn extension_function_annotation(strings: &mut StringTable) -> Message {
    let mut annotation = Message::new();
    annotation.int32(
        FIELD_ANNOTATION_ID,
        strings.class_name_index("kotlin/ExtensionFunctionType"),
    );
    annotation
}

/// The `TypeArgument` message of a type argument: its projection, when it has one, and its type.
pub(crate) fn type_argument_message(strings: &mut StringTable, argument: &TypeArgRef) -> Message {
    type_argument_message_in(strings, argument, false)
}

fn type_argument_message_in(
    strings: &mut StringTable,
    argument: &TypeArgRef,
    underlying: bool,
) -> Message {
    let mut type_argument = Message::new();
    if *argument == TypeArgRef::Star {
        type_argument.int32(FIELD_ARGUMENT_PROJECTION, PROJECTION_STAR);
        return type_argument;
    }
    let mut plain = argument;
    if let TypeArgRef::Projected {
        projection,
        argument,
    } = argument
    {
        type_argument.int32(FIELD_ARGUMENT_PROJECTION, *projection);
        plain = argument;
    }
    let argument_type = argument_type_message(strings, plain, underlying);
    type_argument.message(FIELD_ARGUMENT_TYPE, argument_type);
    type_argument
}

/// The `outer_type` field of a type of an inner class (`Outer` for `Outer$In`), when the class is an inner
/// class of the module. The outer type is a type too: an inner class of an inner class carries its own
/// outer type (`Outer.Mid` of `Outer.Mid.Leaf` has `Outer`; derived from kotlinc output, probes `pa`, `pc`
/// and `pg` of row 15u20j).
pub(crate) fn outer_type_message(
    strings: &mut StringTable,
    class: &str,
    outer_arguments: &[TypeArgRef],
) -> Option<Message> {
    let outer = strings.outer_of(class)?.to_owned();
    let mut outer_type = Message::new();
    // The outer class's name is numbered before its arguments' strings (derived from kotlinc output, probe `a3`).
    let outer_index = strings.class_name_index(&outer);
    for argument in outer_arguments {
        outer_type.message(
            FIELD_TYPE_ARGUMENT,
            type_argument_message(strings, argument),
        );
    }
    outer_type.int32(FIELD_TYPE_CLASS_NAME, outer_index);
    if let Some(nested) = outer_type_message(strings, &outer, &[]) {
        outer_type.message(FIELD_TYPE_OUTER_TYPE, nested);
    }
    Some(outer_type)
}

/// The `Type` message of a type argument that is not projected.
pub(crate) fn argument_type_message(
    strings: &mut StringTable,
    plain: &TypeArgRef,
    underlying: bool,
) -> Message {
    let mut argument_type = Message::new();
    match plain {
        // The lower bound's type, then the upper bound's, then the capabilities' string, as kotlinc
        // numbers them (`FirElementSerializer.typeProto` of a flexible type).
        TypeArgRef::Enhanced { argument } => {
            argument_type = argument_type_message(strings, argument, underlying);
            argument_type.message(
                FIELD_TYPE_ANNOTATION,
                enhanced_nullability_annotation(strings),
            );
        }
        TypeArgRef::Flexible { lower, upper } => {
            argument_type = argument_type_message(strings, lower, underlying);
            let upper = argument_type_message(strings, upper, underlying);
            argument_type.int32(
                FIELD_TYPE_FLEXIBLE_CAPABILITIES,
                strings.string_index("kotlin.jvm.PlatformType"),
            );
            argument_type.message(FIELD_TYPE_FLEXIBLE_UPPER_BOUND, upper);
        }
        TypeArgRef::Class {
            name,
            nullable,
            alias,
            parameter_name,
            outer_arguments,
        } => {
            if underlying && let Some(alias) = alias {
                argument_type = abbreviated_type(strings, alias);
                if let Some(pname) = parameter_name {
                    argument_type.message(
                        FIELD_TYPE_ANNOTATION,
                        parameter_name_annotation(strings, pname),
                    );
                }
            } else {
                if *nullable {
                    argument_type.int32(FIELD_TYPE_NULLABLE, 1);
                }
                argument_type.int32(FIELD_TYPE_CLASS_NAME, strings.class_name_index(name));
                if let Some(outer) = outer_type_message(strings, name, outer_arguments) {
                    argument_type.message(FIELD_TYPE_OUTER_TYPE, outer);
                }
                if let Some(pname) = parameter_name {
                    argument_type.message(
                        FIELD_TYPE_ANNOTATION,
                        parameter_name_annotation(strings, pname),
                    );
                }
                if let Some(alias) = alias {
                    argument_type.message(
                        FIELD_TYPE_ABBREVIATED_TYPE,
                        abbreviated_type(strings, alias),
                    );
                }
            }
        }
        TypeArgRef::Generic {
            class,
            nullable,
            arguments,
            alias,
            parameter_name,
            extension,
        } => {
            if underlying && let Some(alias) = alias {
                argument_type = abbreviated_type(strings, alias);
                if let Some(pname) = parameter_name {
                    argument_type.message(
                        FIELD_TYPE_ANNOTATION,
                        parameter_name_annotation(strings, pname),
                    );
                }
            } else {
                if *nullable {
                    argument_type.int32(FIELD_TYPE_NULLABLE, 1);
                }
                // The class is numbered before its arguments, as kotlinc numbers them.
                let class_index = strings.class_name_index(class);
                for argument in arguments {
                    argument_type.message(
                        FIELD_TYPE_ARGUMENT,
                        type_argument_message_in(strings, argument, underlying),
                    );
                }
                argument_type.int32(FIELD_TYPE_CLASS_NAME, class_index);
                if let Some(outer) = outer_type_message(strings, class, &[]) {
                    argument_type.message(FIELD_TYPE_OUTER_TYPE, outer);
                }
                if *extension {
                    argument_type.message(
                        FIELD_TYPE_ANNOTATION,
                        extension_function_annotation(strings),
                    );
                }
                if let Some(pname) = parameter_name {
                    argument_type.message(
                        FIELD_TYPE_ANNOTATION,
                        parameter_name_annotation(strings, pname),
                    );
                }
                if let Some(alias) = alias {
                    argument_type.message(
                        FIELD_TYPE_ABBREVIATED_TYPE,
                        abbreviated_type(strings, alias),
                    );
                }
            }
        }
        TypeArgRef::Param {
            reference,
            nullable,
            parameter_name,
            definitely_not_null,
        } => {
            if *nullable {
                argument_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            if *definitely_not_null {
                argument_type.int32(FIELD_TYPE_FLAGS, TYPE_FLAGS_DEFINITELY_NOT_NULL);
            }
            type_parameter_message(&mut argument_type, strings, reference);
            if let Some(pname) = parameter_name {
                argument_type.message(
                    FIELD_TYPE_ANNOTATION,
                    parameter_name_annotation(strings, pname),
                );
            }
        }
        TypeArgRef::Projected { .. } | TypeArgRef::Star => {}
    }
    argument_type
}

/// A type parameter that a type is: a parameter of the function, by its name, or a parameter of the
/// class, by its index in the class's type parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeParamRef {
    Name(String),
    Class(i32),
}

/// Writes a type parameter reference into a `Type` message.
pub(crate) fn type_parameter_message(
    message: &mut Message,
    strings: &mut StringTable,
    reference: &TypeParamRef,
) {
    match reference {
        TypeParamRef::Name(name) => message.int32(
            FIELD_TYPE_PARAMETER_NAME_REFERENCE,
            strings.string_index(name),
        ),
        TypeParamRef::Class(index) => message.int32(FIELD_TYPE_PARAMETER, *index),
    }
}
const FIELD_JVM_METHOD_SIGNATURE_NAME: u32 = 1;
const FIELD_JVM_METHOD_SIGNATURE_DESC: u32 = 2;
const FIELD_VALUE_PARAMETER_FLAGS: u32 = 1;

/// Default flags of a declaration: public, final, not annotated. kotlinc leaves them out.
pub const DEFAULT_FLAGS: i32 = 6;
/// The modality bit of an open declaration, which adds to the default flags.
pub const OPEN_MODALITY: i32 = 16;
/// The bit of a class that is a data class.
pub const DATA_CLASS: i32 = 1 << 10;
/// The bit of a class that is a value class (`value class`, or `@JvmInline value class`).
pub const VALUE_CLASS: i32 = 1 << 13;
/// The bit of a function that is an operator.
pub const OPERATOR_FUNCTION: i32 = 1 << 8;
/// The bit of a function that is `infix` (`Flags.IS_INFIX`, bit 9).
pub const INFIX_FUNCTION: i32 = 1 << 9;
/// The member kind of a function that the compiler generates: 3 in bits 6 and 7.
pub const DELEGATION_MEMBER: i32 = 2 << 6;
pub const SYNTHESIZED_MEMBER: i32 = 3 << 6;
/// A bit that kotlinc sets on the generated members of a data class and on the functions of the
/// standard library, whose meaning the metadata does not need here.
pub const RETURN_VALUE_STATUS: i32 = 1 << 16;
/// `ReturnValueStatus.EXPLICITLY_IGNORABLE` (2) in the `RETURN_VALUE_STATUS` field at bit 16.
pub const RETURN_VALUE_STATUS_IGNORABLE: i32 = 2 << 16;
/// The flag of a value parameter that declares a default value.
pub const DECLARES_DEFAULT_VALUE: i32 = 2;
/// The `IS_NOINLINE` flag of a value parameter.
pub const IS_NOINLINE: i32 = 8;
/// The `IS_CROSSINLINE` flag of a value parameter.
pub const IS_CROSSINLINE: i32 = 4;

/// The flags of a value parameter: whether it declares a default value, and whether it is `noinline`.
pub fn parameter_flags(parameter: &ValueParameter) -> i32 {
    let default = if parameter.declares_default {
        DECLARES_DEFAULT_VALUE
    } else {
        0
    };
    let noinline = if parameter.noinline { IS_NOINLINE } else { 0 };
    let crossinline = if parameter.crossinline {
        IS_CROSSINLINE
    } else {
        0
    };
    default | crossinline | noinline
}

/// A type written in the metadata as a bound: a class with its type arguments and nullability, or a
/// type parameter (then the class is not written).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeSignature {
    /// The class name, such as `kotlin/Comparable`; empty for a type parameter.
    pub class_name: String,
    pub nullable: bool,
    pub arguments: Vec<TypeArgRef>,
    /// The type arguments of the outer class when it is an inner class of a generic class (`Outer<String>`
    /// of `Outer<String>.In`), written in its `outer_type` (row 15u20j1f: a `vararg`'s element).
    pub outer_arguments: Vec<TypeArgRef>,
    pub type_parameter: Option<TypeParamRef>,
    pub alias: Option<AliasRef>,
    pub extension: bool,
    /// A platform type (`Any!`, the bound of a Java type parameter), written whole.
    pub flexible: Option<TypeArgRef>,
}

/// A type parameter of a function, as the metadata describes it: its name and its upper bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeParameterSignature {
    pub name: String,
    pub reified: bool,
    pub upper_bounds: Vec<TypeSignature>,
}

/// The `Type` message of a bound.
pub(crate) fn bound_message(strings: &mut StringTable, bound: &TypeSignature) -> Message {
    let mut ty = Message::new();
    if let Some(flexible) = &bound.flexible {
        return argument_type_message(strings, flexible, false);
    }
    if let Some(reference) = &bound.type_parameter {
        if bound.nullable {
            ty.int32(FIELD_TYPE_NULLABLE, 1);
        }
        type_parameter_message(&mut ty, strings, reference);
        return ty;
    }
    if bound.nullable {
        ty.int32(FIELD_TYPE_NULLABLE, 1);
    }
    let class_index = strings.class_name_index(&bound.class_name);
    for argument in &bound.arguments {
        let type_argument = type_argument_message(strings, argument);
        ty.message(FIELD_TYPE_ARGUMENT, type_argument);
    }
    ty.int32(FIELD_TYPE_CLASS_NAME, class_index);
    if let Some(outer) = outer_type_message(strings, &bound.class_name, &bound.outer_arguments) {
        ty.message(FIELD_TYPE_OUTER_TYPE, outer);
    }
    if bound.extension {
        ty.message(
            FIELD_TYPE_ANNOTATION,
            extension_function_annotation(strings),
        );
    }
    if let Some(alias) = &bound.alias {
        ty.message(
            FIELD_TYPE_ABBREVIATED_TYPE,
            abbreviated_type(strings, alias),
        );
    }
    ty
}

/// A top-level function of a file facade, as the metadata describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSignature {
    pub name: String,
    /// The id of the first type parameter: the type parameters of the enclosing class come first.
    pub type_parameter_offset: u32,
    /// The type parameters, in declaration order, with their upper bounds.
    pub type_parameters: Vec<TypeParameterSignature>,
    pub parameters: Vec<ValueParameter>,
    /// JVM internal name of the return type, such as `kotlin/Unit` or `kotlin/Int`.
    /// The receiver of an extension function: its class, nullability and type arguments.
    pub receiver: Option<ValueParameter>,
    /// The type arguments of the outer class of the receiver when it is an inner class of a generic class
    /// (`Outer<String>` of `Outer<String>.In`), written in its `outer_type` (row 15u20j1e).
    pub receiver_outer_arguments: Vec<TypeArgRef>,
    pub return_type: String,
    pub return_nullable: bool,
    /// The type arguments of the return type, such as `kotlin/String` in `List<String>`, or a type
    /// parameter of the class.
    pub return_arguments: Vec<TypeArgRef>,
    /// The type arguments of the outer class of the return type when it is an inner class (`Outer<U>` of
    /// `Outer<U>.In`), written in its `outer_type` (row 15u20c1).
    pub return_outer_arguments: Vec<TypeArgRef>,
    /// The type arguments of the outer class of each value parameter that is an inner class type, by index
    /// (empty, or one entry per parameter) (row 15u20j1a).
    pub parameter_outer_arguments: Vec<Vec<TypeArgRef>>,
    /// The type parameter that the return type is, if it is one.
    pub return_type_parameter: Option<TypeParamRef>,
    /// The typealias that the return type is written as, if any.
    pub return_alias: Option<AliasRef>,
    /// Whether the return type is an extension function type (`@ExtensionFunctionType`).
    pub return_extension: bool,
    /// A platform return type (`ThreadLocal<String!>!`), written whole in place of the class, its
    /// nullability and its arguments.
    pub return_flexible: Option<TypeArgRef>,
    /// The JVM descriptor of a generic function, which the metadata states because it cannot be
    /// derived from the types.
    pub jvm_descriptor: Option<String>,
    /// The source line of the function's declaration, which orders its strings among the members'
    /// (0 for a member that is not declared in the source, which comes first).
    pub declared: u32,
    /// The position of the declaration within its file, which orders the members of one line
    /// (0 for a member that is not declared in the source).
    pub order: u32,
    /// The JVM name of the function when it is not the function's own, such as `equals-impl` for
    /// the `equals` of a value class; the metadata then writes the name with the descriptor.
    pub jvm_name: Option<String>,
    /// Whether the function records the version requirement that kotlinc gives an inline function
    /// with a function-typed parameter: entry 0 of the file's version requirement table.
    pub version_requirement: bool,
    /// Whether a type of the function is a definitely-not-null type parameter: the function records
    /// the `DefinitelyNonNullableTypes` version requirement (Kotlin 1.7), after the inline one.
    pub definitely_not_null: bool,
    /// The annotations on the function, with their arguments (`kotlin/jvm/JvmStatic`, or
    /// `kotlin/Deprecated` with its message).
    pub annotations: Vec<MetaAnnotation>,
    /// The flags of the function: its visibility, modality and kind, as the metadata encodes them.
    /// kotlinc leaves out the default, `DEFAULT_FLAGS`.
    pub flags: i32,
}

/// A value parameter: its name and the JVM internal name of its class, such as `kotlin/String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueParameter {
    pub name: String,
    pub class_name: String,
    pub nullable: bool,
    /// The type parameter that the parameter's type is, if it is one.
    pub type_parameter: Option<TypeParamRef>,
    /// The type arguments of the parameter's type, such as `kotlin/Unit` in `() -> Unit`, or a type
    /// parameter of the class.
    pub arguments: Vec<TypeArgRef>,
    /// Whether the parameter declares a default value.
    pub declares_default: bool,
    /// Whether the parameter is a `noinline` function type (kotlinc's `IS_NOINLINE` flag).
    pub noinline: bool,
    /// Whether the parameter is a `crossinline` function type (kotlinc's `IS_CROSSINLINE` flag).
    pub crossinline: bool,
    /// The typealias that the parameter's type is written as, if any.
    pub alias: Option<AliasRef>,
    /// Whether the parameter's type is an extension function type (`@ExtensionFunctionType`).
    pub extension: bool,
    /// The element type of a `vararg` parameter, such as `kotlin/String` or `Pair<String, String?>`.
    pub vararg_element: Option<Box<TypeSignature>>,
    /// A platform type (`TimeUnit!` of a Java member), written whole in place of the class, its
    /// nullability and its arguments.
    pub flexible: Option<TypeArgRef>,
}

/// A top-level typealias of a file facade: its name and the JVM internal name of the class it stands
/// for, such as `kotlin/String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAliasSignature {
    pub name: String,
    pub class_name: String,
    /// Whether the expanded type is nullable.
    pub nullable: bool,
    /// Whether the expanded type is an extension function type (`@ExtensionFunctionType`).
    pub extension: bool,
    /// When the RHS of the typealias is itself a typealias (`typealias Form = Parameters`), the
    /// alias reference for `underlying_type` (and the `abbreviated_type` of `expanded_type`).
    pub underlying_alias: Option<AliasRef>,
    /// The source line of the alias's declaration, which orders its strings among the members'.
    pub declared: u32,
    /// The annotations on the alias, such as `kotlin/Deprecated`.
    pub annotations: Vec<MetaAnnotation>,
    /// The type parameters of the alias, by name, and the type arguments of its expansion.
    pub type_parameters: Vec<String>,
    /// The visibility bits of the alias's flags: 3 for `public`, 0 for `internal`, 1 for `private`.
    pub visibility: i32,
    pub arguments: Vec<TypeArgRef>,
}

/// The version requirement table that kotlinc writes for inline functions with a function-typed
/// parameter. Its one entry, version 6425 of kind 1, is what kotlinc 2.4.21 writes; the metadata
/// does not derive it from the types.
/// The encoded version 1.7.0 of `DefinitelyNonNullableTypes`.
const DEFINITELY_NOT_NULL_VERSION: i32 = 57;

/// Whether any function records the inline requirement, and whether any records the
/// definitely-not-null one.
pub(crate) fn version_requirements_used(functions: &[FunctionSignature]) -> (bool, bool) {
    (
        functions
            .iter()
            .any(|function| function.version_requirement),
        functions
            .iter()
            .any(|function| function.definitely_not_null),
    )
}

pub(crate) fn version_requirement_table(inline: bool, definitely_not_null: bool) -> Message {
    let mut table = Message::new();
    if inline {
        let mut requirement = Message::new();
        requirement.int32(FIELD_REQUIREMENT_VERSION, INLINE_VERSION_REQUIREMENT);
        requirement.int32(FIELD_REQUIREMENT_KIND, INLINE_VERSION_KIND);
        table.message(FIELD_TABLE_REQUIREMENT, requirement);
    }
    if definitely_not_null {
        // Kotlin: compiler/fir/serialization/src/org/jetbrains/kotlin/fir/serialization/FirElementSerializer.kt:writeLanguageVersionRequirement
        // (`DefinitelyNonNullableTypes` since 1.7.0: version (patch << 7) + (minor << 3) + major = 57, kind
        // LANGUAGE_VERSION, which is the default, and level ERROR, which is the default too).
        let mut requirement = Message::new();
        requirement.int32(FIELD_REQUIREMENT_VERSION, DEFINITELY_NOT_NULL_VERSION);
        table.message(FIELD_TABLE_REQUIREMENT, requirement);
    }
    table
}

/// Encodes the `Package` message of a file facade. Returns the `d1` and `d2` strings of
/// `kotlin.Metadata`.
/// The abbreviation of a type that a typealias names: the alias's name in the string table.
pub(crate) fn abbreviated_type(strings: &mut StringTable, alias: &AliasRef) -> Message {
    let mut message = Message::new();
    let name = strings.class_name_index(&alias.class_name);
    for argument in &alias.arguments {
        message.message(
            FIELD_TYPE_ARGUMENT,
            type_argument_message(strings, argument),
        );
    }
    if alias.nullable {
        message.int32(FIELD_TYPE_NULLABLE, 1);
    }
    message.int32(FIELD_TYPE_ALIAS_NAME, name);
    message
}

/// A typealias that a type is written as: the alias, and the type arguments the use gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasRef {
    /// The internal name of the alias, with its package, such as `pkg/Box` or `Name` in the root package.
    pub class_name: String,
    pub nullable: bool,
    pub arguments: Vec<TypeArgRef>,
}

/// The `Type` message of a function's return type: a type parameter, or a class with its type arguments.
pub(crate) fn return_type_message(
    strings: &mut StringTable,
    function: &FunctionSignature,
) -> Message {
    let mut return_type = Message::new();
    if let Some(flexible) = &function.return_flexible {
        return argument_type_message(strings, flexible, false);
    }
    match &function.return_type_parameter {
        Some(parameter) => {
            if function.return_nullable {
                return_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            type_parameter_message(&mut return_type, strings, parameter);
        }
        None => {
            if function.return_nullable {
                return_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            let class_index = strings.class_name_index(&function.return_type);
            for argument in &function.return_arguments {
                let type_argument = type_argument_message(strings, argument);
                return_type.message(FIELD_TYPE_ARGUMENT, type_argument);
            }
            return_type.int32(FIELD_TYPE_CLASS_NAME, class_index);
            if let Some(outer) = outer_type_message(
                strings,
                &function.return_type,
                &function.return_outer_arguments,
            ) {
                return_type.message(FIELD_TYPE_OUTER_TYPE, outer);
            }
            if function.return_extension {
                return_type.message(
                    FIELD_TYPE_ANNOTATION,
                    extension_function_annotation(strings),
                );
            }
            if let Some(alias) = &function.return_alias {
                return_type.message(
                    FIELD_TYPE_ABBREVIATED_TYPE,
                    abbreviated_type(strings, alias),
                );
            }
        }
    }
    return_type
}

/// The `Type` message of a value parameter's type (or of a receiver).
pub(crate) fn value_type_message(strings: &mut StringTable, parameter: &ValueParameter) -> Message {
    value_type_message_outer(strings, parameter, &[])
}

/// The `Type` message of a value parameter's type, with the type arguments of its outer class when it is an
/// inner class type (`Outer<U>` of `Outer<U>.In`), written in its `outer_type` (row 15u20j1a).
pub(crate) fn value_type_message_outer(
    strings: &mut StringTable,
    parameter: &ValueParameter,
    outer_arguments: &[TypeArgRef],
) -> Message {
    let mut parameter_type = Message::new();
    if let Some(flexible) = &parameter.flexible {
        return argument_type_message(strings, flexible, false);
    }
    match &parameter.type_parameter {
        Some(type_parameter) => {
            if parameter.nullable {
                parameter_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            type_parameter_message(&mut parameter_type, strings, type_parameter)
        }
        None => {
            if parameter.nullable {
                parameter_type.int32(FIELD_TYPE_NULLABLE, 1);
            }
            let class_index = strings.class_name_index(&parameter.class_name);
            for argument in &parameter.arguments {
                let mut type_argument = type_argument_message(strings, argument);
                if parameter.vararg_element.is_some()
                    && !matches!(argument, TypeArgRef::Projected { .. })
                {
                    type_argument.int32(FIELD_ARGUMENT_PROJECTION, PROJECTION_OUT);
                }
                parameter_type.message(FIELD_TYPE_ARGUMENT, type_argument);
            }
            parameter_type.int32(FIELD_TYPE_CLASS_NAME, class_index);
            if let Some(outer) = outer_type_message(strings, &parameter.class_name, outer_arguments)
            {
                parameter_type.message(FIELD_TYPE_OUTER_TYPE, outer);
            }
            if parameter.extension {
                parameter_type.message(
                    FIELD_TYPE_ANNOTATION,
                    extension_function_annotation(strings),
                );
            }
            if let Some(alias) = &parameter.alias {
                parameter_type.message(
                    FIELD_TYPE_ABBREVIATED_TYPE,
                    abbreviated_type(strings, alias),
                );
            }
        }
    }
    parameter_type
}

/// A top-level property of a file facade: its type, whether it is private, and its getter, which a
/// public property has. The type's `name` is not used.
pub struct PackagePropertySignature {
    pub name: String,
    pub ty: ValueParameter,
    pub receiver: Option<ValueParameter>,
    /// The type arguments of the outer class of the receiver when it is an inner class of a generic class
    /// (`Outer<String>` of `Outer<String>.In`), written in its `outer_type` (row 15u20j1e1).
    pub receiver_outer_arguments: Vec<TypeArgRef>,
    pub private: bool,
    /// Whether the property is a `val` with a literal initializer (`hasConstant`).
    pub constant: bool,
    /// Whether the property is a `const val` (`IS_CONST` and `HAS_CONSTANT`, no getter).
    pub is_const: bool,
    /// `internal`: the visibility bits are 0.
    pub internal: bool,
    /// Whether the property is a `var`, which has a setter (`IS_VAR` and `HAS_SETTER`).
    pub mutable: bool,
    /// Whether the property is `lateinit` (the `IS_LATEINIT` flag, bit 12).
    pub lateinit: bool,
    /// The setter of a `var` that has one (not a `private set`), its name and descriptor.
    pub setter: Option<(String, String)>,
    /// The flags of a setter that is not the default (`private set` of a wider property): `66` for a
    /// private one, else 0.
    pub setter_flags: i32,
    /// The name of the setter's parameter when the setter is not the default, so the parameter (with the
    /// property's type) is written: `value`, or the name the setter gives (kotlinc
    /// `DescriptorSerializer.propertyProto`).
    pub setter_parameter: Option<String>,
    /// The source line of the property's declaration, which orders its strings among the members'.
    pub declared: u32,
    /// The position of the declaration within its file, which orders the members of one line
    /// (0 for a member that is not declared in the source).
    pub order: u32,
    pub getter: Option<(String, String)>,
    /// Whether the property has a backing field; a property computed by its getter has none, and its JVM
    /// signature has no field.
    pub has_field: bool,
    /// The getter's flags when the getter is written (`get() = ...`), else 0.
    pub getter_flags: i32,
    /// Whether the property is delegated (`IS_DELEGATED`): its field is `<name>$delegate`, a `Lazy`.
    pub delegated: bool,
    /// The name of a delegated property's field: `<name>$delegate`, or `<name>$delegate$1` for a second delegated
    /// property of the same name (`facade.rs`, `delegate_field_name`).
    pub delegate_name: String,
    /// The descriptor of the delegate field when it is not a `Lazy` (`ReadWriteProperty` of `Delegates.observable`).
    pub delegate_descriptor: Option<String>,
    /// The synthetic `getX$delegate` of a delegate that has no field (a `by` a top-level map property), with its
    /// descriptor: written as the JVM signature's `delegateMethod` in place of the field.
    pub delegate_method: Option<(String, String)>,
    /// A platform type (`DateTimeFormatter!`), written whole in place of `ty`.
    pub flexible: Option<TypeArgRef>,
    /// The type arguments of the outer class of `ty` when it is an inner class of a generic class (`Outer<String>` of
    /// `Outer<String>.In`), written in its `outer_type` (row 15u20j1b).
    pub ty_outer_arguments: Vec<TypeArgRef>,
    /// The backing field's descriptor, when kotlinc writes it (`Array<Any?>` maps to no class, so its
    /// field is `[Ljava/lang/Object;`); the field's name is the property's, which is left out.
    pub field_descriptor: Option<String>,
    /// The property's own type parameters (`<T>` of `val <T> List<T>.middle: T?`), in declaration order;
    /// they are numbered after the class's, which a file facade's property has none of (ids from 0).
    pub type_parameters: Vec<TypeParameterSignature>,
    /// A `@JvmField` property: its field carries the `kotlin/jvm/JvmField` annotation (field 34), its flags have
    /// `hasAnnotations`, and it has no accessors (derived from kotlinc output, probes `c1`, `c2`).
    pub jvm_field: bool,
}

/// The `Type` message of an alias's expansion: its class and type arguments.
fn alias_type_message(
    strings: &mut StringTable,
    class_name: &str,
    nullable: bool,
    extension: bool,
    arguments: &[TypeArgRef],
    abbreviated: Option<&AliasRef>,
    underlying: bool,
) -> Message {
    let mut ty = Message::new();
    if nullable {
        ty.int32(FIELD_TYPE_NULLABLE, 1);
    }
    // The class is numbered before its arguments, as kotlinc numbers them.
    let class = strings.class_name_index(class_name);
    for argument in arguments {
        ty.message(
            FIELD_TYPE_ARGUMENT,
            type_argument_message_in(strings, argument, underlying),
        );
    }
    ty.int32(FIELD_TYPE_CLASS_NAME, class);
    if let Some(outer) = outer_type_message(strings, class_name, &[]) {
        ty.message(FIELD_TYPE_OUTER_TYPE, outer);
    }
    if extension {
        ty.message(
            FIELD_TYPE_ANNOTATION,
            extension_function_annotation(strings),
        );
    }
    if let Some(alias) = abbreviated {
        ty.message(
            FIELD_TYPE_ABBREVIATED_TYPE,
            abbreviated_type(strings, alias),
        );
    }
    ty
}

/// The `TypeAlias` message of a file facade's alias, numbering its strings.
fn facade_alias_message(strings: &mut StringTable, alias: &TypeAliasSignature) -> Message {
    let mut message = Message::new();
    message.int32(
        FIELD_TYPE_ALIAS_NAME_FIELD,
        strings.string_index(&alias.name),
    );
    for (id, name) in alias.type_parameters.iter().enumerate() {
        let mut parameter = Message::new();
        parameter.int32(FIELD_TYPE_PARAMETER_ID, id as i32);
        parameter.int32(FIELD_TYPE_PARAMETER_NAME, strings.string_index(name));
        message.message(FIELD_TYPE_ALIAS_TYPE_PARAMETER, parameter);
    }
    let underlying = match &alias.underlying_alias {
        Some(underlying) => abbreviated_type(strings, underlying),
        None => alias_type_message(
            strings,
            &alias.class_name,
            alias.nullable,
            alias.extension,
            &alias.arguments,
            None,
            true,
        ),
    };
    message.message(FIELD_TYPE_ALIAS_UNDERLYING_TYPE, underlying);
    message.message(
        FIELD_TYPE_ALIAS_EXPANDED_TYPE,
        alias_type_message(
            strings,
            &alias.class_name,
            alias.nullable,
            alias.extension,
            &alias.arguments,
            alias.underlying_alias.as_ref(),
            false,
        ),
    );
    // The flags are `hasAnnotations` and the visibility (`6` for a public alias, which is not
    // written; `0` for an internal one, `7` for an annotated public one).
    // Kotlin: core/metadata/src/metadata.proto:TypeAlias.flags
    let flags = (alias.visibility << 1) | i32::from(!alias.annotations.is_empty());
    if flags != DEFAULT_FLAGS {
        message.int32(FIELD_TYPE_ALIAS_FLAGS, flags);
    }
    for annotation in &alias.annotations {
        message.message(
            FIELD_TYPE_ALIAS_ANNOTATION,
            annotation_message(strings, annotation),
        );
    }
    message
}

/// The `Property` message of a file facade's property, numbering its strings.
fn facade_property_message(
    strings: &mut StringTable,
    property: &PackagePropertySignature,
) -> Message {
    let mut message = Message::new();
    // The setter's `value` parameter is numbered before the name, as the class's setter is.
    if let Some(name) = &property.setter_parameter {
        let mut value = Message::new();
        value.int32(FIELD_VALUE_PARAMETER_NAME, strings.string_index(name));
        value.message(
            FIELD_VALUE_PARAMETER_TYPE,
            match &property.flexible {
                Some(flexible) => argument_type_message(strings, flexible, false),
                None => {
                    value_type_message_outer(strings, &property.ty, &property.ty_outer_arguments)
                }
            },
        );
        message.message(FIELD_PROPERTY_SETTER_PARAMETER, value);
    }
    message.int32(FIELD_PROPERTY_NAME, strings.string_index(&property.name));
    message.message(
        FIELD_PROPERTY_RETURN_TYPE,
        match &property.flexible {
            Some(flexible) => argument_type_message(strings, flexible, false),
            None => value_type_message_outer(strings, &property.ty, &property.ty_outer_arguments),
        },
    );
    // The type parameters are numbered after the return type, which names them first, and before the
    // receiver (derived from kotlinc output, sweep `s15u37l`: `"firstValue", "V", "K"` for `val <K, V>
    // Map<K, V>.firstValue: V?`).
    // Kotlin: core/metadata/src/metadata.proto:Property.type_parameter (field 4)
    for (index, parameter) in property.type_parameters.iter().enumerate() {
        let mut type_parameter = Message::new();
        type_parameter.int32(FIELD_TYPE_PARAMETER_ID, index as i32);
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
    // The receiver's `outer_type` carries the outer type's arguments (row 15u20j1e1, as a function's receiver).
    if let Some(receiver) = &property.receiver {
        message.message(
            FIELD_PROPERTY_RECEIVER_TYPE,
            value_type_message_outer(strings, receiver, &property.receiver_outer_arguments),
        );
    }
    let flags = (if property.private {
        PRIVATE_PROPERTY_FLAGS
    } else if property.internal {
        PROPERTY_DEFAULT_FLAGS & !(7 << 1)
    } else {
        PROPERTY_DEFAULT_FLAGS
    }) | if property.constant || property.is_const {
        HAS_CONSTANT_BIT
    } else {
        0
    } | if property.is_const { IS_CONST_BIT } else { 0 }
        | if property.mutable {
            IS_VAR_BIT | HAS_SETTER_BIT
        } else {
            0
        }
        | if property.lateinit { 1 << 12 } else { 0 }
        | if property.delegated { 1 << 15 } else { 0 }
        | i32::from(property.jvm_field);
    if flags != PROPERTY_DEFAULT_FLAGS {
        message.int32(FIELD_PROPERTY_FLAGS, flags);
    }
    // A written getter is not the default: its flags are `0x40` and its visibility (`70` for a public one).
    // A `@JvmField` property writes its accessors' flags even when they are `0` (`internal`; derived from kotlinc output,
    // probes `p9`, `p10`).
    if property.getter_flags != 0 || property.jvm_field {
        message.int32(FIELD_PROPERTY_GETTER_FLAGS, property.getter_flags);
    }
    if property.setter_flags != 0 || (property.jvm_field && property.mutable) {
        message.int32(FIELD_PROPERTY_SETTER_FLAGS, property.setter_flags);
    }
    // A delegate that is a property's own field (`by` a top-level map property) has a synthetic `getX$delegate()`
    // instead of a field, numbered before the getter's names (derived from kotlinc output, probe `pm2`).
    let delegate_method = property
        .delegate_method
        .as_ref()
        .map(|(name, descriptor)| crate::class::method_signature(strings, name, descriptor));
    // The getter's names are numbered before the delegate field's, as kotlinc numbers them.
    let getter = property
        .getter
        .as_ref()
        .map(|(name, descriptor)| crate::class::method_signature(strings, name, descriptor));
    let mut jvm = Message::new();
    // A delegate's field is numbered after the setter's names (kotlinc numbers `getX`, `setX`, then
    // `x$delegate`, with `ReadWriteProperty` for `Delegates.observable`; derived from kotlinc output).
    let setter = property
        .setter
        .as_ref()
        .map(|(name, descriptor)| crate::class::method_signature(strings, name, descriptor));
    if property.delegated {
        if let Some(getter) = getter {
            jvm.message(FIELD_PROPERTY_JVM_GETTER, getter);
        }
        if let Some(setter) = setter {
            jvm.message(FIELD_PROPERTY_JVM_SETTER, setter);
        }
        if let Some(method) = delegate_method {
            jvm.message(FIELD_PROPERTY_JVM_DELEGATE_METHOD, method);
        }
        if property.delegate_method.is_none() {
            jvm.message(
                FIELD_PROPERTY_JVM_FIELD,
                crate::class::method_signature(
                    strings,
                    &property.delegate_name,
                    property
                        .delegate_descriptor
                        .as_deref()
                        .unwrap_or("Lkotlin/Lazy;"),
                ),
            );
        }
        message.message(FIELD_PROPERTY_JVM_SIGNATURE, jvm);
        return message;
    }
    if property.has_field {
        let mut field = Message::new();
        if let Some(descriptor) = &property.field_descriptor {
            field.int32(
                FIELD_METHOD_SIGNATURE_DESC,
                strings.string_index(descriptor),
            );
        }
        jvm.message(FIELD_PROPERTY_JVM_FIELD, field);
    }
    // The `@JvmField` annotation of the field (field 34) is numbered after the field's descriptor, as kotlinc numbers
    // it (derived from kotlinc output, probes `d` of row 15r44a5g1b1b2: `t`, `""`, `Ljava/lang/Integer;`,
    // `Lkotlin/jvm/JvmField;`; upstream not fetched, no network). A `@JvmField` property has no getter or setter names.
    if property.jvm_field {
        message.message(
            FIELD_PROPERTY_BACKING_FIELD_ANNOTATION,
            annotation_message(strings, &MetaAnnotation::new("kotlin/jvm/JvmField")),
        );
    }
    if let Some(getter) = getter {
        jvm.message(FIELD_PROPERTY_JVM_GETTER, getter);
    }
    if let Some(setter) = setter {
        jvm.message(FIELD_PROPERTY_JVM_SETTER, setter);
    }
    message.message(FIELD_PROPERTY_JVM_SIGNATURE, jvm);
    message
}

/// An annotation of a declaration as the metadata writes it: its class and its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaAnnotation {
    /// The annotation's class, such as `kotlin/Deprecated`.
    pub class: String,
    /// The arguments in the order they are written, by parameter name.
    pub arguments: Vec<(String, MetaValue)>,
}

impl MetaAnnotation {
    /// An annotation without arguments.
    pub fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            arguments: Vec::new(),
        }
    }
}

/// The value of an annotation argument: a string, a nested annotation, or an array of values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaValue {
    String(String),
    Annotation(MetaAnnotation),
    /// An enum entry: its enum class (`kotlin/annotation/AnnotationTarget`) and its name (`CLASS`).
    Enum {
        class: String,
        entry: String,
    },
    Array(Vec<MetaValue>),
}

/// The `Annotation` message of an annotation: its class, then each argument's name and value. Its
/// strings are numbered in that order, as kotlinc numbers them.
pub(crate) fn annotation_message(
    strings: &mut StringTable,
    annotation: &MetaAnnotation,
) -> Message {
    let mut message = Message::new();
    message.int32(
        FIELD_ANNOTATION_ID,
        strings.class_name_index(&annotation.class),
    );
    for (name, value) in &annotation.arguments {
        let mut argument = Message::new();
        argument.int32(FIELD_ARGUMENT_NAME, strings.string_index(name));
        argument.message(FIELD_ARGUMENT_VALUE, value_message(strings, value));
        message.message(FIELD_ANNOTATION_ARGUMENT, argument);
    }
    message
}

/// The `Value` message of an annotation argument.
fn value_message(strings: &mut StringTable, value: &MetaValue) -> Message {
    let mut message = Message::new();
    match value {
        MetaValue::String(text) => {
            message.int32(FIELD_VALUE_TYPE, VALUE_TYPE_STRING);
            message.int32(FIELD_VALUE_STRING, strings.string_index(text));
        }
        MetaValue::Annotation(nested) => {
            message.int32(FIELD_VALUE_TYPE, VALUE_TYPE_ANNOTATION);
            message.message(FIELD_VALUE_ANNOTATION, annotation_message(strings, nested));
        }
        // The class is a class name and the entry a name, numbered in that order (fixture `annot15h254c2`:
        // `d2` has the enum class before the entry).
        MetaValue::Enum { class, entry } => {
            message.int32(FIELD_VALUE_TYPE, VALUE_TYPE_ENUM);
            message.int32(FIELD_VALUE_CLASS_ID, strings.class_name_index(class));
            message.int32(FIELD_VALUE_ENUM_VALUE_ID, strings.string_index(entry));
        }
        MetaValue::Array(elements) => {
            message.int32(FIELD_VALUE_TYPE, VALUE_TYPE_ARRAY);
            for element in elements {
                message.message(FIELD_VALUE_ARRAY_ELEMENT, value_message(strings, element));
            }
        }
    }
    message
}

/// The `Function` message of a file facade's function, numbering its strings.
fn facade_function_message(
    strings: &mut StringTable,
    function: &FunctionSignature,
    definitely_not_null_index: i32,
) -> Message {
    // The strings are numbered in the order they are first used here; the fields are written in
    // field-number order.
    let name = strings.string_index(&function.name);
    // The return type is numbered before the type parameters, as kotlinc numbers it: a predefined
    // class name (`kotlin/Int`, the bound `kotlin/Enum`) takes its empty string where it is written.
    let return_type = return_type_message(strings, function);
    let mut type_parameters = Vec::with_capacity(function.type_parameters.len());
    for (id, parameter) in function.type_parameters.iter().enumerate() {
        let mut message = Message::new();
        message.int32(FIELD_TYPE_PARAMETER_ID, id as i32);
        message.int32(
            FIELD_TYPE_PARAMETER_NAME,
            strings.string_index(&parameter.name),
        );
        if parameter.reified {
            message.int32(FIELD_TYPE_PARAMETER_REIFIED, 1);
        }
        for bound in &parameter.upper_bounds {
            let ty = bound_message(strings, bound);
            message.message(FIELD_TYPE_PARAMETER_UPPER_BOUND, ty);
        }
        type_parameters.push(message);
    }
    // The receiver's type is numbered before the value parameters, as kotlinc numbers it.
    let receiver_type = function.receiver.as_ref().map(|receiver| {
        value_type_message_outer(strings, receiver, &function.receiver_outer_arguments)
    });
    let mut parameters = Vec::with_capacity(function.parameters.len());
    for (index, parameter) in function.parameters.iter().enumerate() {
        let mut value = Message::new();
        let flags = parameter_flags(parameter);
        if flags != 0 {
            value.int32(FIELD_VALUE_PARAMETER_FLAGS, flags);
        }
        value.int32(
            FIELD_VALUE_PARAMETER_NAME,
            strings.string_index(&parameter.name),
        );
        let outer = function
            .parameter_outer_arguments
            .get(index)
            .map_or(&[][..], Vec::as_slice);
        let parameter_type = value_type_message_outer(strings, parameter, outer);
        value.message(FIELD_VALUE_PARAMETER_TYPE, parameter_type);
        if let Some(element) = &parameter.vararg_element {
            value.message(
                FIELD_VALUE_PARAMETER_VARARG_ELEMENT_TYPE,
                bound_message(strings, element),
            );
        }
        parameters.push(value);
    }
    let jvm_name = function
        .jvm_name
        .as_ref()
        .map(|name| strings.string_index(name));
    let jvm_signature = function
        .jvm_descriptor
        .as_ref()
        .map(|descriptor| strings.string_index(descriptor));

    let mut message = Message::new();
    message.int32(FIELD_FUNCTION_NAME, name);
    message.message(FIELD_FUNCTION_RETURN_TYPE, return_type);
    for type_parameter in type_parameters {
        message.message(FIELD_FUNCTION_TYPE_PARAMETER, type_parameter);
    }
    if let Some(receiver_type) = receiver_type {
        message.message(FIELD_FUNCTION_RECEIVER_TYPE, receiver_type);
    }
    for value in parameters {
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
    if function.version_requirement {
        message.int32(FIELD_FUNCTION_VERSION_REQUIREMENT, 0);
    }
    if function.definitely_not_null {
        message.int32(
            FIELD_FUNCTION_VERSION_REQUIREMENT,
            definitely_not_null_index,
        );
    }
    if jvm_name.is_some() || jvm_signature.is_some() {
        let mut signature = Message::new();
        if let Some(name) = jvm_name {
            signature.int32(FIELD_JVM_METHOD_SIGNATURE_NAME, name);
        }
        if let Some(index) = jvm_signature {
            signature.int32(FIELD_JVM_METHOD_SIGNATURE_DESC, index);
        }
        message.message(FIELD_FUNCTION_JVM_SIGNATURE, signature);
    }
    for annotation in &function.annotations {
        let value = annotation_message(strings, annotation);
        message.message(FIELD_FUNCTION_ANNOTATION, value);
    }
    message
}

pub fn encode_file_facade(
    functions: &[FunctionSignature],
    properties: &[PackagePropertySignature],
    type_aliases: &[TypeAliasSignature],
    local_delegates: &[LocalDelegatedSignature],
    module_name: Option<&str>,
    outers: &HashMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let mut strings = StringTable::with_outers(outers);
    let mut package = Message::new();
    // The members and the aliases are numbered in the order of their declarations, as kotlinc
    // numbers them; the messages are written field by field below.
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
        .chain(
            type_aliases
                .iter()
                .enumerate()
                .map(|(index, alias)| (alias.declared, 0, 2, index)),
        )
        .collect();
    members.sort_by_key(|(declared, order, kind, _)| (*declared, *order, *kind));
    let mut property_messages = Vec::with_capacity(properties.len());
    let mut function_messages = Vec::with_capacity(functions.len());
    let mut alias_messages = Vec::with_capacity(type_aliases.len());
    let (inline_any, dnn_any) = version_requirements_used(functions);
    // The table lists the inline entry first, so the definitely-not-null entry is 1 when there is one.
    let definitely_not_null_index = i32::from(inline_any);
    for (_, _, kind, index) in members {
        match kind {
            0 => property_messages.push(facade_property_message(&mut strings, &properties[index])),
            1 => function_messages.push(facade_function_message(
                &mut strings,
                &functions[index],
                definitely_not_null_index,
            )),
            _ => alias_messages.push(facade_alias_message(&mut strings, &type_aliases[index])),
        }
    }
    for message in property_messages {
        package.message(FIELD_PACKAGE_PROPERTY, message);
    }
    for message in function_messages {
        package.message(FIELD_PACKAGE_FUNCTION, message);
    }
    for message in alias_messages {
        package.message(FIELD_PACKAGE_TYPE_ALIAS, message);
    }
    // The local delegated properties are numbered after the members, as kotlinc numbers them (`main`, then `numbers`).
    for local in local_delegates {
        let property = local_delegated_message(&mut strings, local);
        package.message(FIELD_PACKAGE_LOCAL_DELEGATED_PROPERTY, property);
    }
    if inline_any || dnn_any {
        package.message(
            FIELD_PACKAGE_VERSION_TABLE,
            version_requirement_table(inline_any, dnn_any),
        );
    }
    if let Some(module) = module_name {
        package.int32(FIELD_MODULE_NAME, strings.string_index(module));
    }
    let mut data = strings.serialize_records();
    data.extend(package.into_bytes());
    (encode_bytes(&data), strings.into_strings())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{DEFAULT_FLAGS, FunctionSignature, encode_file_facade};

    fn unit_function(name: &str) -> FunctionSignature {
        FunctionSignature {
            type_parameter_offset: 0,
            annotations: Vec::new(),
            declared: 0,
            order: 0,
            jvm_name: None,
            receiver: None,
            name: name.to_owned(),
            type_parameters: Vec::new(),
            parameters: Vec::new(),
            return_type: "kotlin/Unit".to_owned(),
            return_nullable: false,
            return_arguments: Vec::new(),
            return_outer_arguments: Vec::new(),
            receiver_outer_arguments: Vec::new(),
            parameter_outer_arguments: Vec::new(),
            return_type_parameter: None,
            return_alias: None,
            return_extension: false,
            return_flexible: None,
            jvm_descriptor: None,
            version_requirement: false,
            definitely_not_null: false,
            flags: DEFAULT_FLAGS,
        }
    }

    #[test]
    fn single_unit_function_matches_kotlinc() {
        let (d1, d2) = encode_file_facade(
            &[unit_function("main")],
            &[],
            &[],
            &[],
            None,
            &HashMap::new(),
        );
        assert_eq!(d2, vec!["main".to_owned(), String::new()]);
        assert_eq!(d1.len(), 1);
        let bytes: Vec<u32> = d1[0].chars().map(u32::from).collect();
        assert_eq!(
            bytes,
            vec![0, 6, 10, 0, 10, 2, 16, 2, 26, 6, 16, 0, 26, 2, 48, 1]
        );
    }
}
