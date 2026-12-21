//! The session: symbols of the module and the classpath, loaded on demand, and the conversion of
//! written, metadata and Java types into `Type`.

use std::cell::{Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use kt_metadata::model::{
    self as m, MClass, MClassKind, MClassifier, MFunction, MModality, MProperty, MType,
    MTypeArgument, MTypeParameter, MValueParameter, MVariance, MVisibility,
};
use kt_parse::ast::{
    ClassDeclaration, ClassKind as AstClassKind, Declaration, FunctionDeclaration, Member,
    Modifiers, Parameter, PropertyDeclaration, TypeArgument, TypeParameter, TypeRef,
};

use crate::classpath::{Classpath, class_id_of_metadata_name};
use crate::java::{
    JArg, JType, JTypeParam, parse_class_signature, parse_field_signature, parse_method_signature,
};
use crate::module::{SourceModule, class_name};
use crate::names::ClassId;
use crate::predefined;
use crate::resolve::{Classifier, Resolver};
use crate::symbols::*;
use crate::types::{Type, TypeArg, TypeParamId, Variance, collections, java_to_kotlin, kotlin};

/// What a written type can see: the file, the classes it is in (outermost first), and the type
/// parameters in scope (innermost last).
#[derive(Debug, Clone, Default)]
pub struct TypeContext {
    pub file: usize,
    pub classes: Vec<ClassId>,
    pub params: Vec<(String, TypeParamId)>,
}

impl TypeContext {
    fn param(&self, name: &str) -> Option<TypeParamId> {
        self.params
            .iter()
            .rev()
            .find(|(param, _)| param == name)
            .map(|(_, id)| *id)
    }
}

/// A problem found while loading symbols: the file (if in the sources), the line, and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: Option<usize>,
    pub line: u32,
    pub message: String,
}

struct Alias {
    params: Vec<TypeParamId>,
    expanded: Type,
}

/// A typealias by package and name.
type AliasKey = (String, String);

/// The top-level functions and properties of a package, from the sources and the libraries.
/// The state a check leaves for the next one: inferred types, the type parameters, and the ids of
/// the declared type parameters.
pub type InferredTypes = (
    HashMap<usize, Type>,
    Vec<TypeParamData>,
    HashMap<(usize, usize), TypeParamId>,
);

#[derive(Default)]
pub struct PackageScope<'a> {
    pub functions: HashMap<String, Vec<Rc<FunctionSymbol<'a>>>>,
    pub properties: HashMap<String, Vec<Rc<PropertySymbol<'a>>>>,
}

pub struct Session<'a> {
    pub module: &'a SourceModule<'a>,
    pub classpath: &'a Classpath,
    pub resolver: Resolver<'a>,
    params: RefCell<Vec<TypeParamData>>,
    /// The type parameters of each declared list, by the list's address and the index in it, so
    /// that a second check of the same declarations keeps their ids.
    declared_params: RefCell<HashMap<(usize, usize), TypeParamId>>,
    classes: RefCell<HashMap<ClassId, Option<Rc<ClassSymbol<'a>>>>>,
    aliases: RefCell<HashMap<AliasKey, Option<Rc<Alias>>>>,
    packages: RefCell<HashMap<String, Rc<PackageScope<'a>>>>,
    pub diagnostics: RefCell<Vec<Diagnostic>>,
    inferred: RefCell<HashMap<usize, Type>>,
    /// Whether a user inline function copies a crossinline parameter into a closure of its body, by the
    /// function's declaration and the parameter's index (row 15h243a1).
    copies: RefCell<HashMap<(usize, usize), bool>>,
}

/// Type-parameter ids of a metadata declaration and its containers, by metadata id and by name.
#[derive(Default, Clone)]
struct MetaScope {
    by_id: Vec<(i32, TypeParamId)>,
    by_name: Vec<(String, TypeParamId)>,
}

/// Whether a builtin class's Java class is `java.io.Serializable`, so the JVM builtins add it as a
/// supertype (`String`, the primitive types and `Number`): an intersection of `Comparable` and
/// `Serializable` in `listOf("a", 1)` needs it. Enum and Throwable are left out.
/// Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/builtins/jvm/JvmBuiltInsSettings.kt:getSupertypes (derived from kotlinc output; the pinned source is not checked here)
fn serializable_in_java(id: &ClassId) -> bool {
    id.package == "kotlin"
        && matches!(
            id.relative.as_str(),
            "String"
                | "Char"
                | "Boolean"
                | "Number"
                | "Byte"
                | "Short"
                | "Int"
                | "Long"
                | "Float"
                | "Double"
        )
}

impl<'a> Session<'a> {
    pub fn new(module: &'a SourceModule<'a>, classpath: &'a Classpath) -> Self {
        Session {
            module,
            classpath,
            resolver: Resolver::new(module, classpath),
            params: RefCell::new(Vec::new()),
            declared_params: RefCell::new(HashMap::new()),
            classes: RefCell::new(HashMap::new()),
            aliases: RefCell::new(HashMap::new()),
            packages: RefCell::new(HashMap::new()),
            diagnostics: RefCell::new(Vec::new()),
            inferred: RefCell::new(HashMap::new()),
            copies: RefCell::new(HashMap::new()),
        }
    }

    /// The copy decision of a crossinline parameter, if it is known (row 15h243a1).
    pub fn copies_known(&self, key: (usize, usize)) -> Option<bool> {
        self.copies.borrow().get(&key).copied()
    }

    pub fn set_copies(&self, key: (usize, usize), copies: bool) {
        self.copies.borrow_mut().insert(key, copies);
    }

    fn report(&self, file: Option<usize>, line: u32, message: impl Into<String>) {
        self.diagnostics.borrow_mut().push(Diagnostic {
            file,
            line,
            message: message.into(),
        });
    }

