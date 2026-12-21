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
mod map_delegate;
mod multifile_stubs;
pub use class::*;
pub use local_functions::*;
pub use lower_function::*;
pub use multifile_stubs::*;

const LAZY: &str = "Lkotlin/Lazy;";

/// The `ReadWriteProperty` of a top-level property delegated to `Delegates.observable`, `vetoable` or `notNull`.
const READ_WRITE: &str = "Lkotlin/properties/ReadWriteProperty;";

const DELEGATED_PROPERTIES: &str = "$$delegatedProperties";

const DELEGATED_PROPERTIES_DESC: &str = "[Lkotlin/reflect/KProperty;";

/// Whether a top-level property's delegate is a `kotlin.properties` interface (`Delegates.observable`,
/// `vetoable`, `notNull`), read through `ReadWriteProperty` and listed in `$$delegatedProperties`. A `val` of it has a
/// getter only (row 15r44a1a2d2a, 15r44a1a2d2b).
pub(crate) fn interface_delegate(property: &CheckedProperty<'_>) -> bool {
    property.delegate.is_some()
        && property
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| accessors.interface)
}

/// Whether a top-level property's delegate is a user class's, with `getValue` (and `setValue` for a `var`) as its
/// member operators: its field holds the delegate, and its accessors call it with `null` as `thisRef`, as the
/// class's do (derived from kotlinc output, probes `pval`, `pvar`, `ptwo`). Neither `lazy`, a `kotlin.properties`
/// interface nor a `Map` (row 15r44a1a3).
pub(crate) fn user_delegate(property: &CheckedProperty<'_>) -> bool {
    property.delegate.is_some()
        && property
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| !accessors.interface && !accessors.map)
}

/// Whether a top-level property's delegate is a `Map` (`by map`, or `by` a top-level property that holds a map):
/// its accessors read the map through `MapsKt` (`facade/map_delegate.rs`, row 15r44a1a7a3).
pub(crate) fn map_delegate(property: &CheckedProperty<'_>) -> bool {
    property.delegate.is_some()
        && property
            .delegate_accessors
            .as_ref()
            .is_some_and(|accessors| accessors.map)
}

/// Whether a top-level property's delegate is listed in the file's `$$delegatedProperties`: a `Delegates` one, a user
/// delegate (`facade/class.rs`, `emit_file_delegated_properties`) or a `Map` one.
pub(crate) fn listed_delegate(property: &CheckedProperty<'_>) -> bool {
    interface_delegate(property) || user_delegate(property) || map_delegate(property)
}

/// The name of a top-level delegated property's field: `name$delegate`. A second delegated property of the same name (an
/// extension on another receiver: `val String.tag by` and `val Int.tag by`) gets `name$delegate$1`, a third `$2`, numbered
/// in declaration order (derived from kotlinc output, probes `dup2`, `dup3`, `mix`, `mixvar`; the upstream files
/// `JvmPropertiesLowering.kt` and `PropertyReferenceDelegationLowering.kt` at the pinned commit hold no such rule).
pub(crate) fn delegate_field_name(
    property: &CheckedProperty<'_>,
    properties: &[CheckedProperty<'_>],
) -> String {
    let base = format!("{}$delegate", property.symbol.name);
    let same: Vec<&CheckedProperty<'_>> = properties
        .iter()
        .filter(|other| other.delegate.is_some() && other.symbol.name == property.symbol.name)
        .collect();
    match same
        .iter()
        .position(|other| std::rc::Rc::ptr_eq(&other.symbol, &property.symbol))
    {
        Some(position) if position > 0 => format!("{base}${position}"),
        _ => base,
    }
}

/// The descriptor of a user delegate's field: the delegate's class, the type of the `by` expression (derived from
/// kotlinc output, probe `pval`: `private static final Plain top$delegate`). `None` for any other delegate.
pub(crate) fn user_delegate_descriptor(
    property: &CheckedProperty<'_>,
) -> Result<Option<String>, String> {
    match property
        .delegate
        .as_ref()
        .filter(|_| user_delegate(property))
    {
        Some(delegate) => code::descriptor(&delegate.ty()).map(Some),
        None => Ok(None),
    }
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
