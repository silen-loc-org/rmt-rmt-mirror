//! The class file of one source class: its fields and constructor, its getters, its member functions,
//! and `kotlin.Metadata`. Only the shape the fixtures use is lowered: a public final class whose only
//! supertype is `Any`, a primary constructor whose parameters are all either `val` properties or
//! plain parameters, no other property, and final member functions.

use crate::module::Module;

use kt_asm::opcodes as op;

use kt_asm::symbols::Constant;

use kt_asm::tree::{ClassNode, FieldNode, InnerClassNode, Insn, MethodNode};

use kt_front::check::{CheckedClass, CheckedFunction};

use kt_front::fir::{Capture, Expr};

use kt_front::symbols::FunctionSymbol;

use kt_front::symbols::{ClassKind, Modality, Origin, Owner, Visibility};

use kt_front::types::{Type, TypeArg, Variance};

use kt_metadata::{
    ABSTRACT_MODALITY, COMPANION_KIND, ConstructorSignature, DEFAULT_FLAGS, DELEGATION_MEMBER,
    ENUM_HAS_ENTRIES, ENUM_KIND, FUN_INTERFACE, FunctionSignature, INTERFACE_JVM_FLAGS,
    INTERFACE_KIND, OBJECT_KIND, OPEN_MODALITY, OPERATOR_FUNCTION, PRIVATE_VISIBILITY,
    PROTECTED_VISIBILITY, PropertySignature, RETURN_VALUE_STATUS, RETURN_VALUE_STATUS_IGNORABLE,
    SEALED_MODALITY, SYNTHESIZED_MEMBER, TypeArgRef, ValueParameter, encode_class,
};

use crate::code::{self, Code, Fields, TypeScope};

use crate::data;

use crate::data::method;

mod annotation_class;
mod anonymous_class;
mod companion_class;
mod constructor_method;
mod delegated_member_signature;
mod delegation_members;
mod enum_class;
mod java_collection_bridges;
mod lower;
mod member_extension;
pub(crate) use annotation_class::*;
pub use anonymous_class::*;
pub use companion_class::*;
pub(crate) use constructor_method::*;
pub(crate) use delegated_member_signature::*;
pub use delegation_members::*;
pub(crate) use enum_class::*;
pub(crate) use java_collection_bridges::*;
pub use lower::*;
use member_extension::*;

const OBJECT_DESCRIPTOR: &str = "Ljava/lang/Object;";

/// `Flags.IS_INNER`: the metadata flag of an inner class (bit 9).
const INNER_CLASS_FLAG: i32 = 1 << 9;

use crate::facade::{
    self, CLASS_KIND, JAVA_8_MAJOR_VERSION, annotation, lower_function, metadata_annotation,
    nullability,
};

const NOT_NULL: &str = "Lorg/jetbrains/annotations/NotNull;";

const LAZY: &str = "Lkotlin/Lazy;";

/// The id of the primary constructor's parameter at `index`: the checker declares them first.
const MARKER_DESCRIPTOR: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";

/// The `LOCAL` visibility of a local class, in the class flags of its metadata (`5 << 1`).
const LOCAL_VISIBILITY: i32 = 5 << 1;

/// The secondary constructors of a class, generated as the primary constructor's steps pass them: called with the
/// `order` of the next step (or `None` for the end), on the markers' count the steps share.
type MarkerHook<'h> =
    dyn FnMut(Option<u32>, &mut std::collections::HashMap<String, u32>) -> Result<(), String> + 'h;