    pub fn type_param(&self, id: TypeParamId) -> Ref<'_, TypeParamData> {
        Ref::map(self.params.borrow(), |params| &params[id.0 as usize])
    }

    /// A flexible type whose lower bound is itself flexible (`FLEX[FLEX[T .. T?] .. T?]`, a
    /// substituted platform type) is the flexible type `FLEX[T .. T?]`, at every depth: kotlinc writes
    /// one flexible type there, so the flags of its lower bound (`T & Any`) are written on it.
    /// Derived from kotlinc 2.4.21 output (`ThreadLocal.withInitial { MessageDigest.getInstance(..) }`,
    /// `invokeAny` of an object's overrides).
    pub fn flatten_flexible(ty: Type) -> Type {
        match ty {
            Type::Flexible(lower, upper) => match *lower {
                Type::Flexible(inner, _) => Type::Flexible(
                    Box::new(Self::flatten_flexible(*inner)),
                    Box::new(Self::flatten_flexible(*upper)),
                ),
                other => Type::Flexible(
                    Box::new(Self::flatten_flexible(other)),
                    Box::new(Self::flatten_flexible(*upper)),
                ),
            },
            Type::Class {
                id,
                args,
                nullable,
                extension,
                meta,
            } => Type::Class {
                id,
                args: args
                    .into_iter()
                    .map(|arg| match arg {
                        TypeArg::Type(variance, inner) => {
                            TypeArg::Type(variance, Self::flatten_flexible(inner))
                        }
                        other => other,
                    })
                    .collect(),
                nullable,
                extension,
                meta,
            },
            other => other,
        }
    }

    /// Marks a flexible position of a generic Java member's result as definitely not null: the
    /// lower bound of `FLEX[V .. V?]` whose type variable `V` is fixed to a flexible `T!` that admits
    /// null becomes `T & Any`. `fixed` gives a variable's fixed type. `invokeAll(tasks.map { Callable
    /// { it.call() } })` fixes `V` to `T!` (the lambda's result stays flexible); `submit(Callable<T>)`
    /// fixes it to `T`, which is not marked. Derived from kotlinc 2.4.21 output (`invokeAll`,
    /// `invokeAny` of an object's overrides); the upstream rule was not followed.
    pub fn mark_definitely_not_null(
        &self,
        ty: &Type,
        fixed: &dyn Fn(TypeParamId) -> Option<Type>,
    ) -> Type {
        match ty {
            Type::Flexible(lower, upper) => {
                let mut lower = self.mark_definitely_not_null(lower, fixed);
                if let Type::Param {
                    id,
                    nullable: false,
                    meta,
                } = &mut lower
                    && let Some(Type::Flexible(fixed_lower, _)) = fixed(*id)
                    && let Type::Param {
                        id: arg,
                        nullable: false,
                        ..
                    } = fixed_lower.as_ref()
                    && self.type_param_admits_null(*arg)
                {
                    meta.set_definitely_not_null();
                }
                Type::Flexible(
                    Box::new(lower),
                    Box::new(self.mark_definitely_not_null(upper, fixed)),
                )
            }
            Type::Class {
                id,
                args,
                nullable,
                extension,
                meta,
            } => Type::Class {
                id: id.clone(),
                args: args
                    .iter()
                    .map(|arg| match arg {
                        TypeArg::Type(variance, inner) => {
                            TypeArg::Type(*variance, self.mark_definitely_not_null(inner, fixed))
                        }
                        other => other.clone(),
                    })
                    .collect(),
                nullable: *nullable,
                extension: *extension,
                meta: meta.clone(),
            },
            other => other.clone(),
        }
    }

    /// Whether a type parameter admits `null`: its bounds are all nullable (none is `Any`).
    pub(crate) fn type_param_admits_null(&self, id: TypeParamId) -> bool {
        self.type_param(id).bounds.iter().all(|bound| {
            matches!(
                bound,
                Type::Class { nullable: true, .. } | Type::Param { nullable: true, .. }
            )
        })
    }

    /// Every type parameter of the session, by id, with its final bounds.
    pub fn type_params_table(&self) -> Vec<TypeParamData> {
        self.params.borrow().clone()
    }

    /// The own type parameter ids of every class the check loaded, in declaration order, by internal name. The
    /// back end maps a receiver's type arguments to a member's parameter type through them (`K` is argument 0).
    pub fn loaded_class_type_params(&self) -> HashMap<String, Vec<TypeParamId>> {
        self.classes
            .borrow()
            .iter()
            .filter_map(|(id, class)| {
                class
                    .as_ref()
                    .map(|class| (id.internal_name(), class.type_params.clone()))
            })
            .collect()
    }

    fn new_param(&self, name: &str, variance: Variance, reified: bool) -> TypeParamId {
        let mut params = self.params.borrow_mut();
        params.push(TypeParamData {
            name: name.to_owned(),
            variance,
            reified,
            bounds: Vec::new(),
            written_bounds: false,
        });
        TypeParamId(u32::try_from(params.len() - 1).expect("too many type parameters"))
    }

    fn set_bounds(&self, id: TypeParamId, bounds: Vec<Type>) {
        self.params.borrow_mut()[id.0 as usize].bounds = bounds;
    }

    /// A new type parameter with the name, variance and bounds of `data` (a type variable of
    /// inference, or the copy of a parameter).
    pub fn fresh_param(&self, data: &TypeParamData) -> TypeParamId {
        let id = self.new_param(&data.name, data.variance, data.reified);
        self.set_bounds(id, data.bounds.clone());
        id
    }

    pub fn set_param_bounds(&self, id: TypeParamId, bounds: Vec<Type>) {
        self.set_bounds(id, bounds);
    }

    /// A type inferred for a declaration without a written type (an expression body or an
    /// initializer), keyed by the declaration's address.
    pub fn inferred_type(&self, key: usize) -> Option<Type> {
        self.inferred.borrow().get(&key).cloned()
    }

    pub fn set_inferred_type(&self, key: usize, ty: Type) {
        self.inferred.borrow_mut().insert(key, ty);
    }

    /// Every type inferred so far, by declaration, with the type parameters they refer to.
    pub fn inferred_types(&self) -> InferredTypes {
        (
            self.inferred.borrow().clone(),
            self.params.borrow().clone(),
            self.declared_params.borrow().clone(),
        )
    }

    /// Sets the types inferred by an earlier check, and the type parameters they refer to, which
    /// the symbols of this session take.
    pub fn preset_inferred(
        &self,
        types: HashMap<usize, Type>,
        params: Vec<TypeParamData>,
        declared: HashMap<(usize, usize), TypeParamId>,
    ) {
        *self.inferred.borrow_mut() = types;
        *self.params.borrow_mut() = params;
        *self.declared_params.borrow_mut() = declared;
    }

    /// Allocates the type parameters of a local declaration in a context.
    pub fn declare_type_params(
        &self,
        parameters: &[TypeParameter],
        context: &mut TypeContext,
    ) -> Result<Vec<TypeParamId>, String> {
        self.source_type_params(parameters, context)
    }

    // ---- written types ----

    /// The type a written type denotes in a context. Names that resolve to nothing are reported
    /// and become `Type::Error`.
    pub fn type_of(&self, ty: &TypeRef, context: &TypeContext) -> Result<Type, String> {
        match ty {
            TypeRef::Function {
                modifiers,
                receiver,
                parameters,
                result,
                nullable,
                ..
            } => {
                let receiver = match receiver {
                    Some(receiver) => Some(self.type_of(receiver, context)?),
                    None => None,
                };
                let mut converted = Vec::with_capacity(parameters.len());
                for parameter in parameters {
                    let mut ty = self.type_of(&parameter.ty, context)?;
                    if let Some(name) = &parameter.name {
                        ty = ty.with_parameter_name(name.clone());
                    }
                    converted.push(ty);
                }
                let result = self.type_of(result, context)?;
                let mut function =
                    Type::function(receiver, converted, result).with_nullable(*nullable);
                // A written `suspend` function type (`block: suspend () -> Unit`) is marked as the metadata's
                // is, so a lambda of it is a suspend lambda (row 15u35f2g).
                if modifiers.has("suspend")
                    && let Type::Class { meta, .. } = &mut function
                {
                    meta.set_suspend();
                }
                Ok(function)
            }
            TypeRef::Named {
                parts,
                nullable,
                line,
            } => {
                let names: Vec<String> = context
                    .params
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect();
                let classifier =
                    self.resolver
                        .classifier_in(parts, context.file, &names, &context.classes)?;
                // Only the innermost part's arguments count for a class that is not inner.
                let mut args = Vec::new();
                for argument in parts
                    .last()
                    .map(|part| part.arguments.as_slice())
                    .unwrap_or_default()
                {
                    args.push(match argument {
                        TypeArgument::Star => TypeArg::Star,
                        TypeArgument::Type { variance, ty } => {
                            let variance = match variance.as_deref() {
                                Some("in") => Variance::In,
                                Some("out") => Variance::Out,
                                _ => Variance::Invariant,
                            };
                            TypeArg::Type(variance, self.type_of(ty, context)?)
                        }
                    });
                }
                let ty = match classifier {
                    Some(Classifier::TypeParameter(name)) => match context.param(&name) {
                        Some(id) => Type::param(id),
                        None => Type::Error,
                    },
                    Some(Classifier::Class(id)) => {
                        let outer = self.inner_outer_args(&id, parts, context)?;
                        Type::class(id, args).with_outer_args(outer)
                    }
                    Some(Classifier::TypeAlias(package, name)) => {
                        match self.alias(&package, &name)? {
                            Some(alias) => {
                                let map: HashMap<TypeParamId, TypeArg> = alias
                                    .params
                                    .iter()
                                    .copied()
                                    .zip(args.iter().cloned())
                                    .collect();
                                substitute(&alias.expanded, &map).with_abbreviated(
                                    ClassId::new(&package, &name),
                                    args,
                                    false,
                                )
                            }
                            None => {
                                self.report(Some(context.file), *line, format!("typealias {name}"));
                                Type::Error
                            }
                        }
                    }
                    None => {
                        let name: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
                        self.report(
                            Some(context.file),
                            *line,
                            format!("unresolved type {}", name.join(".")),
                        );
                        Type::Error
                    }
                };
                Ok(if *nullable {
                    ty.with_nullable(true)
                } else {
                    ty
                })
            }
        }
    }

    /// The type arguments of the outer class of an inner class type: `Outer<String>.In` gives `String`, and `In`
    /// named inside `Outer<U>` gives the outer's own type parameters (`Outer<U>.In`). Empty when the outer class
    /// is not generic or its arguments are not known. Derived from kotlinc output (probe `g1` of row 15u20c1: the
    /// result `In` of `Outer<U>` has the `Signature` `()LOuter<TU;>.In;`). The source declarations decide, not the
    /// class symbols: a symbol is built from the types of its members, which name inner classes again.
    fn inner_outer_args(
        &self,
        id: &ClassId,
        parts: &[kt_parse::ast::TypePart],
        context: &TypeContext,
    ) -> Result<Vec<TypeArg>, String> {
        let Some(source) = self.module.classes.get(id) else {
            return Ok(Vec::new());
        };
        if !source.declaration.modifiers.has("inner") {
            return Ok(Vec::new());
        }
        let Some(outer_id) = source.outer.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(outer) = self.module.classes.get(outer_id) else {
            return Ok(Vec::new());
        };
        // Only a class that is not inner itself: the parameters of an inner chain are not written yet (row 15u38u4).
        if outer.declaration.type_parameters.is_empty() || outer.declaration.modifiers.has("inner")
        {
            return Ok(Vec::new());
        }
        let written = match parts
            .len()
            .checked_sub(2)
            .and_then(|index| parts.get(index))
        {
            Some(part) if !part.arguments.is_empty() => {
                let mut args = Vec::new();
                for argument in &part.arguments {
                    args.push(match argument {
                        kt_parse::ast::TypeArgument::Star => TypeArg::Star,
                        kt_parse::ast::TypeArgument::Type { variance, ty } => {
                            let variance = match variance.as_deref() {
                                Some("in") => Variance::In,
                                Some("out") => Variance::Out,
                                _ => Variance::Invariant,
                            };
                            TypeArg::Type(variance, self.type_of(ty, context)?)
                        }
                    });
                }
                Some(args)
            }
            _ => None,
        };
        if let Some(args) = written {
            return Ok(args);
        }
        // Named without arguments inside a subclass of the outer class: the arguments that the subclass's supertype gives
        // (`In` in `class Base : Outer<String>` is `Outer<String>.In`; kotlinc writes `LOuter<Ljava/lang/String;>.In;`,
        // probe `sup`). Derived from kotlinc output; the innermost enclosing subclass wins.
        for class in context
            .classes
            .iter()
            .rev()
            .filter(|class| *class != outer_id)
        {
            if let Some(Type::Class { args, .. }) =
                self.supertype_of_class(&Type::class(class.clone(), Vec::new()), outer_id)?
            {
                return Ok(args);
            }
        }
        // Named without arguments inside the outer class: its own type parameters, when the scope has them all.
        let mut args = Vec::new();
        for parameter in &outer.declaration.type_parameters {
            match context.param(&parameter.name) {
                Some(id) => args.push(TypeArg::Type(Variance::Invariant, Type::param(id))),
                None => return Ok(Vec::new()),
            }
        }
        Ok(args)
    }

    /// The type that a typealias of a package expands to, when the name is an alias.
    pub fn typealias_expansion(&self, package: &str, name: &str) -> Result<Option<Type>, String> {
        Ok(self
            .alias(package, name)?
            .map(|alias| alias.expanded.clone()))
    }

    /// The type parameters of a typealias of the module, with their names, and its expansion.
    pub fn typealias_params(
        &self,
        package: &str,
        name: &str,
    ) -> Result<Vec<(TypeParamId, String)>, String> {
        let Some((_, declaration)) = self
            .module
            .typealias_declarations
            .get(&(package.to_owned(), name.to_owned()))
        else {
            return Ok(Vec::new());
        };
        let alias = self.alias(package, name)?;
        Ok(alias
            .map(|alias| {
                alias
                    .params
                    .iter()
                    .cloned()
                    .zip(declaration.type_parameters.iter().map(|p| p.name.clone()))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The expanded type of a typealias with its `abbreviated` metadata attached (using the
    /// typealias's own type parameters), for SAM constructors invoked through a typealias (`Prop { ... }`).
    pub fn typealias_sam_type(
        &self,
        package: &str,
        name: &str,
    ) -> Result<Option<(Vec<TypeParamId>, Type)>, String> {
        let Some(alias) = self.alias(package, name)? else {
            return Ok(None);
        };
        let mut expanded = alias.expanded.clone();
        if let Type::Class { ref mut meta, .. } = expanded {
            meta.set_abbreviated(Some(crate::types::TypeAbbrev {
                id: ClassId::new(package, name),
                args: alias
                    .params
                    .iter()
                    .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                    .collect(),
                nullable: false,
            }));
        }
        Ok(Some((alias.params.clone(), expanded)))
    }

    fn alias(&self, package: &str, name: &str) -> Result<Option<Rc<Alias>>, String> {
        let key = (package.to_owned(), name.to_owned());
        if let Some(found) = self.aliases.borrow().get(&key) {
            return Ok(found.clone());
        }
        let alias = if let Some((file, declaration)) = self.module.typealias_declarations.get(&key)
        {
            let mut context = TypeContext {
                file: *file,
                ..TypeContext::default()
            };
            let params = self.source_type_params(&declaration.type_parameters, &mut context)?;
            let expanded = self.type_of(&declaration.ty, &context)?;
            Some(Rc::new(Alias { params, expanded }))
        } else {
            let mut found = None;
            for facade in self.classpath.facades(package)?.iter() {
                if let Some(alias) = facade.members.typealiases.iter().find(|a| a.name == name) {
                    let mut scope = MetaScope::default();
                    let params = self.meta_type_params(&alias.type_parameters, &mut scope);
                    let expanded = self.meta_type(&alias.expanded, &scope);
                    found = Some(Rc::new(Alias { params, expanded }));
                    break;
                }
            }
            found
        };
        self.aliases.borrow_mut().insert(key, alias.clone());
        Ok(alias)
    }

    /// Allocates the type parameters of a source declaration, adds them to the context, and
    /// converts their bounds.
    fn source_type_params(
        &self,
        parameters: &[TypeParameter],
        context: &mut TypeContext,
    ) -> Result<Vec<TypeParamId>, String> {
        let mut ids = Vec::with_capacity(parameters.len());
        for (index, parameter) in parameters.iter().enumerate() {
            let variance = if parameter.modifiers.has("in") {
                Variance::In
            } else if parameter.modifiers.has("out") {
                Variance::Out
            } else {
                Variance::Invariant
            };
            let key = (parameters.as_ptr() as usize, index);
            let known = self.declared_params.borrow().get(&key).copied();
            let id = match known {
                Some(id) => id,
                None => {
                    let id = self.new_param(
                        &parameter.name,
                        variance,
                        parameter.modifiers.has("reified"),
                    );
                    self.declared_params.borrow_mut().insert(key, id);
                    id
                }
            };
            context.params.push((parameter.name.clone(), id));
            ids.push(id);
        }
        for (parameter, id) in parameters.iter().zip(&ids) {
            let bounds = match &parameter.bound {
                Some(bound) => vec![self.type_of(bound, context)?],
                None => vec![Type::nullable_any()],
            };
            self.set_bounds(*id, bounds);
            if parameter.bound.is_some() {
                self.params.borrow_mut()[id.0 as usize].written_bounds = true;
            }
        }
        Ok(ids)
    }

    /// Adds the bounds of `where` clauses to the type parameters they name; a parameter without a
    /// written bound loses its implicit `Any?`.
    fn apply_constraints(
        &self,
        ids: &[TypeParamId],
        parameters: &[TypeParameter],
        constraints: &[kt_parse::ast::TypeConstraint],
        context: &TypeContext,
    ) -> Result<(), String> {
        for (index, parameter) in parameters.iter().enumerate() {
            let mut added = Vec::new();
            for constraint in constraints.iter().filter(|c| c.name == parameter.name) {
                added.push(self.type_of(&constraint.bound, context)?);
            }
            if added.is_empty() {
                continue;
            }
            let mut bounds = if parameter.bound.is_some() {
                self.type_param(ids[index]).bounds.clone()
            } else {
                Vec::new()
            };
            bounds.extend(added);
            self.set_bounds(ids[index], bounds);
        }
        Ok(())
    }

    // ---- metadata types ----

    fn meta_type_params(
        &self,
        parameters: &[MTypeParameter],
        scope: &mut MetaScope,
    ) -> Vec<TypeParamId> {
        let mut ids = Vec::with_capacity(parameters.len());
        for parameter in parameters {
            let variance = match parameter.variance {
                MVariance::In => Variance::In,
                MVariance::Out => Variance::Out,
                MVariance::Invariant => Variance::Invariant,
            };
            let id = self.new_param(&parameter.name, variance, parameter.reified);
            scope.by_id.push((parameter.id, id));
            scope.by_name.push((parameter.name.clone(), id));
            ids.push(id);
        }
        for (parameter, id) in parameters.iter().zip(&ids) {
            let bounds = if parameter.upper_bounds.is_empty() {
                vec![Type::nullable_any()]
            } else {
                parameter
                    .upper_bounds
                    .iter()
                    .map(|bound| self.meta_type(bound, scope))
                    .collect()
            };
            self.set_bounds(*id, bounds);
        }
        ids
    }

    fn meta_type(&self, ty: &MType, scope: &MetaScope) -> Type {
        let mut meta = crate::types::TypeMeta::default();
        // `Type.flags` bit 0 is `SUSPEND_TYPE`: a `suspend` function type.
        if ty.flags & 1 != 0 {
            meta.set_suspend();
        }
        if let Some(name) = &ty.parameter_name {
            meta.set_parameter_name(Some(name.clone()));
        }
        if let Some(abbrev) = &ty.abbreviation
            && let MClassifier::TypeAlias(name) = &abbrev.classifier
        {
            let args = abbrev
                .arguments
                .iter()
                .map(|argument| match argument {
                    MTypeArgument::Star => TypeArg::Star,
                    MTypeArgument::Type { variance, ty } => TypeArg::Type(
                        match variance {
                            MVariance::In => Variance::In,
                            MVariance::Out => Variance::Out,
                            MVariance::Invariant => Variance::Invariant,
                        },
                        self.meta_type(ty, scope),
                    ),
                })
                .collect();
            meta.set_abbreviated(Some(crate::types::TypeAbbrev {
                id: class_id_of_metadata_name(name),
                args,
                nullable: abbrev.nullable,
            }));
        }
        let lower = match &ty.classifier {
            MClassifier::Class(name) => {
                let mut args: Vec<TypeArg> = ty
                    .arguments
                    .iter()
                    .map(|argument| match argument {
                        MTypeArgument::Star => TypeArg::Star,
                        MTypeArgument::Type { variance, ty } => TypeArg::Type(
                            match variance {
                                MVariance::In => Variance::In,
                                MVariance::Out => Variance::Out,
                                MVariance::Invariant => Variance::Invariant,
                            },
                            self.meta_type(ty, scope),
                        ),
                    })
                    .collect();
                if let Some(outer) = &ty.outer {
                    args.extend(self.meta_type(outer, scope).args().iter().cloned());
                }
                Type::Class {
                    id: class_id_of_metadata_name(name),
                    args,
                    nullable: ty.nullable,
                    extension: ty.is_extension_function_type(),
                    meta,
                }
            }
            MClassifier::TypeParameter(id) => {
                match scope.by_id.iter().rev().find(|(meta, _)| meta == id) {
                    Some((_, id)) => Type::Param {
                        id: *id,
                        nullable: ty.nullable,
                        meta,
                    },
                    None => Type::Error,
                }
            }
            MClassifier::TypeParameterName(name) => {
                match scope.by_name.iter().rev().find(|(param, _)| param == name) {
                    Some((_, id)) => Type::Param {
                        id: *id,
                        nullable: ty.nullable,
                        meta,
                    },
                    None => Type::Error,
                }
            }
            MClassifier::TypeAlias(_) => Type::Error,
        };
        match &ty.flexible_upper_bound {
            Some(upper) => Type::Flexible(Box::new(lower), Box::new(self.meta_type(upper, scope))),
            None => lower,
        }
    }

    fn meta_value_param(&self, parameter: &MValueParameter, scope: &MetaScope) -> ValueParam {
        ValueParam {
            name: parameter.name.clone(),
            ty: self.meta_type(&parameter.ty, scope),
            vararg_element: parameter
                .vararg_element
                .as_ref()
                .map(|element| self.meta_type(element, scope)),
            has_default: parameter.declares_default(),
            crossinline: parameter.is_crossinline(),
            noinline: parameter.is_noinline(),
        }
    }

    fn meta_function(
        &self,
        function: &MFunction,
        owner: Owner,
        scope: &MetaScope,
        origin: Origin,
    ) -> FunctionSymbol<'a> {
        let mut scope = scope.clone();
        let type_params = self.meta_type_params(&function.type_parameters, &mut scope);
        let flags = function.flags;
        // A function with a reified type parameter is inline: kotlinc rejects `reified` elsewhere, and
        // a library's reified function is stored without the inline flag (row 15u24), except `isArrayOf`, below.
        let reified = type_params.iter().any(|id| self.type_param(*id).reified);
        FunctionSymbol {
            name: function.name.clone(),
            owner,
            type_params,
            receiver: function
                .receiver
                .as_ref()
                .map(|r| self.meta_type(r, &scope)),
            params: function
                .value_parameters
                .iter()
                .map(|p| self.meta_value_param(p, &scope))
                .collect(),
            return_type: self.meta_type(&function.return_type, &scope),
            visibility: visibility_of(m::visibility(flags)),
            modality: modality_of(m::modality(flags)),
            flags: FunctionFlags {
                return_value_status: m::function_flags::return_value_status(flags) as u8,
                // `isArrayOf` is not inline: kotlinc lowers it as an `instanceof` intrinsic (`is_array_of_intrinsic`).
                inline: m::function_flags::is_inline(flags)
                    || (reified && function.name != "isArrayOf"),
                operator: m::function_flags::is_operator(flags),
                infix: m::function_flags::is_infix(flags),
                suspend: m::function_flags::is_suspend(flags),
                external: m::function_flags::is_external(flags),
                tailrec: m::function_flags::is_tailrec(flags),
                is_static: false,
                jvm_static: false,
                jvm_overloads: false,
                jvm_synthetic: false,
                synchronized: false,
                is_override: m::function_flags::member_kind(flags) == 1,
                body_class: None,
                throws: Vec::new(),
                default_return_type: None,
                body_owner: None,
            },
            jvm_name: function.jvm.as_ref().and_then(|s| s.name.clone()),
            jvm_descriptor: function.jvm.as_ref().and_then(|s| s.descriptor.clone()),
            origin,
            declaration: None,
            contract: Rc::new(
                function
                    .contract
                    .iter()
                    .filter_map(|effect| self.meta_effect(effect, &scope))
                    .collect(),
            ),
        }
    }

    /// An effect of a contract that tells something when the function returns.
    // Kotlin: core/metadata/src/metadata.proto (`Effect`, `Expression`) and
    // core/deserialization/src/org/jetbrains/kotlin/serialization/deserialization/ContractDeserializer.kt
    fn meta_effect(&self, effect: &m::MEffect, scope: &MetaScope) -> Option<ContractEffect> {
        const RETURNS_CONSTANT: i32 = 0;
        const RETURNS_NOT_NULL: i32 = 2;
        let returns = match effect.effect_type {
            RETURNS_CONSTANT => match effect.arguments.first().and_then(|a| a.constant) {
                None => ContractReturn::Any,
                Some(0) => ContractReturn::True,
                Some(1) => ContractReturn::False,
                Some(_) => ContractReturn::Null,
            },
            RETURNS_NOT_NULL => ContractReturn::NotNull,
            _ => return None,
        };
        let condition = self.meta_condition(effect.conclusion.as_ref()?, scope);
        Some(ContractEffect { returns, condition })
    }

    fn meta_condition(&self, expression: &m::MExpression, scope: &MetaScope) -> ContractCondition {
        const NEGATED: i32 = 1;
        const NULL_CHECK: i32 = 2;
        let negated = expression.flags & NEGATED != 0;
        if !expression.and.is_empty() {
            return ContractCondition::And(
                std::iter::once(m::MExpression {
                    and: Vec::new(),
                    ..expression.clone()
                })
                .chain(expression.and.iter().cloned())
                .map(|e| self.meta_condition(&e, scope))
                .collect(),
            );
        }
        if !expression.or.is_empty() {
            return ContractCondition::Or(
                std::iter::once(m::MExpression {
                    or: Vec::new(),
                    ..expression.clone()
                })
                .chain(expression.or.iter().cloned())
                .map(|e| self.meta_condition(&e, scope))
                .collect(),
            );
        }
        let Some(parameter) = expression.parameter.and_then(|p| usize::try_from(p).ok()) else {
            return ContractCondition::Other;
        };
        if expression.flags & NULL_CHECK != 0 {
            return ContractCondition::Null { parameter, negated };
        }
        match &expression.is_instance {
            Some(ty) => ContractCondition::Is {
                parameter,
                negated,
                ty: self.meta_type(ty, scope),
            },
            None => ContractCondition::Other,
        }
    }

    fn meta_property(
        &self,
        property: &MProperty,
        owner: Owner,
        scope: &MetaScope,
        origin: Origin,
    ) -> PropertySymbol<'a> {
        let mut scope = scope.clone();
        let type_params = self.meta_type_params(&property.type_parameters, &mut scope);
        let flags = property.flags;
        let pair = |s: &Option<m::MJvmSignature>| {
            s.as_ref().map(|s| (s.name.clone(), s.descriptor.clone()))
        };
        PropertySymbol {
            name: property.name.clone(),
            owner,
            type_params,
            receiver: property
                .receiver
                .as_ref()
                .map(|r| self.meta_type(r, &scope)),
            ty: self.meta_type(&property.return_type, &scope),
            is_var: m::property_flags::is_var(flags),
            is_const: m::property_flags::is_const(flags),
            is_jvm_field: false,
            is_lateinit: m::property_flags::is_lateinit(flags),
            visibility: visibility_of(m::visibility(flags)),
            modality: modality_of(m::modality(flags)),
            java_field: false,
            is_static: false,
            getter_jvm: pair(&property.jvm.getter),
            setter_jvm: pair(&property.jvm.setter),
            field_jvm: pair(&property.jvm.field),
            part: None,
            origin,
            declaration: None,
            constructor_parameter: None,
        }
    }

    // ---- classes ----

    /// The class with this id, from the sources or the classpath; `None` if there is none.
    pub fn class(&self, id: &ClassId) -> Result<Option<Rc<ClassSymbol<'a>>>, String> {
        if let Some(found) = self.classes.borrow().get(id) {
            return Ok(found.clone());
        }
        let class = if self.module.classes.contains_key(id) {
            Some(Rc::new(self.source_class(id)?))
        } else if let Some(class) = self.synthetic_function_class(id) {
            Some(Rc::new(class))
        } else if let Some(builtin) = self.classpath.builtin_class(id) {
            let mut class = self.metadata_class(id, &builtin, Origin::Builtin);
            if serializable_in_java(id) {
                class
                    .supertypes
                    .push(Type::simple(ClassId::new("java.io", "Serializable")));
            }
            Some(Rc::new(class))
        } else if let Some(java) = self.classpath.java_source(&id.internal_name()) {
            Some(Rc::new(self.java_class(id, java)?))
        } else {
            match self.classpath.java_class_file(&id.internal_name())? {
                Some(java) => match &java.metadata {
                    Some(metadata) if metadata.kind == 1 => {
                        let class = m::read_class_metadata(&metadata.data1, &metadata.data2)
                            .map_err(|error| format!("{}: {error}", id.internal_name()))?;
                        Some(Rc::new(self.metadata_class(id, &class, Origin::Kotlin)))
                    }
                    _ => Some(Rc::new(self.java_class(id, &java)?)),
                },
                None => None,
            }
        };
        self.classes.borrow_mut().insert(id.clone(), class.clone());
        Ok(class)
    }

    /// `kotlin.FunctionN` and `kotlin.reflect.KFunctionN`, which no metadata declares: an interface
    /// with `in P1 .. in PN, out R`, and for `FunctionN` an abstract operator `invoke`.
    // Kotlin: compiler/fir/providers/src/org/jetbrains/kotlin/fir/resolve/providers/impl/FirExtensionSyntheticFunctionInterfaceProvider.kt
    fn synthetic_function_class(&self, id: &ClassId) -> Option<ClassSymbol<'a>> {
        let (reflect, arity) = match id.package.as_str() {
            "kotlin" => (
                false,
                id.relative
                    .strip_prefix("Function")?
                    .parse::<usize>()
                    .ok()?,
            ),
            "kotlin.reflect" => (
                true,
                id.relative
                    .strip_prefix("KFunction")?
                    .parse::<usize>()
                    .ok()?,
            ),
            _ => return None,
        };
        let mut type_params: Vec<TypeParamId> = (1..=arity)
            .map(|index| self.new_param(&format!("P{index}"), Variance::In, false))
            .collect();
        let result = self.new_param("R", Variance::Out, false);
        type_params.push(result);
        for param in &type_params {
            self.set_bounds(*param, vec![Type::nullable_any()]);
        }
        let as_args = |params: &[TypeParamId]| -> Vec<TypeArg> {
            params
                .iter()
                .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                .collect()
        };
        let result_type = Type::param(result);
        let supertypes = if reflect {
            vec![
                Type::class(
                    ClassId::new("kotlin.reflect", "KFunction"),
                    vec![TypeArg::Type(Variance::Invariant, result_type.clone())],
                ),
                Type::class(kotlin(&format!("Function{arity}")), as_args(&type_params)),
            ]
        } else {
            vec![Type::class(
                kotlin("Function"),
                vec![TypeArg::Type(Variance::Invariant, result_type.clone())],
            )]
        };
        let owner = Owner::Class(id.clone());
        let functions = if reflect {
            Vec::new()
        } else {
            vec![Rc::new(FunctionSymbol {
                contract: Default::default(),
                name: "invoke".to_owned(),
                owner,
                type_params: Vec::new(),
                receiver: None,
                params: type_params[..arity]
                    .iter()
                    .enumerate()
                    .map(|(index, param)| ValueParam {
                        name: format!("p{}", index + 1),
                        ty: Type::param(*param),
                        vararg_element: None,
                        has_default: false,
                        crossinline: false,
                        noinline: false,
                    })
                    .collect(),
                return_type: result_type,
                visibility: Visibility::Public,
                modality: Modality::Abstract,
                flags: FunctionFlags {
                    return_value_status: 0,
                    operator: true,
                    ..FunctionFlags::default()
                },
                jvm_name: None,
                jvm_descriptor: None,
                origin: Origin::Builtin,
                declaration: None,
            })]
        };
        Some(ClassSymbol {
            id: id.clone(),
            kind: ClassKind::Interface,
            modality: Modality::Abstract,
            visibility: Visibility::Public,
            is_data: false,
            is_inner: false,
            is_value: false,
            is_fun_interface: false,
            type_params,
            type_param_names: Vec::new(),
            type_params_bounded: false,
            supertypes,
            companion: None,
            nested: Vec::new(),
            enum_entries: Vec::new(),
            enum_entry_bodies: Vec::new(),
            constructors: Vec::new(),
            functions,
            properties: Vec::new(),
            origin: Origin::Builtin,
            jvm_name: if reflect {
                "kotlin/reflect/KFunction".to_owned()
            } else {
                format!("kotlin/jvm/functions/Function{arity}")
            },
        })
    }

    fn metadata_class(&self, id: &ClassId, class: &MClass, origin: Origin) -> ClassSymbol<'a> {
        let mut scope = MetaScope::default();
        let type_params = self.meta_type_params(&class.type_parameters, &mut scope);
        let owner = Owner::Class(id.clone());
        let kind = match class.kind() {
            MClassKind::Class => ClassKind::Class,
            MClassKind::Interface => ClassKind::Interface,
            MClassKind::EnumClass => ClassKind::Enum,
            MClassKind::EnumEntry => ClassKind::EnumEntry,
            MClassKind::AnnotationClass => ClassKind::Annotation,
            MClassKind::Object => ClassKind::Object,
            MClassKind::CompanionObject => ClassKind::Companion,
        };
        let constructors = class
            .constructors
            .iter()
            .map(|constructor| {
                Rc::new(FunctionSymbol {
                    contract: Default::default(),
                    name: "<init>".to_owned(),
                    owner: owner.clone(),
                    type_params: Vec::new(),
                    receiver: None,
                    params: constructor
                        .value_parameters
                        .iter()
                        .map(|p| self.meta_value_param(p, &scope))
                        .collect(),
                    return_type: Type::class(
                        id.clone(),
                        type_params
                            .iter()
                            .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                            .collect(),
                    ),
                    visibility: visibility_of(m::visibility(constructor.flags)),
                    modality: Modality::Final,
                    flags: FunctionFlags::default(),
                    jvm_name: None,
                    jvm_descriptor: constructor.jvm.as_ref().and_then(|s| s.descriptor.clone()),
                    origin,
                    declaration: None,
                })
            })
            .collect();
        let mut functions: Vec<Rc<FunctionSymbol<'a>>> = class
            .functions
            .iter()
            .map(|f| Rc::new(self.meta_function(f, owner.clone(), &scope, origin)))
            .collect();
        let mut properties: Vec<Rc<PropertySymbol<'a>>> = class
            .properties
            .iter()
            .map(|p| Rc::new(self.meta_property(p, owner.clone(), &scope, origin)))
            .collect();
        if kind == ClassKind::Enum {
            self.add_enum_members(id, &owner, &mut functions, &mut properties, origin);
        }
        if class.is_value()
            && let Some(underlying) = properties.first()
        {
            set_library_value_class(&id.internal_name(), underlying.ty.clone());
        }
        ClassSymbol {
            id: id.clone(),
            kind,
            modality: modality_of(class.modality()),
            visibility: visibility_of(class.visibility()),
            is_data: class.is_data(),
            is_inner: class.is_inner(),
            is_value: class.is_value(),
            is_fun_interface: class.is_fun_interface(),
            supertypes: class
                .supertypes
                .iter()
                .map(|ty| self.meta_type(ty, &scope))
                .collect(),
            type_params,
            type_param_names: Vec::new(),
            type_params_bounded: false,
            companion: class.companion_object.as_ref().map(|name| id.nested(name)),
            nested: class.nested_classes.clone(),
            enum_entries: class.enum_entries.clone(),
            enum_entry_bodies: Vec::new(),
            constructors,
            functions,
            properties,
            origin,
            jvm_name: id.internal_name(),
        }
    }

    /// The members kotlinc generates for a data class: `componentN` for each property of the
    /// primary constructor, and `copy` with those properties as defaulted parameters.
    fn add_data_members(
        &self,
        owner: &Owner,
        class_type: &Type,
        properties: &[Rc<PropertySymbol<'a>>],
        functions: &mut Vec<Rc<FunctionSymbol<'a>>>,
        origin: Origin,
    ) {
        let constructor_properties: Vec<&Rc<PropertySymbol<'a>>> = properties
            .iter()
            .filter(|p| p.constructor_parameter.is_some())
            .collect();
        let synthesized = |name: String,
                           params: Vec<ValueParam>,
                           return_type: Type,
                           operator: bool| FunctionSymbol {
            contract: Default::default(),
            name,
            owner: owner.clone(),
            type_params: Vec::new(),
            receiver: None,
            params,
            return_type,
            visibility: Visibility::Public,
            modality: Modality::Final,
            flags: FunctionFlags {
                return_value_status: 0,
                operator,
                ..FunctionFlags::default()
            },
            jvm_name: None,
            jvm_descriptor: None,
            origin,
            declaration: None,
        };
        for (index, property) in constructor_properties.iter().enumerate() {
            functions.push(Rc::new(synthesized(
                format!("component{}", index + 1),
                Vec::new(),
                property.ty.clone(),
                true,
            )));
        }
        let params = constructor_properties
            .iter()
            .map(|property| ValueParam {
                name: property.name.clone(),
                ty: property.ty.clone(),
                vararg_element: None,
                has_default: true,
                crossinline: false,
                noinline: false,
            })
            .collect();
        functions.push(Rc::new(synthesized(
            "copy".to_owned(),
            params,
            class_type.clone(),
            false,
        )));
    }

    /// The static members of an enum class: `values()`, `valueOf(String)` and `entries`.
    fn add_enum_members(
        &self,
        id: &ClassId,
        owner: &Owner,
        functions: &mut Vec<Rc<FunctionSymbol<'a>>>,
        properties: &mut Vec<Rc<PropertySymbol<'a>>>,
        origin: Origin,
    ) {
        let entry = Type::simple(id.clone());
        let statics = |name: &str, params: Vec<ValueParam>, return_type: Type| FunctionSymbol {
            contract: Default::default(),
            name: name.to_owned(),
            owner: owner.clone(),
            type_params: Vec::new(),
            receiver: None,
            params,
            return_type,
            visibility: Visibility::Public,
            modality: Modality::Final,
            flags: FunctionFlags {
                return_value_status: 0,
                is_static: true,
                ..FunctionFlags::default()
            },
            jvm_name: None,
            jvm_descriptor: None,
            origin,
            declaration: None,
        };
        functions.push(Rc::new(statics(
            "values",
            Vec::new(),
            Type::class(
                kotlin("Array"),
                vec![TypeArg::Type(Variance::Invariant, entry.clone())],
            ),
        )));
        functions.push(Rc::new(statics(
            "valueOf",
            vec![ValueParam {
                name: "value".to_owned(),
                ty: Type::string(),
                vararg_element: None,
                has_default: false,
                crossinline: false,
                noinline: false,
            }],
            entry.clone(),
        )));
        properties.push(Rc::new(PropertySymbol {
            name: "entries".to_owned(),
            owner: owner.clone(),
            type_params: Vec::new(),
            receiver: None,
            ty: Type::class(
                ClassId::new("kotlin.enums", "EnumEntries"),
                vec![TypeArg::Type(Variance::Invariant, entry)],
            ),
            is_var: false,
            is_const: false,
            is_jvm_field: false,
            is_lateinit: false,
            visibility: Visibility::Public,
            modality: Modality::Final,
            java_field: false,
            is_static: true,
            getter_jvm: None,
            setter_jvm: None,
            field_jvm: None,
            part: None,
            origin,
            declaration: None,
            constructor_parameter: None,
        }));
    }

    /// Registers a class that the checker builds (an object expression's anonymous class).
    pub fn register_class(&self, class: ClassSymbol<'a>) -> Rc<ClassSymbol<'a>> {
        let class = Rc::new(class);
        self.classes
            .borrow_mut()
            .insert(class.id.clone(), Some(Rc::clone(&class)));
        class
    }

    fn java_type(&self, ty: &JType, params: &[(String, TypeParamId)]) -> Type {
        let flexible = |lower: Type, upper: Type| {
            Type::Flexible(Box::new(lower), Box::new(upper.with_nullable(true)))
        };
        match ty {
            JType::Primitive(code) => Type::simple(kotlin(match code {
                'B' => "Byte",
                'C' => "Char",
                'D' => "Double",
                'F' => "Float",
                'I' => "Int",
                'J' => "Long",
                'S' => "Short",
                'Z' => "Boolean",
                _ => "Unit",
            })),
            JType::Var(name) => match params.iter().rev().find(|(param, _)| param == name) {
                Some((_, id)) => {
                    let param = Type::param(*id);
                    flexible(param.clone(), param)
                }
                None => Type::Error,
            },
            JType::Array(element) => {
                if let JType::Primitive(code) = element.as_ref() {
                    let name = match code {
                        'B' => "ByteArray",
                        'C' => "CharArray",
                        'D' => "DoubleArray",
                        'F' => "FloatArray",
                        'I' => "IntArray",
                        'J' => "LongArray",
                        'S' => "ShortArray",
                        _ => "BooleanArray",
                    };
                    let array = Type::simple(kotlin(name));
                    return flexible(array.clone(), array);
                }
                let element = self.java_type(element, params);
                flexible(
                    Type::class(
                        kotlin("Array"),
                        vec![TypeArg::Type(Variance::Invariant, element.clone())],
                    ),
                    Type::class(kotlin("Array"), vec![TypeArg::Type(Variance::Out, element)]),
                )
            }
            JType::Class { name, args } => {
                let args: Vec<TypeArg> = args
                    .iter()
                    .map(|arg| match arg {
                        JArg::Star => TypeArg::Star,
                        JArg::Exact(ty) => {
                            TypeArg::Type(Variance::Invariant, self.java_type(ty, params))
                        }
                        JArg::Extends(ty) => {
                            TypeArg::Type(Variance::Out, self.java_type(ty, params))
                        }
                        JArg::Super(ty) => TypeArg::Type(Variance::In, self.java_type(ty, params)),
                    })
                    .collect();
                match java_to_kotlin(name) {
                    Some((read_only, Some(mutable))) => flexible(
                        Type::class(mutable, args.clone()),
                        Type::class(read_only, args),
                    ),
                    Some((mapped, None)) => {
                        let ty = Type::class(mapped, args);
                        flexible(ty.clone(), ty)
                    }
                    None => {
                        let ty = Type::class(class_id_of_internal_name(name), args);
                        flexible(ty.clone(), ty)
                    }
                }
            }
        }
    }

    fn java_type_params(
        &self,
        params: &[JTypeParam],
        scope: &mut Vec<(String, TypeParamId)>,
    ) -> Vec<TypeParamId> {
        let ids: Vec<TypeParamId> = params
            .iter()
            .map(|param| {
                let id = self.new_param(&param.name, Variance::Invariant, false);
                scope.push((param.name.clone(), id));
                id
            })
            .collect();
        for (param, id) in params.iter().zip(&ids) {
            let bounds = if param.bounds.is_empty() {
                vec![self.java_type(
                    &JType::Class {
                        name: "java/lang/Object".to_owned(),
                        args: Vec::new(),
                    },
                    scope,
                )]
            } else {
                param
                    .bounds
                    .iter()
                    .map(|b| self.java_type(b, scope))
                    .collect()
            };
            self.set_bounds(*id, bounds);
        }
        ids
    }

    /// The table entry of `java.util.Map` for a method that a class overrides from it. A class that
    /// implements `Map` through any superinterface (`ConcurrentHashMap` through `ConcurrentMap`)
    /// takes the enhancement of the overridden member: `ConcurrentHashMap.merge` returns `V?`, as
    /// kotlinc output shows (`println(m.merge(..))` is `println(Object)`).
    /// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/enhancement/SignatureEnhancement.kt (overridden members; derived from kotlinc output for the table entry).
    fn overridden_map_entry(
        &self,
        class: &kt_classfile::JavaClass,
        name: &str,
        descriptor: &str,
    ) -> Option<&'static predefined::Enhancement> {
        if class.name == "java/util/Map" || !self.implements_map(class, 0) {
            return None;
        }
        // Only a nullable result is inherited: a not-platform result (`computeIfAbsent`) is not the same as no entry.
        predefined::lookup("java/util/Map", name, descriptor)
            .filter(|entry| entry.ret == Some(&[predefined::Qualifier::Nullable][..]))
    }

    fn implements_map(&self, class: &kt_classfile::JavaClass, depth: u32) -> bool {
        if depth > 16 {
            return false;
        }
        class
            .super_name
            .iter()
            .chain(class.interfaces.iter())
            .any(|name| {
                name == "java/util/Map"
                    || matches!(
                        self.classpath.java_class_file(name),
                        Ok(Some(parent)) if self.implements_map(&parent, depth + 1)
                    )
            })
    }

    fn java_class(
        &self,
        id: &ClassId,
        class: &kt_classfile::JavaClass,
    ) -> Result<ClassSymbol<'a>, String> {
        const ACC_PUBLIC: u16 = 0x0001;
        const ACC_PRIVATE: u16 = 0x0002;
        const ACC_PROTECTED: u16 = 0x0004;
        const ACC_STATIC: u16 = 0x0008;
        const ACC_FINAL: u16 = 0x0010;
        const ACC_BRIDGE: u16 = 0x0040;
        const ACC_INTERFACE: u16 = 0x0200;
        const ACC_ABSTRACT: u16 = 0x0400;
        const ACC_SYNTHETIC: u16 = 0x1000;
        const ACC_ANNOTATION: u16 = 0x2000;
        const ACC_ENUM: u16 = 0x4000;
        let visibility = |access: u16| {
            if access & ACC_PUBLIC != 0 {
                Visibility::Public
            } else if access & ACC_PROTECTED != 0 {
                Visibility::Protected
            } else if access & ACC_PRIVATE != 0 {
                Visibility::Private
            } else {
                Visibility::Internal
            }
        };
        let mut scope = Vec::new();
        let (type_params, superclass, interfaces) = match &class.signature {
            Some(signature) => {
                let parsed = parse_class_signature(signature)?;
                let ids = self.java_type_params(&parsed.type_params, &mut scope);
                (ids, parsed.superclass, parsed.interfaces)
            }
            None => (
                Vec::new(),
                class.super_name.as_ref().map(|name| JType::Class {
                    name: name.clone(),
                    args: Vec::new(),
                }),
                class
                    .interfaces
                    .iter()
                    .map(|name| JType::Class {
                        name: name.clone(),
                        args: Vec::new(),
                    })
                    .collect(),
            ),
        };
        let interface = class.access & ACC_INTERFACE != 0;
        // A purely implemented collection (`ArrayList`, `HashMap`, `TreeMap`, ..) has its Kotlin
        // collection interface as its last supertype, in place of the Java one, with the class's
        // own type parameters as plain (not flexible) arguments; `supertype_of_class` prefers
        // that path over the Java ones, whose arguments are flexible. A Kotlin call through it
        // (`l.first()` of an `ArrayList`, `m.getValue(k)` of a `TreeMap`) gets no
        // `checkNotNullExpressionValue`; through any other Java class (`SortedMap`,
        // `NavigableMap`, `AbstractMap`) kotlinc checks.
        // Kotlin: core/compiler.common.jvm/src/org/jetbrains/kotlin/load/java/FakePureImplementationsProvider.kt:init
        // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/enhancement/SignatureEnhancement.kt:enhanceSuperTypes
        let pure = match id.internal_name().as_str() {
            "java/util/ArrayList" | "java/util/LinkedList" => Some(collections("MutableList")),
            "java/util/HashSet" | "java/util/TreeSet" | "java/util/LinkedHashSet" => {
                Some(collections("MutableSet"))
            }
            "java/util/HashMap"
            | "java/util/TreeMap"
            | "java/util/LinkedHashMap"
            | "java/util/concurrent/ConcurrentHashMap"
            | "java/util/concurrent/ConcurrentSkipListMap" => Some(collections("MutableMap")),
            "java/util/function/UnaryOperator" => {
                Some(ClassId::new("java.util.function", "Function"))
            }
            "java/util/function/BinaryOperator" => {
                Some(ClassId::new("java.util.function", "BiFunction"))
            }
            _ => None,
        };
        let mut supertypes = Vec::new();
        for ty in superclass.iter().chain(&interfaces) {
            if interface && matches!(ty, JType::Class { name, .. } if name == "java/lang/Object") {
                continue;
            }
            // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/JavaTypeConversion.kt:toFirResolvedTypeRef
            let ty = self.java_type(ty, &scope).with_nullable(false);
            if pure.is_some() && ty.class_id() == pure.as_ref() {
                continue;
            }
            supertypes.push(ty);
        }
        // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/enhancement/SignatureEnhancement.kt:getPurelyImplementedSupertype
        if let Some(pure) = pure {
            let count = self
                .class(&pure)?
                .map_or(0, |class| class.type_params.len());
            let args: Vec<TypeArg> = if type_params.len() == count {
                type_params
                    .iter()
                    .map(|id| TypeArg::Type(Variance::Invariant, Type::param(*id)))
                    .collect()
            } else if type_params.len() == 1 && count > 1 {
                (0..count)
                    .map(|_| TypeArg::Type(Variance::Invariant, Type::param(type_params[0])))
                    .collect()
            } else {
                Vec::new()
            };
            if !args.is_empty() {
                supertypes.push(Type::class(pure, args));
            }
        }
        if supertypes.is_empty() {
            supertypes.push(Type::any());
        }
        let owner = Owner::Class(id.clone());
        let mut constructors = Vec::new();
        let mut functions = Vec::new();
        for method in &class.methods {
            if method.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0 || method.name == "<clinit>" {
                continue;
            }
            let signature = method.signature.as_deref().unwrap_or(&method.descriptor);
            let Ok(parsed) = parse_method_signature(signature) else {
                continue;
            };
            let mut method_scope = scope.clone();
            let method_params = self.java_type_params(&parsed.type_params, &mut method_scope);
            let entry = predefined::lookup(&class.name, &method.name, &method.descriptor);
            // The result of an overriding member takes the `Map` entry (`ConcurrentHashMap.merge`); its parameters do not.
            let result_entry = entry
                .or_else(|| self.overridden_map_entry(class, &method.name, &method.descriptor));
            // A Java varargs method (`ACC_VARARGS`) takes its last parameter as a `vararg` of the array's element
            // type: `int...` is `vararg Int`, `T...` is `vararg T` (derived from kotlinc output, probes `s1`, `s11`).
            let java_vararg_element = |index: usize| -> Option<Type> {
                const ACC_VARARGS: u16 = 0x0080;
                if method.access & ACC_VARARGS == 0 || index + 1 != parsed.params.len() {
                    return None;
                }
                let JType::Array(element) = &parsed.params[index] else {
                    return None;
                };
                Some(match element.as_ref() {
                    JType::Primitive(code) => Type::simple(kotlin(match code {
                        'B' => "Byte",
                        'C' => "Char",
                        'D' => "Double",
                        'F' => "Float",
                        'I' => "Int",
                        'J' => "Long",
                        'S' => "Short",
                        _ => "Boolean",
                    })),
                    other => match self.java_type(other, &method_scope) {
                        // The element of a platform array is its lower bound (`T!` is `T` for the element).
                        Type::Flexible(lower, _) => *lower,
                        ty => ty,
                    },
                })
            };
            let params: Vec<ValueParam> = parsed
                .params
                .iter()
                .enumerate()
                .map(|(index, ty)| ValueParam {
                    name: format!("p{index}"),
                    ty: predefined::enhance_param(
                        self.java_type(ty, &method_scope),
                        entry.and_then(|entry| entry.parameters.get(index).copied()),
                    ),
                    vararg_element: java_vararg_element(index),
                    has_default: false,
                    crossinline: false,
                    noinline: false,
                })
                .collect();
            // A Java `toString()` is a platform `String` whose lower bound is enhanced, and an inferred
            // type argument taken from it keeps `EnhancedNullability` (the expression keeps its platform
            // type, so kotlinc checks it). Derived from kotlinc 2.4.21 output, not from the
            // upstream source (probe: `BiDi({ BigDecimal.ONE }, BigDecimal::toString)` is
            // `BiDi<String@EnhancedNullability, BigDecimal>`; `Int::toString` and `Any::toString` are not).
            // `Object.toString` is `kotlin.Any.toString`, not enhanced (`Uri::toString`, `Int::toString`).
            let return_type = if method.name == "toString"
                && method.descriptor == "()Ljava/lang/String;"
                && method.access & ACC_STATIC == 0
                && class.name != "java/lang/Object"
            {
                let mut lower = Type::simple(kotlin("String")).with_nullable(false);
                if let Type::Class { meta, .. } = &mut lower {
                    meta.set_enhanced(true);
                }
                Type::Flexible(
                    Box::new(lower),
                    Box::new(Type::simple(kotlin("String")).with_nullable(true)),
                )
            } else {
                predefined::enhance_result(
                    self.java_type(&parsed.result, &method_scope),
                    result_entry.and_then(|entry| entry.ret),
                )
            };
            let symbol = FunctionSymbol {
                contract: Default::default(),
                name: method.name.clone(),
                owner: owner.clone(),
                type_params: method_params,
                receiver: None,
                params,
                return_type,
                visibility: visibility(method.access),
                modality: if method.access & ACC_ABSTRACT != 0 {
                    Modality::Abstract
                } else if method.access & ACC_FINAL != 0 {
                    Modality::Final
                } else {
                    Modality::Open
                },
                flags: FunctionFlags {
                    return_value_status: 0,
                    is_static: method.access & ACC_STATIC != 0,
                    ..FunctionFlags::default()
                },
                jvm_name: Some(method.name.clone()),
                jvm_descriptor: Some(method.descriptor.clone()),
                origin: Origin::Java,
                declaration: None,
            };
            if method.name == "<init>" {
                constructors.push(Rc::new(symbol));
            } else {
                functions.push(Rc::new(symbol));
            }
        }
        let mut properties = Vec::new();
        for field in &class.fields {
            // A private or package-private field of a library class is not visible from the
            // module's Kotlin code; a property of that name is the Kotlin view of a getter
            // (`ConcurrentHashMap.values` is `values()`, not `AbstractMap`'s field).
            if field.access & (ACC_SYNTHETIC | ACC_PRIVATE) != 0
                || field.access & (ACC_PUBLIC | ACC_PROTECTED) == 0
            {
                continue;
            }
            let signature = field.signature.as_deref().unwrap_or(&field.descriptor);
            let Ok(parsed) = parse_field_signature(signature) else {
                continue;
            };
            let is_static = field.access & ACC_STATIC != 0;
            let ty = if field.access & ACC_ENUM != 0 {
                Type::simple(id.clone())
            } else {
                self.java_type(&parsed, &scope)
            };
            properties.push(Rc::new(PropertySymbol {
                name: field.name.clone(),
                owner: owner.clone(),
                type_params: Vec::new(),
                receiver: None,
                ty,
                is_var: field.access & ACC_FINAL == 0,
                is_const: false,
                is_jvm_field: false,
                is_lateinit: false,
                visibility: visibility(field.access),
                modality: Modality::Final,
                java_field: true,
                is_static,
                getter_jvm: None,
                setter_jvm: None,
                field_jvm: Some((Some(field.name.clone()), Some(field.descriptor.clone()))),
                part: None,
                origin: Origin::Java,
                declaration: None,
                constructor_parameter: None,
            }));
        }
        let nested = class
            .inner_classes
            .iter()
            .filter(|entry| entry.outer.as_deref() == Some(class.name.as_str()))
            .filter_map(|entry| entry.simple_name.clone())
            .collect();
        let enum_entries = class
            .fields
            .iter()
            .filter(|field| field.access & ACC_ENUM != 0)
            .map(|field| field.name.clone())
            .collect();
        Ok(ClassSymbol {
            id: id.clone(),
            kind: if class.access & ACC_ANNOTATION != 0 {
                ClassKind::Annotation
            } else if interface {
                ClassKind::Interface
            } else if class.access & ACC_ENUM != 0 {
                ClassKind::Enum
            } else {
                ClassKind::Class
            },
            modality: if interface || class.access & ACC_ABSTRACT != 0 {
                Modality::Abstract
            } else if class.access & ACC_FINAL != 0 {
                Modality::Final
            } else {
                Modality::Open
            },
            visibility: visibility(class.access),
            is_data: false,
            is_inner: false,
            is_value: false,
            is_fun_interface: false,
            type_params,
            type_param_names: Vec::new(),
            type_params_bounded: false,
            supertypes,
            companion: None,
            nested,
            enum_entries,
            enum_entry_bodies: Vec::new(),
            constructors,
            functions,
            properties,
            origin: Origin::Java,
            jvm_name: class.name.clone(),
        })
    }

    /// The type context of the body of a source class: its file, the class chain, and the type
    /// parameters of the class (and of its outer classes, for an inner class).
    pub fn class_context(&self, id: &ClassId) -> Result<TypeContext, String> {
        let source = self
            .module
            .classes
            .get(id)
            .ok_or_else(|| format!("{id} is not a source class"))?;
        let mut chain = vec![id.clone()];
        let mut outer = source.outer.clone();
        while let Some(outer_id) = outer {
            outer = self
                .module
                .classes
                .get(&outer_id)
                .and_then(|c| c.outer.clone());
            chain.insert(0, outer_id);
        }
        let mut context = TypeContext {
            file: source.file,
            classes: chain.clone(),
            params: Vec::new(),
        };
        for (index, class_id) in chain.iter().enumerate() {
            let inner_or_self = index + 1 == chain.len()
                || chain[index + 1..].iter().all(|c| {
                    self.module
                        .classes
                        .get(c)
                        .is_some_and(|s| s.declaration.modifiers.has("inner"))
                });
            if !inner_or_self {
                continue;
            }
            let symbol = self
                .class(class_id)?
                .ok_or_else(|| format!("{class_id} not loaded"))?;
            let declaration = self.module.classes[class_id].declaration;
            for (parameter, id) in declaration.type_parameters.iter().zip(&symbol.type_params) {
                context.params.push((parameter.name.clone(), *id));
            }
        }
        Ok(context)
    }

    fn source_class(&self, id: &ClassId) -> Result<ClassSymbol<'a>, String> {
        let source = &self.module.classes[id];
        let declaration: &'a ClassDeclaration = source.declaration;
        let modifiers = &declaration.modifiers;
        let kind = match declaration.kind {
            AstClassKind::Interface => ClassKind::Interface,
            AstClassKind::Object if modifiers.has("companion") => ClassKind::Companion,
            AstClassKind::Object => ClassKind::Object,
            AstClassKind::Class if modifiers.has("enum") => ClassKind::Enum,
            AstClassKind::Class if modifiers.has("annotation") => ClassKind::Annotation,
            AstClassKind::Class => ClassKind::Class,
        };
        // The header sees the outer classes and their type parameters (for an inner class), and its
        // own type parameters, but not its own nested classes.
        let mut header = match &source.outer {
            Some(outer) => {
                let mut context = self.class_context(outer)?;
                if !modifiers.has("inner") {
                    context.params.clear();
                }
                context
            }
            None => TypeContext {
                file: source.file,
                classes: self.module.local_siblings(id),
                ..TypeContext::default()
            },
        };
        let type_params = self.source_type_params(&declaration.type_parameters, &mut header)?;
        self.apply_constraints(
            &type_params,
            &declaration.type_parameters,
            &declaration.constraints,
            &header,
        )?;
        let mut supertypes = Vec::new();
        for supertype in &declaration.supertypes {
            supertypes.push(mark_supertype_aliases(
                self.type_of(&supertype.ty, &header)?,
            ));
        }
        if kind == ClassKind::Enum {
            supertypes.insert(
                0,
                Type::class(
                    kotlin("Enum"),
                    vec![TypeArg::Type(Variance::Invariant, Type::simple(id.clone()))],
                ),
            );
        }
        if supertypes.is_empty() {
            supertypes.push(Type::any());
        }
        // Register the class before its members, so that member types may refer to it.
        let modality = if modifiers.has("sealed") {
            Modality::Sealed
        } else if kind == ClassKind::Interface || modifiers.has("abstract") {
            Modality::Abstract
        } else if modifiers.has("open") {
            Modality::Open
        } else {
            Modality::Final
        };
        let class_type = Type::class(
            id.clone(),
            type_params
                .iter()
                .map(|p| TypeArg::Type(Variance::Invariant, Type::param(*p)))
                .collect(),
        );
        // A local class of a function is local, as an anonymous object is (kotlinc's `Visibility.LOCAL`).
        let visibility = if self.module.local_simple_names.contains_key(id) {
            Visibility::Local
        } else {
            visibility_of_modifiers(modifiers, Visibility::Public)
        };
        let skeleton = ClassSymbol {
            id: id.clone(),
            kind,
            modality,
            visibility,
            is_data: modifiers.has("data"),
            is_inner: modifiers.has("inner"),
            is_value: modifiers.has("value"),
            is_fun_interface: modifiers.has("fun"),
            type_params: type_params.clone(),
            type_param_names: Vec::new(),
            type_params_bounded: false,
            supertypes: supertypes.clone(),
            companion: self.module.companion(id),
            nested: self
                .module
                .nested_names(id)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            enum_entries: declaration
                .body
                .as_ref()
                .map(|body| body.enum_entries.iter().map(|e| e.name.clone()).collect())
                .unwrap_or_default(),
            enum_entry_bodies: declaration
                .body
                .as_ref()
                .map(|body| {
                    body.enum_entries
                        .iter()
                        .filter(|e| e.body.is_some())
                        .map(|e| e.name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            constructors: Vec::new(),
            functions: Vec::new(),
            properties: Vec::new(),
            origin: Origin::Source { file: source.file },
            jvm_name: id.internal_name(),
        };
        self.classes
            .borrow_mut()
            .insert(id.clone(), Some(Rc::new(skeleton)));
        let context = self.class_context(id)?;
        let owner = Owner::Class(id.clone());
        let origin = Origin::Source { file: source.file };
        let mut constructors = Vec::new();
        let mut properties = Vec::new();
        let mut functions = Vec::new();
        if let Some(primary) = &declaration.primary_constructor {
            let params = self.source_params(&primary.parameters, &context)?;
            for (parameter, value) in primary.parameters.iter().zip(&params) {
                if parameter.property.is_some() {
                    properties.push(Rc::new(PropertySymbol {
                        name: parameter.name.clone(),
                        owner: owner.clone(),
                        type_params: Vec::new(),
                        receiver: None,
                        ty: value.ty.clone(),
                        is_var: parameter.property == Some(true),
                        is_const: false,
                        is_jvm_field: has_annotation(&parameter.modifiers, "JvmField"),
                        is_lateinit: false,
                        visibility: inherited_visibility(
                            self,
                            &parameter.name,
                            &parameter.modifiers,
                            &supertypes,
                            |class| {
                                class
                                    .properties
                                    .iter()
                                    .filter(|candidate| {
                                        candidate.name == parameter.name
                                            && !candidate.is_static
                                            && candidate.receiver.is_none()
                                            && candidate.visibility != Visibility::Private
                                    })
                                    .map(|candidate| candidate.visibility)
                                    .collect()
                            },
                        )?
                        .unwrap_or_else(|| {
                            visibility_of_modifiers(&parameter.modifiers, Visibility::Public)
                        }),
                        modality: modality_of_modifiers(&parameter.modifiers, kind),
                        java_field: false,
                        is_static: false,
                        getter_jvm: None,
                        setter_jvm: None,
                        field_jvm: None,
                        part: None,
                        origin,
                        declaration: None,
                        constructor_parameter: Some(parameter),
                    }));
                }
            }
            constructors.push(Rc::new(FunctionSymbol {
                contract: Default::default(),
                name: "<init>".to_owned(),
                owner: owner.clone(),
                type_params: Vec::new(),
                receiver: None,
                params,
                return_type: class_type.clone(),
                visibility: visibility_of_modifiers(&primary.modifiers, Visibility::Public),
                modality: Modality::Final,
                flags: FunctionFlags {
                    return_value_status: 0,
                    jvm_overloads: has_annotation(&primary.modifiers, "JvmOverloads"),
                    synchronized: false,
                    ..FunctionFlags::default()
                },
                jvm_name: None,
                jvm_descriptor: None,
                origin,
                declaration: None,
            }));
        }
        let mut has_secondary = false;
        if let Some(body) = &declaration.body {
            for member in &body.members {
                match member {
                    Member::Declaration(Declaration::Function(function)) => {
                        let mut symbol =
                            self.source_function(function, owner.clone(), &context, origin)?;
                        if let Some(inherited) = inherited_visibility(
                            self,
                            &symbol.name,
                            &function.modifiers,
                            &supertypes,
                            |class| {
                                class
                                    .functions
                                    .iter()
                                    .filter(|candidate| {
                                        candidate.name == symbol.name
                                            && !candidate.flags.is_static
                                            && candidate.receiver.is_none()
                                            && candidate.visibility != Visibility::Private
                                            && candidate.params.len() == symbol.params.len()
                                            && candidate
                                                .params
                                                .iter()
                                                .zip(&symbol.params)
                                                .all(|(a, b)| a.ty == b.ty)
                                    })
                                    .map(|candidate| candidate.visibility)
                                    .collect()
                            },
                        )? {
                            symbol.visibility = inherited;
                        }
                        functions.push(Rc::new(symbol));
                    }
                    Member::Declaration(Declaration::Property(property)) => {
                        let mut symbol =
                            self.source_property(property, owner.clone(), &context, origin, kind)?;
                        if let Some(inherited) = inherited_visibility(
                            self,
                            &property.name,
                            &property.modifiers,
                            &supertypes,
                            |class| {
                                class
                                    .properties
                                    .iter()
                                    .filter(|candidate| {
                                        candidate.name == property.name
                                            && !candidate.is_static
                                            && candidate.receiver.is_none()
                                            && candidate.visibility != Visibility::Private
                                    })
                                    .map(|candidate| candidate.visibility)
                                    .collect()
                            },
                        )? {
                            symbol.visibility = inherited;
                        }
                        properties.push(Rc::new(symbol));
                    }
                    Member::SecondaryConstructor(constructor) => {
                        has_secondary = true;
                        constructors.push(Rc::new(FunctionSymbol {
                            contract: Default::default(),
                            name: "<init>".to_owned(),
                            owner: owner.clone(),
                            type_params: Vec::new(),
                            receiver: None,
                            params: self.source_params(&constructor.parameters, &context)?,
                            return_type: class_type.clone(),
                            visibility: visibility_of_modifiers(
                                &constructor.modifiers,
                                Visibility::Public,
                            ),
                            modality: Modality::Final,
                            flags: FunctionFlags::default(),
                            jvm_name: None,
                            jvm_descriptor: None,
                            origin,
                            declaration: None,
                        }));
                    }
                    _ => {}
                }
            }
        }
        if declaration.primary_constructor.is_none()
            && !has_secondary
            && matches!(
                kind,
                ClassKind::Class | ClassKind::Enum | ClassKind::Object | ClassKind::Companion
            )
        {
            let private = matches!(
                kind,
                ClassKind::Object | ClassKind::Companion | ClassKind::Enum
            ) || modality == Modality::Sealed;
            constructors.push(Rc::new(FunctionSymbol {
                contract: Default::default(),
                name: "<init>".to_owned(),
                owner: owner.clone(),
                type_params: Vec::new(),
                receiver: None,
                params: Vec::new(),
                return_type: class_type.clone(),
                visibility: if private {
                    Visibility::Private
                } else {
                    Visibility::Public
                },
                modality: Modality::Final,
                flags: FunctionFlags::default(),
                jvm_name: None,
                jvm_descriptor: None,
                origin,
                declaration: None,
            }));
        }
        if modifiers.has("data") {
            self.add_data_members(&owner, &class_type, &properties, &mut functions, origin);
        }
        if kind == ClassKind::Enum {
            self.add_enum_members(id, &owner, &mut functions, &mut properties, origin);
        }
        let skeleton = self
            .classes
            .borrow()
            .get(id)
            .cloned()
            .flatten()
            .expect("registered above");
        Ok(ClassSymbol {
            id: id.clone(),
            kind,
            modality,
            visibility: skeleton.visibility,
            is_data: skeleton.is_data,
            is_inner: skeleton.is_inner,
            is_value: skeleton.is_value,
            is_fun_interface: skeleton.is_fun_interface,
            type_params,
            type_param_names: declaration
                .type_parameters
                .iter()
                .map(|p| {
                    let variance = if p.modifiers.has("in") {
                        Variance::In
                    } else if p.modifiers.has("out") {
                        Variance::Out
                    } else {
                        Variance::Invariant
                    };
                    (p.name.clone(), variance)
                })
                .collect(),
            type_params_bounded: declaration
                .type_parameters
                .iter()
                .any(|p| p.bound.is_some()),
            supertypes: skeleton.supertypes.clone(),
            companion: skeleton.companion.clone(),
            nested: skeleton.nested.clone(),
            enum_entries: skeleton.enum_entries.clone(),
            enum_entry_bodies: skeleton.enum_entry_bodies.clone(),
            constructors,
            functions,
            properties,
            origin,
            jvm_name: id.internal_name(),
        })
    }

    fn source_params(
        &self,
        parameters: &'a [Parameter],
        context: &TypeContext,
    ) -> Result<Vec<ValueParam>, String> {
        let mut params = Vec::with_capacity(parameters.len());
        for parameter in parameters {
            let declared = match &parameter.ty {
                Some(ty) => self.type_of(ty, context)?,
                None => Type::Error,
            };
            let vararg = parameter.modifiers.has("vararg");
            let ty = if vararg {
                array_of(&declared)
            } else {
                declared.clone()
            };
            params.push(ValueParam {
                name: parameter.name.clone(),
                ty,
                vararg_element: vararg.then_some(declared),
                has_default: parameter.default.is_some(),
                crossinline: parameter.modifiers.has("crossinline"),
                noinline: parameter.modifiers.has("noinline"),
            });
        }
        Ok(params)
    }

    /// A source function. Its return type is the declared one, `Unit` for a block body without
    /// one, and `Type::Error` for an expression body without one until the checker infers it.
    pub fn source_function(
        &self,
        function: &'a FunctionDeclaration,
        owner: Owner,
        context: &TypeContext,
        origin: Origin,
    ) -> Result<FunctionSymbol<'a>, String> {
        let mut context = context.clone();
        let type_params = self.source_type_params(&function.type_parameters, &mut context)?;
        self.apply_constraints(
            &type_params,
            &function.type_parameters,
            &function.constraints,
            &context,
        )?;
        let receiver = match &function.receiver {
            Some(receiver) => Some(self.type_of(receiver, &context)?),
            None => None,
        };
        let params = self.source_params(&function.parameters, &context)?;
        let return_type = match (&function.return_type, &function.body) {
            (Some(ty), _) => self.type_of(ty, &context)?,
            (None, Some(kt_parse::ast::FunctionBody::Expression(_))) => self
                .inferred_type(function as *const _ as usize)
                .unwrap_or(Type::Error),
            (None, _) => Type::unit(),
        };
        let modifiers = &function.modifiers;
        let in_interface = matches!(&owner, Owner::Class(id) if self.module.classes.get(id).is_some_and(|c| c.declaration.kind == AstClassKind::Interface));
        Ok(FunctionSymbol {
            contract: Default::default(),
            name: function.name.clone().unwrap_or_default(),
            owner,
            type_params,
            receiver,
            params,
            return_type,
            visibility: visibility_of_modifiers(modifiers, Visibility::Public),
            modality: if modifiers.has("abstract") || (in_interface && function.body.is_none()) {
                Modality::Abstract
            } else if modifiers.has("open")
                || (modifiers.has("override") && !modifiers.has("final"))
                || in_interface
            {
                Modality::Open
            } else {
                Modality::Final
            },
            flags: FunctionFlags {
                return_value_status: 0,
                inline: modifiers.has("inline"),
                operator: modifiers.has("operator"),
                infix: modifiers.has("infix"),
                suspend: modifiers.has("suspend"),
                external: modifiers.has("external"),
                tailrec: modifiers.has("tailrec"),
                is_static: false,
                jvm_static: has_annotation(modifiers, "JvmStatic"),
                jvm_overloads: has_annotation(modifiers, "JvmOverloads"),
                jvm_synthetic: has_annotation(modifiers, "JvmSynthetic"),
                synchronized: has_annotation(modifiers, "Synchronized"),
                is_override: modifiers.has("override"),
                body_class: None,
                throws: self.throws_classes(modifiers, &context)?,
                default_return_type: None,
                body_owner: None,
            },
            jvm_name: annotation_string_arg(modifiers, "JvmName"),
            jvm_descriptor: None,
            origin,
            declaration: Some(function),
        })
    }

    /// The exception classes listed in `@Throws(E1::class, ...)` on a function declaration.
    fn throws_classes(
        &self,
        modifiers: &Modifiers,
        context: &TypeContext,
    ) -> Result<Vec<ClassId>, String> {
        let mut classes = Vec::new();
        for annotation in &modifiers.annotations {
            if annotation.target.is_some() {
                continue;
            }
            let is_throws = matches!(
                &annotation.ty,
                kt_parse::ast::TypeRef::Named { parts, .. }
                    if parts.last().is_some_and(|part| part.name == "Throws")
            );
            if !is_throws {
                continue;
            }
            for argument in &annotation.arguments {
                if let kt_parse::ast::Expr::ClassLiteral { receiver, .. } = &argument.value
                    && let Some(parts) = qualified_name_parts(receiver)
                {
                    let ty_ref = kt_parse::ast::TypeRef::Named {
                        parts: parts
                            .into_iter()
                            .map(|name| kt_parse::ast::TypePart {
                                name,
                                arguments: Vec::new(),
                            })
                            .collect(),
                        nullable: false,
                        line: annotation.line,
                    };
                    if let Type::Class { id, .. } = self.type_of(&ty_ref, context)? {
                        classes.push(id);
                    }
                }
            }
        }
        Ok(classes)
    }

    pub fn source_property(
        &self,
        property: &'a PropertyDeclaration,
        owner: Owner,
        context: &TypeContext,
        origin: Origin,
        class_kind: ClassKind,
    ) -> Result<PropertySymbol<'a>, String> {
        let mut context = context.clone();
        let type_params = self.source_type_params(&property.type_parameters, &mut context)?;
        self.apply_constraints(
            &type_params,
            &property.type_parameters,
            &property.constraints,
            &context,
        )?;
        let receiver = match &property.receiver {
            Some(receiver) => Some(self.type_of(receiver, &context)?),
            None => None,
        };
        let ty = match &property.ty {
            Some(ty) => self.type_of(ty, &context)?,
            None => self
                .inferred_type(property as *const _ as usize)
                .unwrap_or(Type::Error),
        };
        let modifiers = &property.modifiers;
        Ok(PropertySymbol {
            name: property.name.clone(),
            owner,
            type_params,
            receiver,
            ty,
            is_var: property.mutable,
            is_const: modifiers.has("const"),
            is_jvm_field: has_annotation(modifiers, "JvmField"),
            is_lateinit: modifiers.has("lateinit"),
            visibility: visibility_of_modifiers(modifiers, Visibility::Public),
            modality: modality_of_modifiers(modifiers, class_kind),
            java_field: false,
            is_static: false,
            getter_jvm: None,
            setter_jvm: None,
            field_jvm: None,
            part: None,
            origin,
            declaration: Some(property),
            constructor_parameter: None,
        })
    }

    // ---- packages ----

    /// The top-level functions and properties of a package, from the sources and the libraries.
    pub fn package(&self, package: &str) -> Result<Rc<PackageScope<'a>>, String> {
        if let Some(found) = self.packages.borrow().get(package) {
            return Ok(Rc::clone(found));
        }
        let mut scope = PackageScope::default();
        for (file, function) in self.module.functions.get(package).into_iter().flatten() {
            let context = TypeContext {
                file: *file,
                ..TypeContext::default()
            };
            let owner = Owner::Package {
                package: package.to_owned(),
                facade: None,
            };
            let symbol =
                self.source_function(function, owner, &context, Origin::Source { file: *file })?;
            scope
                .functions
                .entry(symbol.name.clone())
                .or_default()
                .push(Rc::new(symbol));
        }
        for (file, property) in self.module.properties.get(package).into_iter().flatten() {
            let context = TypeContext {
                file: *file,
                ..TypeContext::default()
            };
            let owner = Owner::Package {
                package: package.to_owned(),
                facade: None,
            };
            let symbol = self.source_property(
                property,
                owner,
                &context,
                Origin::Source { file: *file },
                ClassKind::Class,
            )?;
            scope
                .properties
                .entry(symbol.name.clone())
                .or_default()
                .push(Rc::new(symbol));
        }
        let owner = |facade: Option<String>| Owner::Package {
            package: package.to_owned(),
            facade,
        };
        if let Some(builtins) = self.classpath.builtin_package(package) {
            for function in &builtins.functions {
                let symbol = self.meta_function(
                    function,
                    owner(None),
                    &MetaScope::default(),
                    Origin::Builtin,
                );
                scope
                    .functions
                    .entry(symbol.name.clone())
                    .or_default()
                    .push(Rc::new(symbol));
            }
            for property in &builtins.properties {
                let symbol = self.meta_property(
                    property,
                    owner(None),
                    &MetaScope::default(),
                    Origin::Builtin,
                );
                scope
                    .properties
                    .entry(symbol.name.clone())
                    .or_default()
                    .push(Rc::new(symbol));
            }
        }
        let facades = self.classpath.facades(package)?;
        let renamed = renamed_visible_signatures(&facades);
        for facade in facades.iter() {
            for function in &facade.members.functions {
                if facade_function_hidden(facade, function, &renamed) {
                    continue;
                }
                let mut symbol = self.meta_function(
                    function,
                    owner(Some(facade.facade.clone())),
                    &MetaScope::default(),
                    Origin::Kotlin,
                );
                symbol.flags.body_class = Some(facade.part.clone());
                // A private function of a library file is not visible outside it
                // (`split(":", limit = 2)` is the public `vararg` overload, not the private
                // `split(CharSequence, String, ..)` of `Strings.kt`).
                if symbol.visibility == crate::symbols::Visibility::Private {
                    continue;
                }
                scope
                    .functions
                    .entry(symbol.name.clone())
                    .or_default()
                    .push(Rc::new(symbol));
            }
            for property in &facade.members.properties {
                let mut symbol = self.meta_property(
                    property,
                    owner(Some(facade.facade.clone())),
                    &MetaScope::default(),
                    Origin::Kotlin,
                );
                symbol.part = Some(facade.part.clone());
                scope
                    .properties
                    .entry(symbol.name.clone())
                    .or_default()
                    .push(Rc::new(symbol));
            }
        }
        let scope = Rc::new(scope);
        self.packages
            .borrow_mut()
            .insert(package.to_owned(), Rc::clone(&scope));
        Ok(scope)
    }
}

