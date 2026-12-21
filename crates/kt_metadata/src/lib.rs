mod bit_encoding;
mod class;
pub mod model;
mod module;
mod package;
mod proto;
mod reader;
mod string_table;
mod suspend_lambda;

pub use bit_encoding::encode_bytes;
pub use class::{
    ABSTRACT_MODALITY, ANNOTATION_KIND, COMPANION_KIND, ConstructorSignature, ENUM_HAS_ENTRIES,
    ENUM_KIND, FUN_INTERFACE, INTERFACE_JVM_FLAGS, INTERFACE_KIND, OBJECT_KIND, PRIVATE_VISIBILITY,
    PROTECTED_VISIBILITY, PropertySignature, SEALED_MODALITY, encode_class,
};
pub use module::{ModulePart, serialize_module};
pub use package::{
    AliasRef, DATA_CLASS, DECLARES_DEFAULT_VALUE, DEFAULT_FLAGS, DELEGATION_MEMBER,
    FunctionSignature, INFIX_FUNCTION, LocalDelegatedSignature, METADATA_VERSION, MetaAnnotation,
    MetaValue, OPEN_MODALITY, OPERATOR_FUNCTION, PROJECTION_IN, PROJECTION_OUT, PROJECTION_STAR,
    PackagePropertySignature, RETURN_VALUE_STATUS, RETURN_VALUE_STATUS_IGNORABLE,
    SYNTHESIZED_MEMBER, TypeAliasSignature, TypeArgRef, TypeParamRef, TypeParameterSignature,
    TypeSignature, VALUE_CLASS, ValueParameter, encode_file_facade,
};

pub use suspend_lambda::encode_suspend_lambda;

pub use reader::{
    BuiltinClass, Builtins, DEFAULT_FUNCTION_FLAGS, FUNCTION_FLAG_INLINE,
    PARAMETER_DECLARES_DEFAULT, PackageFunction, PackageMemberNames, Parameter as LibraryParameter,
    Type as LibraryType, decode_bytes, read_builtins, read_module_package_parts,
    read_package_functions, read_package_member_names,
};