/// The hook of a method with no secondary constructors to generate.
fn no_secondaries(
    _: Option<u32>,
    _: &mut std::collections::HashMap<String, u32>,
) -> Result<(), String> {
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// A local the members of a local class read (row 15u37d3): its constructor parameter `$name`, which is
/// the first parameters, and its `final synthetic` field when a member reads it.
pub(crate) struct LocalCapture {
    pub id: kt_front::fir::LocalId,
    pub name: String,
    pub ty: Type,
    pub descriptor: String,
    /// The generic signature of the parameter, if its type has type arguments.
    pub generic: Option<String>,
    pub field: bool,
    pub field_signature: Option<String>,
}

/// `ReturnValueStatus.MUST_USE` in the property flags (`Flags.RETURN_VALUE_STATUS_PROPERTY`).
const MUST_USE_PROPERTY: i32 = 1 << 17;

/// The `$$delegatedProperties` array field and its descriptor (kotlinc `PropertyReferenceLowering`).
const DELEGATED_PROPERTIES: &str = "$$delegatedProperties";

const DELEGATED_PROPERTIES_DESC: &str = "[Lkotlin/reflect/KProperty;";
const READ_WRITE_PROPERTY: &str = "Lkotlin/properties/ReadWriteProperty;";

/// Whether a companion's `Delegates` properties are all lowered: `Delegates.observable` or `vetoable` of a type
/// `interface_value_cast` accepts, not with a `private set` (rows 15r44a1a2c2, 15r44a1a2c4, 15r44a1a2c9 for a `private`
/// property). Derived from kotlinc output (probes `compdeleg15r44a1a2c2`, `compveto15r44a1a2c4`, `comppriv15r44a1a2c9`).
fn companion_delegates_lowered(checked: &CheckedClass<'_>) -> bool {
    checked
        .property_initializers
        .iter()
        .filter_map(|initialized| {
            initialized
                .delegate_accessors
                .as_ref()
                .map(|accessors| (initialized, accessors))
        })
        .all(|(initialized, accessors)| {
            accessors.interface
                && !code::private_setter(&initialized.symbol)
                && code::descriptor(&initialized.symbol.ty)
                    .is_ok_and(|d| interface_value_cast(&initialized.symbol.name, &d).is_ok())
                && initialized
                    .delegate
                    .as_ref()
                    .is_some_and(is_observable_or_not_null_call)
        })
}

/// Whether a delegate is `Delegates.observable`, `vetoable` or `notNull` (rows 15r44a1a2c2, 15r44a1a2d2a1): a companion
/// or a class member of these is lowered through `ReadWriteProperty` accessors. Derived from kotlinc output (probes
/// `compnn15r44a1a2d2a1`, `memnn15r44a1a2d2a1`): `notNull` is a `Delegates` member too, with no argument.
pub(crate) fn is_observable_or_not_null_call(delegate: &Expr<'_>) -> bool {
    matches!(delegate, Expr::Call { function, .. }
        if matches!(function.name.as_str(), "observable" | "vetoable")
            || (function.name == "notNull"
                && matches!(&function.owner, Owner::Class(owner)
                    if owner.package == "kotlin.properties" && owner.relative == "Delegates")))
}

/// The unboxing of a `Map` value read as a property's type: `checkcast Number; intValue` for an `Int`,
/// `longValue` for a `Long`, `checkcast` of the class for a reference type. Other types are refused
/// The unboxing of a `Map` value: the owner, method and descriptor of its call, if any, and the cast's class.
pub(crate) type MapValueCast = (
    Option<(&'static str, &'static str, &'static str)>,
    Option<String>,
);

/// The member functions' local user delegates of a class, as `(name, var, position)`: `position` is the local's index
/// among all the class's local delegated properties, which names its reference `<v#position>` (derived from kotlinc
/// output, probe `memberdeleg15u35a2b`). A `Map` delegate is a user delegate here too.
/// One entry of a plain class's `$$delegatedProperties`: a user-delegated property (its getter's signature, and
/// whether it is a `var`), or a member function's local user delegate (its name, whether it is a `var`, and its
/// position among the class's local delegates, which names its reference `<v#N>`).
enum DelegatedRef {
    Property(String, String, bool),
    Local(String, bool, usize),
}

/// The modality bits of an open and of an abstract property's flags.
const OPEN_BITS: i32 = 1 << 4;

const ABSTRACT_BITS: i32 = 2 << 4;

/// The `hasConstant` flag: a property whose initializer is a literal.
pub(crate) const HAS_CONSTANT_BIT: i32 = 1 << 13;

const ENUM_CONSTRUCTOR_DESCRIPTOR: &str = "(Ljava/lang/String;I)V";

/// `private C(String $enum$name, int $enum$ordinal) { super($enum$name, $enum$ordinal); }`, with the
/// generic signature `()V` that leaves the two synthetic parameters out.
/// The arguments of the enum entries, and what they are lowered with.
struct EnumArguments<'r, 'a> {
    calls: &'r [Option<Expr<'a>>],
    locals: &'r [kt_front::fir::Local],
    constructor: &'r str,
    facades: &'r Module<'a>,
}

/// Computes the substituted JVM parameter list and return descriptor for an inherited interface
/// default method under `subst` (e.g. `LensInjector<OUT, Request>.inject<R : IN>(value: OUT, target: R): R`
/// erases `R` through its substituted upper bound `Request` to `(Object, Request)Request`).
type SubstitutedDefault = (Vec<(String, String, bool)>, String, bool);

/// The JVM interface names of the interface supertypes of a class (a function type is its JVM
/// interface), and their Kotlin names with their type arguments, which the metadata records.
/// The metadata of the interfaces of a class: each interface's class name and its type arguments.
type SupertypeMetadata = Vec<(
    String,
    Vec<kt_metadata::TypeArgRef>,
    Option<kt_metadata::AliasRef>,
)>;

/// The `IS_VAR` flag of a property, which a `var` sets.
const IS_VAR_BIT: i32 = 1 << 8;

/// The `HAS_SETTER` flag of a property, which a `var` sets (the default flags are 518).
const HAS_SETTER_BIT: i32 = 1 << 10;

/// The `IS_LATEINIT` flag of a property.
const LATEINIT_BIT: i32 = 1 << 12;

/// The class flags of a local class: its visibility is local.
const LOCAL_CLASS_FLAGS: i32 = 10;

/// The class kind `ENUM_ENTRY` (3) in the class flags (bits 6 to 8).
const ENUM_ENTRY_CLASS_KIND: i32 = 3 << 6;

/// A constructor parameter of an anonymous object: a captured value (with its field, if the members
/// use it) or a value that only the superclass call takes (without one).
struct AnonymousParameter {
    field: Option<String>,
    parameter: String,
    descriptor: String,
    local: Option<kt_front::fir::LocalId>,
    /// The generic form of the parameter's type, when a `Signature` writes it.
    generic: Option<String>,
    /// The key of the receiver that a constructor-only parameter holds (`this` of an extension).
    receiver: Option<u32>,
    /// The captured `this` of the enclosing class (`this$0`, or the `$receiver` a constructor reads for its
    /// initializers without a field).
    outer_this: bool,
}

/// The constructor flag of a secondary constructor (`IS_SECONDARY`).
const SECONDARY_CONSTRUCTOR_FLAG: i32 = 1 << 4;

/// The visibility of an internal declaration in the metadata flags: 0.
const INTERNAL_VISIBILITY: i32 = 0;

/// What a special bridge returns when one of its first `checked` arguments is not of the
/// member's parameter type.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt
// (`SpecialMethodWithDefaultInfo`: `defaultValueGenerator`, `argumentsToCheck`)
#[derive(Clone, Copy)]
struct SpecialDefault {
    value: SpecialValue,
    checked: usize,
    /// The checked argument is a mutable collection: its check is the `TypeIntrinsics` method
    /// (`isMutableList`, `isMutableSet`, ...), not `instanceof` (`contains(Object)` of
    /// `Holder : List<MutableList<out Any>>`).
    mutable_check: Option<&'static str>,
    /// The check accepts `null` first (`x == null || x is Int`): `MutableCollection.remove` of a boxed
    /// primitive element; `contains` and `indexOf` check with `instanceof` alone.
    null_accepted: bool,
}

#[derive(Clone, Copy)]
enum SpecialValue {
    /// `iconst_0` (`false`), `aconst_null` or `iconst_m1`.
    Constant(i32),
    /// The second argument (`getOrDefault`'s default value).
    SecondArgument,
}

/// The special bridges of a member that implements a built-in member of another JVM name or
/// signature (`containsKey(String)` for `Map.containsKey(Object)`, `getSize()` for `size()`): the
/// one of the built-in's erased signature first, synthetic, when it differs from the member's
/// signature with the checked parameter taken as `Object`, then that one; both are final. With a
/// default, the first argument is checked to be of the member's parameter type, and the default is
/// returned if it is not. They are on the class's line.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (`addSpecialBridge`, the unsubstituted special bridge before the substituted one;
// `parameterTypeCheck`), flags derived from kotlinc output.
/// The boxed classes of the primitive types: their special-bridge checks accept `null`.
const BOXED_PRIMITIVES: [&str; 8] = [
    "java/lang/Integer",
    "java/lang/Long",
    "java/lang/Short",
    "java/lang/Byte",
    "java/lang/Character",
    "java/lang/Boolean",
    "java/lang/Float",
    "java/lang/Double",
];

/// The members of an interface delegation that a class does not declare: their methods (in the
/// order kotlinc's fake-override builder lists them, `lookup::delegable_members`), the bridges of
/// the delegated functions that override a function of another erasure, and their metadata.
struct DelegationMembers {
    methods: Vec<MethodNode>,
    bridges: Vec<MethodNode>,
    functions: Vec<FunctionSignature>,
    properties: Vec<PropertySignature>,
}