/// `Array<T>` for a `vararg` of `T`, or the primitive array of a primitive `T`.
pub fn array_of(element: &Type) -> Type {
    if let Type::Class {
        id,
        nullable: false,
        ..
    } = element
        && id.package == "kotlin"
    {
        let primitive = match id.relative.as_str() {
            "Int" => Some("IntArray"),
            "Long" => Some("LongArray"),
            "Char" => Some("CharArray"),
            "Byte" => Some("ByteArray"),
            "Short" => Some("ShortArray"),
            "Boolean" => Some("BooleanArray"),
            "Float" => Some("FloatArray"),
            "Double" => Some("DoubleArray"),
            _ => None,
        };
        if let Some(name) = primitive {
            return Type::simple(kotlin(name));
        }
    }
    Type::class(
        kotlin("Array"),
        vec![TypeArg::Type(Variance::Out, element.clone())],
    )
}

/// A class id from a JVM internal name: `java/util/Map$Entry` is `java.util` + `Map.Entry`.
pub fn class_id_of_internal_name(name: &str) -> ClassId {
    match name.rsplit_once('/') {
        Some((package, relative)) => {
            ClassId::new(package.replace('/', "."), relative.replace('$', "."))
        }
        None => ClassId::new("", name.replace('$', ".")),
    }
}

