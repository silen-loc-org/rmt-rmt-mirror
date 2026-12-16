//! JVM class file writer. It assigns constant pool indices in the order ASM does, because the
//! Kotlin compiler writes class files through ASM and byte-identical output depends on that order.

mod class_writer;
mod constant_pool;
mod method;
mod reader;

pub use class_writer::{AnnotationValue, ClassWriter};
pub use constant_pool::{Bootstrap, BootstrapArgument};
pub use method::{IntCompare, IntOp, Label, Method, MethodWriter, VerificationType};
pub use reader::{
    ClassInfo, InnerClassEntry, Instruction, JavaClass, JavaMember, KotlinMetadata, LocalVariable,
    Member, MethodCode, MethodInfo, Op, SourceRange, kotlin_stratum_ranges, read_access_flags,
    read_class, read_java_class, read_kotlin_metadata, read_method_code,
    read_source_debug_extension, read_source_file,
};
