mod bit_encoding;
mod class;
mod module;
mod package;
mod proto;
mod reader;
mod string_table;

pub use bit_encoding::encode_bytes;
pub use class::{ConstructorSignature, PropertySignature, encode_class};
pub use module::serialize_module;
pub use package::{FunctionSignature, METADATA_VERSION, ValueParameter, encode_file_facade};

pub use reader::{
    DEFAULT_FUNCTION_FLAGS, FUNCTION_FLAG_INLINE, PackageFunction, Parameter as LibraryParameter,
    Type as LibraryType, decode_bytes, read_package_functions,
};
