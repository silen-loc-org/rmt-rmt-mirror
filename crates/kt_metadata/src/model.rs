//! The declarations that Kotlin metadata describes, read in full: classes and packages, with their
//! type parameters, supertypes, members and the JVM signatures of the members.
//!
//! Kotlin: core/metadata/src/metadata.proto (messages and field numbers),
//! core/metadata.jvm/src/jvm_metadata.proto (JVM signatures, extension 100),
//! core/metadata/src/org/jetbrains/kotlin/metadata/deserialization/Flags.java (flag layouts).

use crate::reader::{Value, decode_bytes, fields, int, message, read_string_table};

/// Visibility, from the flags (`ProtoBuf.Visibility`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MVisibility {
    Internal,
    Private,
    Protected,
    Public,
    PrivateToThis,
    Local,
}

/// Modality, from the flags (`ProtoBuf.Modality`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MModality {
    Final,
    Open,
    Abstract,
    Sealed,
}

/// The kind of a class (`ProtoBuf.Class.Kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MClassKind {
    Class,
    Interface,
    EnumClass,
    EnumEntry,
    AnnotationClass,
    Object,
    CompanionObject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MVariance {
    In,
    Out,
    Invariant,
}

/// What a type names: a class (`kotlin/collections/Map.Entry`: slashes between packages, dots
/// between nested classes), a type parameter by id or by name, or a typealias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MClassifier {
    Class(String),
    TypeParameter(i32),
    TypeParameterName(String),
    TypeAlias(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MTypeArgument {
    Star,
    Type { variance: MVariance, ty: MType },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MType {
    pub classifier: MClassifier,
    pub arguments: Vec<MTypeArgument>,
    pub nullable: bool,
    /// `Flags.SUSPEND_TYPE` and `Flags.DEFINITELY_NOT_NULL_TYPE`.
    pub flags: i32,
    /// The upper bound of a flexible type; the type itself is the lower bound.
    pub flexible_upper_bound: Option<Box<MType>>,
    /// The type of the outer class of an inner class.
    pub outer: Option<Box<MType>>,
    /// The typealias the type was written as.
    pub abbreviation: Option<Box<MType>>,
    /// The classes of the annotations on the type, such as `kotlin/ExtensionFunctionType`
    /// (`Type.annotation`, field 100; field 150 in builtins).
    pub annotations: Vec<String>,
    /// The `name` argument of `@kotlin/ParameterName` on a function-type parameter, when present.
    pub parameter_name: Option<String>,
}

impl MType {
    /// A function type with a receiver: annotated `@ExtensionFunctionType`.
    pub fn is_extension_function_type(&self) -> bool {
        self.annotations
            .iter()
            .any(|a| a == "kotlin/ExtensionFunctionType")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MTypeParameter {
    pub id: i32,
    pub name: String,
    pub reified: bool,
    pub variance: MVariance,
    pub upper_bounds: Vec<MType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MValueParameter {
    pub flags: i32,
    pub name: String,
    pub ty: MType,
    pub vararg_element: Option<MType>,
}

impl MValueParameter {
    pub fn declares_default(&self) -> bool {
        self.flags & (1 << 1) != 0
    }
    pub fn is_crossinline(&self) -> bool {
        self.flags & (1 << 2) != 0
    }
    pub fn is_noinline(&self) -> bool {
        self.flags & (1 << 3) != 0
    }
}

/// A JVM method or field signature from the metadata's extension; either part may be left out, when
/// it is the one the compiler derives.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MJvmSignature {
    pub name: Option<String>,
    pub descriptor: Option<String>,
}

/// An expression of a contract (`Expression`): a parameter reference (0 is the receiver,
/// `i + 1` the value parameter `i`) tested for `null` or for a type, a constant, or a conjunction
/// or disjunction. Flags: bit 0 negated, bit 1 the `null` check.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MExpression {
    pub flags: i32,
    pub parameter: Option<i32>,
    /// `TRUE` 0, `FALSE` 1, `NULL` 2.
    pub constant: Option<i32>,
    pub is_instance: Option<MType>,
    pub and: Vec<MExpression>,
    pub or: Vec<MExpression>,
}

/// An effect of a contract (`Effect`): `returns(value) implies condition`, `returnsNotNull()`,
/// or `callsInPlace(parameter, kind)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MEffect {
    /// `RETURNS_CONSTANT` 0, `CALLS` 1, `RETURNS_NOT_NULL` 2, `RETURNS_RESULT_OF` 3.
    pub effect_type: i32,
    pub arguments: Vec<MExpression>,
    pub conclusion: Option<MExpression>,
    pub kind: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MFunction {
    pub flags: i32,
    pub name: String,
    pub type_parameters: Vec<MTypeParameter>,
    pub receiver: Option<MType>,
    pub context_parameters: Vec<MValueParameter>,
    pub value_parameters: Vec<MValueParameter>,
    pub return_type: MType,
    pub jvm: Option<MJvmSignature>,
    /// The function's contract (`Function.contract`, field 32).
    pub contract: Vec<MEffect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MPropertyJvm {
    pub field: Option<MJvmSignature>,
    pub synthetic_method: Option<MJvmSignature>,
    pub getter: Option<MJvmSignature>,
    pub setter: Option<MJvmSignature>,
    pub delegate_method: Option<MJvmSignature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MProperty {
    pub flags: i32,
    pub name: String,
    pub type_parameters: Vec<MTypeParameter>,
    pub receiver: Option<MType>,
    pub return_type: MType,
    pub setter_parameter: Option<MValueParameter>,
    pub getter_flags: Option<i32>,
    pub setter_flags: Option<i32>,
    pub jvm: MPropertyJvm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MConstructor {
    pub flags: i32,
    pub value_parameters: Vec<MValueParameter>,
    pub jvm: Option<MJvmSignature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MTypeAlias {
    pub flags: i32,
    pub name: String,
    pub type_parameters: Vec<MTypeParameter>,
    pub underlying: MType,
    pub expanded: MType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MClass {
    pub flags: i32,
    /// The class's name, as a type's class name is written (`kotlin/collections/Map.Entry`).
    pub name: String,
    pub companion_object: Option<String>,
    pub type_parameters: Vec<MTypeParameter>,
    pub supertypes: Vec<MType>,
    pub nested_classes: Vec<String>,
    pub constructors: Vec<MConstructor>,
    pub functions: Vec<MFunction>,
    pub properties: Vec<MProperty>,
    pub typealiases: Vec<MTypeAlias>,
    pub enum_entries: Vec<String>,
    pub sealed_subclasses: Vec<String>,
    pub inline_class_underlying: Option<(String, MType)>,
}

impl MClass {
    pub fn visibility(&self) -> MVisibility {
        visibility(self.flags)
    }
    pub fn modality(&self) -> MModality {
        modality(self.flags)
    }
    pub fn kind(&self) -> MClassKind {
        match (self.flags >> 6) & 7 {
            1 => MClassKind::Interface,
            2 => MClassKind::EnumClass,
            3 => MClassKind::EnumEntry,
            4 => MClassKind::AnnotationClass,
            5 => MClassKind::Object,
            6 => MClassKind::CompanionObject,
            _ => MClassKind::Class,
        }
    }
    pub fn is_inner(&self) -> bool {
        self.flags & (1 << 9) != 0
    }
    pub fn is_data(&self) -> bool {
        self.flags & (1 << 10) != 0
    }
    pub fn is_value(&self) -> bool {
        self.flags & (1 << 13) != 0
    }
    pub fn is_fun_interface(&self) -> bool {
        self.flags & (1 << 14) != 0
    }
}

/// The members of a file facade, a multifile part, or the package part of a builtins file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MPackage {
    pub functions: Vec<MFunction>,
    pub properties: Vec<MProperty>,
    pub typealiases: Vec<MTypeAlias>,
}

pub fn visibility(flags: i32) -> MVisibility {
    match (flags >> 1) & 7 {
        0 => MVisibility::Internal,
        1 => MVisibility::Private,
        2 => MVisibility::Protected,
        4 => MVisibility::PrivateToThis,
        5 => MVisibility::Local,
        _ => MVisibility::Public,
    }
}

pub fn modality(flags: i32) -> MModality {
    match (flags >> 4) & 3 {
        1 => MModality::Open,
        2 => MModality::Abstract,
        3 => MModality::Sealed,
        _ => MModality::Final,
    }
}

/// Function flags (`Flags.MEMBER_KIND` and after).
pub mod function_flags {
    /// `Flags.RETURN_VALUE_STATUS_FUNCTION`: a 2-bit `ReturnValueStatus` at bit 16 (1 must use, 2 explicitly ignorable).
    pub fn return_value_status(flags: i32) -> i32 {
        (flags >> 16) & 3
    }
    pub fn member_kind(flags: i32) -> i32 {
        (flags >> 6) & 3
    }
    pub fn is_operator(flags: i32) -> bool {
        flags & (1 << 8) != 0
    }
    pub fn is_infix(flags: i32) -> bool {
        flags & (1 << 9) != 0
    }
    pub fn is_inline(flags: i32) -> bool {
        flags & (1 << 10) != 0
    }
    pub fn is_tailrec(flags: i32) -> bool {
        flags & (1 << 11) != 0
    }
    pub fn is_external(flags: i32) -> bool {
        flags & (1 << 12) != 0
    }
    pub fn is_suspend(flags: i32) -> bool {
        flags & (1 << 13) != 0
    }
}

/// Property flags (`Flags.IS_VAR` and after).
pub mod property_flags {
    pub fn is_var(flags: i32) -> bool {
        flags & (1 << 8) != 0
    }
    pub fn has_getter(flags: i32) -> bool {
        flags & (1 << 9) != 0
    }
    pub fn has_setter(flags: i32) -> bool {
        flags & (1 << 10) != 0
    }
    pub fn is_const(flags: i32) -> bool {
        flags & (1 << 11) != 0
    }
    pub fn is_lateinit(flags: i32) -> bool {
        flags & (1 << 12) != 0
    }
    pub fn is_delegated(flags: i32) -> bool {
        flags & (1 << 15) != 0
    }
}

/// Constructor flags: `Flags.IS_SECONDARY`.
pub fn is_secondary_constructor(flags: i32) -> bool {
    flags & (1 << 4) != 0
}

/// Accessor flags: `Flags.IS_NOT_DEFAULT` and after.
pub mod accessor_flags {
    pub fn is_not_default(flags: i32) -> bool {
        flags & (1 << 6) != 0
    }
    pub fn is_inline(flags: i32) -> bool {
        flags & (1 << 8) != 0
    }
}

const DEFAULT_CLASS_FLAGS: i32 = 6;
const DEFAULT_FUNCTION_FLAGS: i32 = 6;
const DEFAULT_PROPERTY_FLAGS: i32 = 518;
const DEFAULT_CONSTRUCTOR_FLAGS: i32 = 6;
const DEFAULT_TYPEALIAS_FLAGS: i32 = 6;
const JVM_SIGNATURE: u32 = 100;

/// How names are found: JVM string tables, or the string and qualified-name tables of builtins.
trait Names {
    fn string(&self, index: i64) -> Result<String, String>;
    fn class_name(&self, index: i64) -> Result<String, String>;
}

struct JvmNames(Vec<String>);

impl Names for JvmNames {
    fn string(&self, index: i64) -> Result<String, String> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.0.get(index))
            .cloned()
            .ok_or_else(|| format!("string index {index} out of range"))
    }
    fn class_name(&self, index: i64) -> Result<String, String> {
        self.string(index)
    }
}

struct BuiltinNames {
    strings: Vec<String>,
    /// Parent, short name index, and whether the entry is a class.
    qualified: Vec<(i64, usize, bool)>,
}

impl Names for BuiltinNames {
    fn string(&self, index: i64) -> Result<String, String> {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.strings.get(index))
            .cloned()
            .ok_or_else(|| format!("string index {index} out of range"))
    }
    fn class_name(&self, index: i64) -> Result<String, String> {
        let mut package = Vec::new();
        let mut classes = Vec::new();
        let mut current = index;
        while current >= 0 {
            let (parent, short, class) = *usize::try_from(current)
                .ok()
                .and_then(|at| self.qualified.get(at))
                .ok_or("qualified name index out of range")?;
            let name = self
                .strings
                .get(short)
                .cloned()
                .ok_or("string index out of range")?;
            if class {
                classes.push(name);
            } else {
                package.push(name);
            }
            current = parent;
        }
        package.reverse();
        classes.reverse();
        Ok(if package.is_empty() {
            classes.join(".")
        } else {
            format!("{}/{}", package.join("/"), classes.join("."))
        })
    }
}

struct Reader<'n> {
    names: &'n dyn Names,
    /// The type table of the enclosing class or package, if it has one.
    types: Vec<(Vec<u8>, bool)>,
}

fn usize_of(value: Value<'_>) -> Result<usize, String> {
    usize::try_from(int(value)?).map_err(|e| e.to_string())
}

fn packed(value: Value<'_>) -> Result<Vec<i64>, String> {
    match value {
        Value::Varint(single) => Ok(vec![single as i64]),
        Value::Bytes(bytes) => {
            let mut out = Vec::new();
            let mut position = 0;
            while position < bytes.len() {
                out.push(crate::reader::varint(bytes, &mut position)? as i64);
            }
            Ok(out)
        }
    }
}

fn read_type_table(bytes: &[u8]) -> Result<Vec<(Vec<u8>, bool)>, String> {
    let mut types = Vec::new();
    let mut first_nullable = -1i64;
    for (field, value) in fields(bytes)? {
        match field {
            1 => types.push(message(value)?.to_vec()),
            2 => first_nullable = int(value)?,
            _ => {}
        }
    }
    Ok(types
        .into_iter()
        .enumerate()
        .map(|(index, bytes)| {
            let nullable = first_nullable >= 0 && index as i64 >= first_nullable;
            (bytes, nullable)
        })
        .collect())
}

impl Reader<'_> {
    fn type_by_id(&self, id: i64) -> Result<MType, String> {
        let (bytes, nullable) = usize::try_from(id)
            .ok()
            .and_then(|id| self.types.get(id))
            .ok_or_else(|| format!("type id {id} out of range"))?;
        let mut ty = self.ty(bytes)?;
        if *nullable {
            ty.nullable = true;
        }
        Ok(ty)
    }

    fn ty(&self, bytes: &[u8]) -> Result<MType, String> {
        let mut ty = MType {
            classifier: MClassifier::Class("kotlin/Any".to_owned()),
            arguments: Vec::new(),
            nullable: false,
            flags: 0,
            flexible_upper_bound: None,
            outer: None,
            abbreviation: None,
            annotations: Vec::new(),
            parameter_name: None,
        };
        for (field, value) in fields(bytes)? {
            match field {
                100 | 150 => {
                    let mut class_name = None;
                    let mut param_name = None;
                    for (field, value) in fields(message(value)?)? {
                        match field {
                            1 => class_name = Some(self.names.class_name(int(value)?)?),
                            2 => {
                                let mut arg_name = None;
                                let mut arg_val = None;
                                for (af, av) in fields(message(value)?)? {
                                    match af {
                                        1 => arg_name = Some(self.names.string(int(av)?)?),
                                        2 => {
                                            for (vf, vv) in fields(message(av)?)? {
                                                if vf == 5 {
                                                    arg_val = Some(self.names.string(int(vv)?)?);
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                if arg_name.as_deref() == Some("name") {
                                    param_name = arg_val;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(name) = class_name {
                        if name == "kotlin/ParameterName"
                            && let Some(param) = param_name
                        {
                            ty.parameter_name = Some(param);
                        }
                        ty.annotations.push(name);
                    }
                }
                1 => ty.flags = int(value)? as i32,
                2 => ty.arguments.push(self.argument(message(value)?)?),
                3 => ty.nullable = int(value)? != 0,
                5 => ty.flexible_upper_bound = Some(Box::new(self.ty(message(value)?)?)),
                8 => ty.flexible_upper_bound = Some(Box::new(self.type_by_id(int(value)?)?)),
                6 => ty.classifier = MClassifier::Class(self.names.class_name(int(value)?)?),
                7 => ty.classifier = MClassifier::TypeParameter(int(value)? as i32),
                9 => {
                    ty.classifier = MClassifier::TypeParameterName(self.names.string(int(value)?)?)
                }
                12 => ty.classifier = MClassifier::TypeAlias(self.names.class_name(int(value)?)?),
                10 => ty.outer = Some(Box::new(self.ty(message(value)?)?)),
                11 => ty.outer = Some(Box::new(self.type_by_id(int(value)?)?)),
                13 => ty.abbreviation = Some(Box::new(self.ty(message(value)?)?)),
                14 => ty.abbreviation = Some(Box::new(self.type_by_id(int(value)?)?)),
                _ => {}
            }
        }
        Ok(ty)
    }

    fn argument(&self, bytes: &[u8]) -> Result<MTypeArgument, String> {
        let mut projection = 2;
        let mut ty = None;
        for (field, value) in fields(bytes)? {
            match field {
                1 => projection = int(value)?,
                2 => ty = Some(self.ty(message(value)?)?),
                3 => ty = Some(self.type_by_id(int(value)?)?),
                _ => {}
            }
        }
        let variance = match projection {
            0 => MVariance::In,
            1 => MVariance::Out,
            3 => return Ok(MTypeArgument::Star),
            _ => MVariance::Invariant,
        };
        match ty {
            Some(ty) => Ok(MTypeArgument::Type { variance, ty }),
            None => Ok(MTypeArgument::Star),
        }
    }

    fn type_parameter(&self, bytes: &[u8]) -> Result<MTypeParameter, String> {
        let mut parameter = MTypeParameter {
            id: 0,
            name: String::new(),
            reified: false,
            variance: MVariance::Invariant,
            upper_bounds: Vec::new(),
        };
        for (field, value) in fields(bytes)? {
            match field {
                1 => parameter.id = int(value)? as i32,
                2 => parameter.name = self.names.string(int(value)?)?,
                3 => parameter.reified = int(value)? != 0,
                4 => {
                    parameter.variance = match int(value)? {
                        0 => MVariance::In,
                        1 => MVariance::Out,
                        _ => MVariance::Invariant,
                    }
                }
                5 => parameter.upper_bounds.push(self.ty(message(value)?)?),
                6 => {
                    for id in packed(value)? {
                        parameter.upper_bounds.push(self.type_by_id(id)?);
                    }
                }
                _ => {}
            }
        }
        Ok(parameter)
    }

    fn value_parameter(&self, bytes: &[u8]) -> Result<MValueParameter, String> {
        let mut parameter = MValueParameter {
            flags: 0,
            name: String::new(),
            ty: self.ty(&[])?,
            vararg_element: None,
        };
        for (field, value) in fields(bytes)? {
            match field {
                1 => parameter.flags = int(value)? as i32,
                2 => parameter.name = self.names.string(int(value)?)?,
                3 => parameter.ty = self.ty(message(value)?)?,
                5 => parameter.ty = self.type_by_id(int(value)?)?,
                4 => parameter.vararg_element = Some(self.ty(message(value)?)?),
                6 => parameter.vararg_element = Some(self.type_by_id(int(value)?)?),
                _ => {}
            }
        }
        Ok(parameter)
    }

    fn effect(&self, bytes: &[u8]) -> Result<MEffect, String> {
        let mut effect = MEffect::default();
        for (field, value) in fields(bytes)? {
            match field {
                1 => effect.effect_type = int(value)? as i32,
                2 => effect.arguments.push(self.expression(message(value)?)?),
                3 => effect.conclusion = Some(self.expression(message(value)?)?),
                4 => effect.kind = Some(int(value)? as i32),
                _ => {}
            }
        }
        Ok(effect)
    }

    fn expression(&self, bytes: &[u8]) -> Result<MExpression, String> {
        let mut expression = MExpression::default();
        for (field, value) in fields(bytes)? {
            match field {
                1 => expression.flags = int(value)? as i32,
                2 => expression.parameter = Some(int(value)? as i32),
                3 => expression.constant = Some(int(value)? as i32),
                4 => expression.is_instance = Some(self.ty(message(value)?)?),
                5 => expression.is_instance = Some(self.type_by_id(int(value)?)?),
                6 => expression.and.push(self.expression(message(value)?)?),
                7 => expression.or.push(self.expression(message(value)?)?),
                _ => {}
            }
        }
        Ok(expression)
    }

    fn jvm_signature(&self, bytes: &[u8]) -> Result<MJvmSignature, String> {
        let mut signature = MJvmSignature::default();
        for (field, value) in fields(bytes)? {
            match field {
                1 => signature.name = Some(self.names.string(int(value)?)?),
                2 => signature.descriptor = Some(self.names.string(int(value)?)?),
                _ => {}
            }
        }
        Ok(signature)
    }

    fn function(&self, bytes: &[u8]) -> Result<MFunction, String> {
        let local = self.with_local_type_table(bytes, 30)?;
        let reader = local.as_ref().unwrap_or(self);
        let mut function = MFunction {
            flags: DEFAULT_FUNCTION_FLAGS,
            name: String::new(),
            type_parameters: Vec::new(),
            receiver: None,
            context_parameters: Vec::new(),
            value_parameters: Vec::new(),
            return_type: reader.ty(&[])?,
            jvm: None,
            contract: Vec::new(),
        };
        let mut old_flags = None;
        let mut has_flags = false;
        for (field, value) in fields(bytes)? {
            match field {
                9 => {
                    function.flags = int(value)? as i32;
                    has_flags = true;
                }
                1 => old_flags = Some(int(value)? as i32),
                2 => function.name = reader.names.string(int(value)?)?,
                3 => function.return_type = reader.ty(message(value)?)?,
                7 => function.return_type = reader.type_by_id(int(value)?)?,
                4 => function
                    .type_parameters
                    .push(reader.type_parameter(message(value)?)?),
                5 => function.receiver = Some(reader.ty(message(value)?)?),
                8 => function.receiver = Some(reader.type_by_id(int(value)?)?),
                13 => function
                    .context_parameters
                    .push(reader.value_parameter(message(value)?)?),
                6 => function
                    .value_parameters
                    .push(reader.value_parameter(message(value)?)?),
                JVM_SIGNATURE => function.jvm = Some(reader.jvm_signature(message(value)?)?),
                32 => {
                    for (field, effect) in fields(message(value)?)? {
                        if field == 1 {
                            function.contract.push(reader.effect(message(effect)?)?);
                        }
                    }
                }
                _ => {}
            }
        }
        if !has_flags && let Some(old) = old_flags {
            function.flags = old;
        }
        Ok(function)
    }

    fn property(&self, bytes: &[u8]) -> Result<MProperty, String> {
        let mut property = MProperty {
            flags: DEFAULT_PROPERTY_FLAGS,
            name: String::new(),
            type_parameters: Vec::new(),
            receiver: None,
            return_type: self.ty(&[])?,
            setter_parameter: None,
            getter_flags: None,
            setter_flags: None,
            jvm: MPropertyJvm::default(),
        };
        for (field, value) in fields(bytes)? {
            match field {
                11 => property.flags = int(value)? as i32,
                2 => property.name = self.names.string(int(value)?)?,
                3 => property.return_type = self.ty(message(value)?)?,
                9 => property.return_type = self.type_by_id(int(value)?)?,
                4 => property
                    .type_parameters
                    .push(self.type_parameter(message(value)?)?),
                5 => property.receiver = Some(self.ty(message(value)?)?),
                10 => property.receiver = Some(self.type_by_id(int(value)?)?),
                6 => property.setter_parameter = Some(self.value_parameter(message(value)?)?),
                7 => property.getter_flags = Some(int(value)? as i32),
                8 => property.setter_flags = Some(int(value)? as i32),
                JVM_SIGNATURE => {
                    for (field, value) in fields(message(value)?)? {
                        let signature = Some(self.jvm_signature(message(value)?)?);
                        match field {
                            1 => property.jvm.field = signature,
                            2 => property.jvm.synthetic_method = signature,
                            3 => property.jvm.getter = signature,
                            4 => property.jvm.setter = signature,
                            5 => property.jvm.delegate_method = signature,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(property)
    }

    fn constructor(&self, bytes: &[u8]) -> Result<MConstructor, String> {
        let mut constructor = MConstructor {
            flags: DEFAULT_CONSTRUCTOR_FLAGS,
            value_parameters: Vec::new(),
            jvm: None,
        };
        for (field, value) in fields(bytes)? {
            match field {
                1 => constructor.flags = int(value)? as i32,
                2 => constructor
                    .value_parameters
                    .push(self.value_parameter(message(value)?)?),
                JVM_SIGNATURE => constructor.jvm = Some(self.jvm_signature(message(value)?)?),
                _ => {}
            }
        }
        Ok(constructor)
    }

    fn typealias(&self, bytes: &[u8]) -> Result<MTypeAlias, String> {
        let mut alias = MTypeAlias {
            flags: DEFAULT_TYPEALIAS_FLAGS,
            name: String::new(),
            type_parameters: Vec::new(),
            underlying: self.ty(&[])?,
            expanded: self.ty(&[])?,
        };
        for (field, value) in fields(bytes)? {
            match field {
                1 => alias.flags = int(value)? as i32,
                2 => alias.name = self.names.string(int(value)?)?,
                3 => alias
                    .type_parameters
                    .push(self.type_parameter(message(value)?)?),
                4 => alias.underlying = self.ty(message(value)?)?,
                5 => alias.underlying = self.type_by_id(int(value)?)?,
                6 => alias.expanded = self.ty(message(value)?)?,
                7 => alias.expanded = self.type_by_id(int(value)?)?,
                _ => {}
            }
        }
        Ok(alias)
    }

    /// A reader with the declaration's own type table, if it has one in field `table_field`.
    fn with_local_type_table(
        &self,
        bytes: &[u8],
        table_field: u32,
    ) -> Result<Option<Reader<'_>>, String> {
        for (field, value) in fields(bytes)? {
            if field == table_field {
                return Ok(Some(Reader {
                    names: self.names,
                    types: read_type_table(message(value)?)?,
                }));
            }
        }
        Ok(None)
    }

    fn class(&self, bytes: &[u8]) -> Result<MClass, String> {
        let mut class = MClass {
            flags: DEFAULT_CLASS_FLAGS,
            name: String::new(),
            companion_object: None,
            type_parameters: Vec::new(),
            supertypes: Vec::new(),
            nested_classes: Vec::new(),
            constructors: Vec::new(),
            functions: Vec::new(),
            properties: Vec::new(),
            typealiases: Vec::new(),
            enum_entries: Vec::new(),
            sealed_subclasses: Vec::new(),
            inline_class_underlying: None,
        };
        let mut underlying_name = None;
        let mut underlying_type = None;
        for (field, value) in fields(bytes)? {
            match field {
                1 => class.flags = int(value)? as i32,
                3 => class.name = self.names.class_name(int(value)?)?,
                4 => class.companion_object = Some(self.names.string(int(value)?)?),
                5 => class
                    .type_parameters
                    .push(self.type_parameter(message(value)?)?),
                6 => class.supertypes.push(self.ty(message(value)?)?),
                2 => {
                    for id in packed(value)? {
                        class.supertypes.push(self.type_by_id(id)?);
                    }
                }
                7 => {
                    for index in packed(value)? {
                        class.nested_classes.push(self.names.string(index)?);
                    }
                }
                8 => class.constructors.push(self.constructor(message(value)?)?),
                9 => class.functions.push(self.function(message(value)?)?),
                10 => class.properties.push(self.property(message(value)?)?),
                11 => class.typealiases.push(self.typealias(message(value)?)?),
                13 => {
                    for (field, value) in fields(message(value)?)? {
                        if field == 1 {
                            class.enum_entries.push(self.names.string(int(value)?)?);
                        }
                    }
                }
                16 => {
                    for index in packed(value)? {
                        class.sealed_subclasses.push(self.names.class_name(index)?);
                    }
                }
                17 => underlying_name = Some(self.names.string(int(value)?)?),
                18 => underlying_type = Some(self.ty(message(value)?)?),
                19 => underlying_type = Some(self.type_by_id(int(value)?)?),
                _ => {}
            }
        }
        if let (Some(name), Some(ty)) = (underlying_name, underlying_type) {
            class.inline_class_underlying = Some((name, ty));
        }
        Ok(class)
    }

    fn package(&self, bytes: &[u8]) -> Result<MPackage, String> {
        let mut package = MPackage::default();
        for (field, value) in fields(bytes)? {
            match field {
                3 => package.functions.push(self.function(message(value)?)?),
                4 => package.properties.push(self.property(message(value)?)?),
                5 => package.typealiases.push(self.typealias(message(value)?)?),
                _ => {}
            }
        }
        Ok(package)
    }
}

/// The type table of a class or package message (field 30), read before its members.
fn type_table_of(bytes: &[u8]) -> Result<Vec<(Vec<u8>, bool)>, String> {
    for (field, value) in fields(bytes)? {
        if field == 30 {
            return read_type_table(message(value)?);
        }
    }
    Ok(Vec::new())
}

/// The class that the `kotlin.Metadata` of a class file (`k = 1`) describes.
pub fn read_class_metadata(data1: &[String], data2: &[String]) -> Result<MClass, String> {
    let data = decode_bytes(data1)?;
    let (strings, start) = read_string_table(&data, data2)?;
    let names = JvmNames(strings);
    let bytes = &data[start..];
    let reader = Reader {
        names: &names,
        types: type_table_of(bytes)?,
    };
    reader.class(bytes)
}

/// The package members that the `kotlin.Metadata` of a file facade or multifile part describes.
pub fn read_package_metadata(data1: &[String], data2: &[String]) -> Result<MPackage, String> {
    let data = decode_bytes(data1)?;
    let (strings, start) = read_string_table(&data, data2)?;
    let names = JvmNames(strings);
    let bytes = &data[start..];
    let reader = Reader {
        names: &names,
        types: type_table_of(bytes)?,
    };
    reader.package(bytes)
}

/// The classes and package members of a `.kotlin_builtins` file.
pub fn read_builtins_fragment(bytes: &[u8]) -> Result<(Vec<MClass>, MPackage), String> {
    let read_int = |at: usize| -> Result<usize, String> {
        let raw: [u8; 4] = bytes
            .get(at..at + 4)
            .and_then(|slice| slice.try_into().ok())
            .ok_or("truncated builtins header")?;
        usize::try_from(u32::from_be_bytes(raw)).map_err(|_| "builtins header too large".to_owned())
    };
    let count = read_int(0)?;
    let fragment = bytes
        .get(4 + 4 * count..)
        .ok_or("truncated builtins header")?;
    let mut names = BuiltinNames {
        strings: Vec::new(),
        qualified: Vec::new(),
    };
    for (number, value) in fields(fragment)? {
        match number {
            1 => {
                for (field, string) in fields(message(value)?)? {
                    if field == 1 {
                        names.strings.push(
                            String::from_utf8(message(string)?.to_vec())
                                .map_err(|e| e.to_string())?,
                        );
                    }
                }
            }
            2 => {
                for (field, entry) in fields(message(value)?)? {
                    if field != 1 {
                        continue;
                    }
                    let mut parent = -1;
                    let mut short = 0;
                    let mut class = false;
                    for (field, value) in fields(message(entry)?)? {
                        match field {
                            1 => parent = int(value)?,
                            2 => short = usize_of(value)?,
                            3 => class = int(value)? == 0,
                            _ => {}
                        }
                    }
                    names.qualified.push((parent, short, class));
                }
            }
            _ => {}
        }
    }
    let mut classes = Vec::new();
    let mut package = MPackage::default();
    for (number, value) in fields(fragment)? {
        match number {
            3 => {
                let bytes = message(value)?;
                let reader = Reader {
                    names: &names,
                    types: type_table_of(bytes)?,
                };
                package = reader.package(bytes)?;
            }
            4 => {
                let bytes = message(value)?;
                let reader = Reader {
                    names: &names,
                    types: type_table_of(bytes)?,
                };
                classes.push(reader.class(bytes)?);
            }
            _ => {}
        }
    }
    Ok((classes, package))
}