/// Replaces type parameters with the arguments they stand for.
/// The variance of a type argument of an expanded typealias: the declared variance of the expansion's
/// argument, or, when that is invariant and the argument is a typealias parameter, the use-site
/// projection given to the alias (`Comparator<in T>` expands to `java.util.Comparator<in T>`).
// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/TypeAliasExpansion.kt:expandTypeAlias
fn alias_projection(
    variance: Variance,
    inner: &Type,
    map: &HashMap<TypeParamId, TypeArg>,
) -> Variance {
    if variance != Variance::Invariant {
        return variance;
    }
    match inner {
        Type::Param { id, .. } => match map.get(id) {
            Some(TypeArg::Type(projection, _)) => *projection,
            _ => variance,
        },
        _ => variance,
    }
}

pub fn substitute(ty: &Type, map: &HashMap<TypeParamId, TypeArg>) -> Type {
    match ty {
        Type::Param { id, nullable, meta } => match map.get(id) {
            Some(TypeArg::Type(_, arg)) => {
                let mut replaced = if *nullable {
                    arg.clone().with_nullable(true)
                } else {
                    arg.clone()
                };
                // A marked position (`mark_definitely_not_null`) keeps its lower bound definitely
                // not null when a flexible argument is substituted into it.
                if meta.is_definitely_not_null() {
                    let lower = match &mut replaced {
                        Type::Flexible(lower, _) => lower.as_mut(),
                        other => other,
                    };
                    if let Type::Param {
                        nullable: false,
                        meta: lower_meta,
                        ..
                    } = lower
                    {
                        lower_meta.set_definitely_not_null();
                    }
                }
                if let Some(name) = meta.parameter_name()
                    && replaced.parameter_name().is_none()
                {
                    replaced = replaced.with_parameter_name(name.to_owned());
                }
                replaced
            }
            Some(TypeArg::Star) => Type::nullable_any(),
            None => ty.clone(),
        },
        Type::Class {
            id,
            args,
            nullable,
            extension,
            meta,
        } => {
            let mut new_meta = meta.clone();
            if let Some(abbrev) = meta.abbreviated() {
                let new_args = abbrev
                    .args
                    .iter()
                    .map(|arg| match arg {
                        TypeArg::Star => TypeArg::Star,
                        TypeArg::Type(variance, inner) => {
                            TypeArg::Type(*variance, substitute(inner, map))
                        }
                    })
                    .collect();
                new_meta.set_abbreviated(Some(crate::types::TypeAbbrev {
                    id: abbrev.id.clone(),
                    args: new_args,
                    nullable: abbrev.nullable,
                }));
            }
            if !meta.outer_args().is_empty() {
                let outer = meta
                    .outer_args()
                    .iter()
                    .map(|arg| match arg {
                        TypeArg::Star => TypeArg::Star,
                        TypeArg::Type(variance, inner) => {
                            TypeArg::Type(*variance, substitute(inner, map))
                        }
                    })
                    .collect();
                new_meta.set_outer_args(outer);
            }
            Type::Class {
                id: id.clone(),
                args: args
                    .iter()
                    .map(|arg| match arg {
                        TypeArg::Star => TypeArg::Star,
                        // A type parameter given a star projection (`HashMap<*, *>` expands the alias `HashMap<K, V>` to
                        // `java.util.HashMap<K, V>`) stays a star projection in the argument, not `Any?`: a `Signature`
                        // writes `**`, and `HashMap<String, Int>` is a `HashMap<*, *>`. Derived from kotlinc output (probe
                        // `q4` of row 15u38x1a: `Ljava/util/HashMap<**>;`; probe `q7`: the call resolves).
                        TypeArg::Type(_, Type::Param { id, .. })
                            if matches!(map.get(id), Some(TypeArg::Star)) =>
                        {
                            TypeArg::Star
                        }
                        TypeArg::Type(variance, inner) => TypeArg::Type(
                            alias_projection(*variance, inner, map),
                            substitute(inner, map),
                        ),
                    })
                    .collect(),
                nullable: *nullable,
                extension: *extension,
                meta: new_meta,
            }
        }
        Type::Flexible(lower, upper) => Type::Flexible(
            Box::new(substitute(lower, map)),
            Box::new(substitute(upper, map)),
        ),
        Type::Error => Type::Error,
    }
}

