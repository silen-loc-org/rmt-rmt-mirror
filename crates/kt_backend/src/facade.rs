//! The file facade of a source file: the class that holds its top-level functions, with the
//! `main(String[])` entry point kotlinc adds for a `main` function, and `kotlin.Metadata`.

use crate::module::Module;

use kt_asm::annotation::AnnotationValue;

use kt_asm::opcodes as op;

use kt_asm::symbols::Constant;

use kt_asm::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, Insn, LocalVariableNode, MethodNode,
};

use kt_front::check::CheckedFunction;

use kt_front::check::CheckedProperty;

use kt_front::fir::{Capture, Expr, Statement};

use kt_front::symbols::{FunctionSymbol, Modality, Origin, Owner, Visibility};

use kt_metadata::{
    ABSTRACT_MODALITY, DEFAULT_FLAGS, FUNCTION_FLAG_INLINE, FunctionSignature, INFIX_FUNCTION,
    METADATA_VERSION, MetaAnnotation, MetaValue, OPEN_MODALITY, OPERATOR_FUNCTION,
    TypeAliasSignature, ValueParameter, encode_file_facade,
};

use std::rc::Rc;

mod class;
mod local_functions;
mod lower_function;
mod multifile_stubs;
pub use class::*;
pub use local_functions::*;
pub use lower_function::*;
pub use multifile_stubs::*;

const LAZY: &str = "Lkotlin/Lazy;";

/// The `ReadWriteProperty` of a top-level `var` delegated to `Delegates.observable` or `vetoable`.
const READ_WRITE: &str = "Lkotlin/properties/ReadWriteProperty;";

const DELEGATED_PROPERTIES: &str = "$$delegatedProperties";

const DELEGATED_PROPERTIES_DESC: &str = "[Lkotlin/reflect/KProperty;";

/// Whether a top-level property's delegate is a `kotlin.properties` interface (`Delegates.observable`,
/// `vetoable`), read through `ReadWriteProperty` and listed in `$$delegatedProperties`.
pub(crate) fn interface_delegate(property: &CheckedProperty<'_>) -> bool {
    property.delegate.is_some()
        && property
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| accessors.interface)
}

use crate::code::{self, Code, Fields};

/// Class file version of Java 8, the default JVM target of kotlinc 2.4.
pub const JAVA_8_MAJOR_VERSION: i32 = 52;

/// `k` of `kotlin.Metadata`: 2 marks a file facade.
const FILE_FACADE_KIND: i32 = 2;

/// `xi` of `kotlin.Metadata` for a plain file facade.
const FILE_FACADE_EXTRA_FLAGS: i32 = 48;

/// `k` of `kotlin.Metadata` for a class.
pub const CLASS_KIND: i32 = 1;

/// The metadata kind of a synthetic class, such as `$DefaultImpls`.
const SYNTHETIC_CLASS_KIND: i32 = 3;

/// The `xi` flags that kotlinc writes into the metadata of `$DefaultImpls`.
const DEFAULT_IMPLS_EXTRA_FLAGS: i32 = 816;

/// A `@Deprecated` annotation of a function: the annotation in the class file and in the metadata.
#[derive(Clone)]
pub struct Deprecation {
    pub(crate) class_file: AnnotationNode,
    pub meta: MetaAnnotation,
}

/// Lambda methods of a declaration, by the declaration's line.
/// The lambdas of each declaration, keyed by its line and then its position in the file's tokens
/// (`order`), which orders the declarations on one line.
type LambdaGroups = Vec<((u32, u32), Vec<MethodNode>)>;

const OBJECT: &str = "Ljava/lang/Object;";

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";

const NULLABLE: &str = "Lorg/jetbrains/annotations/Nullable;";

/// A JVM annotation of a function declaration that the backend writes itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum JvmAnnotation {
    Static,
    Overloads,
    Name,
}

/// The type parameters of a property by id and name.
type PropertyScope = Vec<(kt_front::types::TypeParamId, String)>;

/// `k` of `kotlin.Metadata` for the facade of a multifile class, which holds the names of its parts.
const MULTIFILE_FACADE_KIND: i32 = 4;

/// `k` of `kotlin.Metadata` for a multifile part: a file's declarations, with the facade in `xs`.
const MULTIFILE_PART_KIND: i32 = 5;