fn visibility_of(visibility: MVisibility) -> Visibility {
    match visibility {
        MVisibility::Internal => Visibility::Internal,
        MVisibility::Private => Visibility::Private,
        MVisibility::Protected => Visibility::Protected,
        MVisibility::Public => Visibility::Public,
        MVisibility::PrivateToThis => Visibility::PrivateToThis,
        MVisibility::Local => Visibility::Local,
    }
}

fn modality_of(modality: MModality) -> Modality {
    match modality {
        MModality::Final => Modality::Final,
        MModality::Open => Modality::Open,
        MModality::Abstract => Modality::Abstract,
        MModality::Sealed => Modality::Sealed,
    }
}

fn qualified_name_parts(expr: &kt_parse::ast::Expr) -> Option<Vec<String>> {
    match expr {
        kt_parse::ast::Expr::Name { name, .. } => Some(vec![name.clone()]),
        kt_parse::ast::Expr::Member { receiver, name, .. } => {
            let mut parts = qualified_name_parts(receiver)?;
            parts.push(name.clone());
            Some(parts)
        }
        _ => None,
    }
}

/// Whether a declaration has an annotation with this simple name, such as `JvmStatic`.
fn has_annotation(modifiers: &Modifiers, name: &str) -> bool {
    modifiers.annotations.iter().any(|annotation| {
        matches!(&annotation.ty, kt_parse::ast::TypeRef::Named { parts, .. }
            if parts.last().is_some_and(|part| part.name == name))
    })
}

/// The string-literal first argument of an annotation with this simple name, such as `@JvmName("x")`.
fn annotation_string_arg(modifiers: &Modifiers, name: &str) -> Option<String> {
    let annotation = modifiers.annotations.iter().find(|annotation| {
        annotation.target.is_none()
            && matches!(&annotation.ty, kt_parse::ast::TypeRef::Named { parts, .. }
                if parts.last().is_some_and(|part| part.name == name))
    })?;
    let first = annotation.arguments.first()?;
    match &first.value {
        kt_parse::ast::Expr::String { parts, .. } => {
            let mut text = String::new();
            for part in parts {
                match part {
                    kt_parse::ast::StringPart::Text(chunk) => text.push_str(chunk),
                    _ => return None,
                }
            }
            Some(text)
        }
        _ => None,
    }
}

/// The visibility an `override` property with no visibility modifier inherits from the overridden
/// properties of its supertypes: the widest of their visibilities, when the declaration's own is
/// unknown (`FirStatusResolver.resolveVisibility`, upstream commit 9180ce6a,
/// `compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/transformers/FirStatusResolver.kt`). A
/// public overridden property wins over the others. `protected` and `internal` are inherited as
/// they are; a `protected` and an `internal` overridden property are incomparable upstream
/// (`Visibilities.compare` gives `null`), so that case is refused (row 15u37n2a). `None` keeps the
/// default `public`.
fn inherited_visibility(
    session: &Session<'_>,
    name: &str,
    modifiers: &Modifiers,
    supertypes: &[Type],
    overridden: impl Fn(&crate::symbols::ClassSymbol<'_>) -> Vec<Visibility>,
) -> Result<Option<Visibility>, String> {
    if !modifiers.has("override")
        || ["private", "protected", "internal", "public"]
            .iter()
            .any(|modifier| modifiers.has(modifier))
    {
        return Ok(None);
    }
    let mut protected = false;
    let mut internal = false;
    for supertype in supertypes {
        for (id, _) in crate::check::lookup::hierarchy(session, supertype)? {
            let Some(class) = session.class(&id)? else {
                continue;
            };
            for visibility in overridden(&class) {
                match visibility {
                    Visibility::Public => return Ok(None),
                    Visibility::Protected => protected = true,
                    Visibility::Internal => internal = true,
                    _ => {}
                }
            }
        }
    }
    match (protected, internal) {
        (true, true) => Err(format!(
            "override of `{}` with protected and internal overridden properties is not supported yet (row 15u37n2a)",
            name
        )),
        (true, false) => Ok(Some(Visibility::Protected)),
        (false, true) => Ok(Some(Visibility::Internal)),
        (false, false) => Ok(None),
    }
}

fn visibility_of_modifiers(modifiers: &Modifiers, default: Visibility) -> Visibility {
    if modifiers.has("private") {
        Visibility::Private
    } else if modifiers.has("protected") {
        Visibility::Protected
    } else if modifiers.has("internal") {
        Visibility::Internal
    } else if modifiers.has("public") {
        Visibility::Public
    } else {
        default
    }
}

fn modality_of_modifiers(modifiers: &Modifiers, class_kind: ClassKind) -> Modality {
    if modifiers.has("abstract") {
        Modality::Abstract
    } else if modifiers.has("open")
        || (class_kind == ClassKind::Interface && !modifiers.has("final"))
        || (modifiers.has("override") && !modifiers.has("final"))
    {
        Modality::Open
    } else {
        Modality::Final
    }
}

/// Marks typealias expansions appearing inside a supertype's type arguments as unexpanded aliases
/// (matching FIR's `FirJvmSignatureSerializer.mapTypeDefault` behavior on inferred return types).
fn mark_supertype_aliases(ty: Type) -> Type {
    fn mark_arg(ty: Type) -> Type {
        match ty {
            Type::Class {
                id,
                args,
                nullable,
                extension,
                mut meta,
            } => {
                if meta.abbreviated().is_some() {
                    meta.set_unexpanded_alias(true);
                }
                let args = args
                    .into_iter()
                    .map(|arg| match arg {
                        TypeArg::Star => TypeArg::Star,
                        TypeArg::Type(v, inner) => TypeArg::Type(v, mark_arg(inner)),
                    })
                    .collect();
                Type::Class {
                    id,
                    args,
                    nullable,
                    extension,
                    meta,
                }
            }
            other => other,
        }
    }
    match ty {
        Type::Class {
            id,
            args,
            nullable,
            extension,
            meta,
        } => Type::Class {
            id,
            args: args
                .into_iter()
                .map(|arg| match arg {
                    TypeArg::Star => TypeArg::Star,
                    TypeArg::Type(v, inner) => TypeArg::Type(v, mark_arg(inner)),
                })
                .collect(),
            nullable,
            extension,
            meta,
        },
        other => other,
    }
}

/// The class a declaration name refers to: `Companion` for an unnamed companion object.
pub fn declared_class_name(declaration: &ClassDeclaration) -> &str {
    class_name(declaration)
}

/// The signatures (name, receiver, arity) of the library functions that a `@JvmName` renames and
/// whose JVM method is not synthetic: the common `maxBy` of `_Collections.kt` is `maxByOrThrow`.
fn renamed_visible_signatures(
    facades: &[crate::classpath::Facade],
) -> std::collections::HashSet<(String, bool, usize)> {
    let mut signatures = std::collections::HashSet::new();
    for facade in facades {
        for function in &facade.members.functions {
            let Some(jvm_name) = function.jvm.as_ref().and_then(|jvm| jvm.name.as_deref()) else {
                continue;
            };
            // An inline class's mangled name (`toTypedArray-GBYM_sE`) is not a `@JvmName`.
            let mangled = jvm_name.starts_with(&format!("{}-", function.name));
            if jvm_name != function.name
                && !mangled
                && facade
                    .methods
                    .iter()
                    .any(|(n, _, synthetic)| n == jvm_name && !synthetic)
            {
                signatures.insert((
                    function.name.clone(),
                    function.receiver.is_some(),
                    function.value_parameters.len(),
                ));
            }
        }
    }
    signatures
}

/// Whether a library function of a facade is hidden: its JVM method is synthetic, and a visible
/// function of the same name and signature is renamed by `@JvmName` (kotlinc does not resolve the
/// `hiddenSince` overload of `maxBy` next to `maxByOrThrow`). `@InlineOnly` functions are synthetic
/// too, and stay visible (`filterIsInstance`).
fn facade_function_hidden(
    facade: &crate::classpath::Facade,
    function: &MFunction,
    renamed: &std::collections::HashSet<(String, bool, usize)>,
) -> bool {
    let name = function
        .jvm
        .as_ref()
        .and_then(|jvm| jvm.name.as_deref())
        .unwrap_or(&function.name);
    let key = (
        function.name.clone(),
        function.receiver.is_some(),
        function.value_parameters.len(),
    );
    if !renamed.contains(&key) {
        return false;
    }
    let same_name: Vec<_> = facade
        .methods
        .iter()
        .filter(|(n, _, _)| n == name)
        .collect();
    !same_name.is_empty() && same_name.iter().all(|(_, _, synthetic)| *synthetic)
}
