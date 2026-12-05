//! Finding callables by name: members of a type (inherited ones included, with the type's
//! arguments substituted), Java statics and synthetic properties, and the callables of the
//! importing scopes of a file.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::names::ClassId;
use crate::session::{Session, substitute};
use crate::symbols::{ClassKind, ClassSymbol, FunctionSymbol, Origin, Owner, PropertySymbol};
use crate::types::{Type, TypeArg, TypeParamId, Variance};

/// A member found in a type: the symbol, and the substitution of the class that declares it as
/// seen from the type (`List<String>` sees `E` of `Collection` as `String`).
#[derive(Clone)]
pub struct Member<T> {
    pub symbol: Rc<T>,
    pub substitution: HashMap<TypeParamId, TypeArg>,
}

/// The kinds of importing scopes of a file, from lowest priority to highest
/// (`computeImportingScopes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    DefaultStar,
    ExplicitStar,
    DefaultSimple,
    Package,
    ExplicitSimple,
}

pub const IMPORT_KINDS: [ImportKind; 5] = [
    ImportKind::DefaultStar,
    ImportKind::ExplicitStar,
    ImportKind::DefaultSimple,
    ImportKind::Package,
    ImportKind::ExplicitSimple,
];

/// The packages imported with `*` by default, with callables (`java.lang` has none).
pub const DEFAULT_STAR_PACKAGES: &[&str] = &[
    "kotlin",
    "kotlin.annotation",
    "kotlin.collections",
    "kotlin.ranges",
    "kotlin.sequences",
    "kotlin.text",
    "kotlin.io",
    "kotlin.comparisons",
    "kotlin.jvm",
];

/// A substitution of type parameters by type arguments.
pub type Substitution = HashMap<TypeParamId, TypeArg>;

/// A Java getter and its setter, if any.
pub type JavaAccessor<'a> = (
    Member<FunctionSymbol<'a>>,
    Option<Member<FunctionSymbol<'a>>>,
);

/// Whether a class is a Java class that Kotlin maps to a built-in class (`java.lang.String`).
fn is_mapped_java(class: &crate::symbols::ClassSymbol<'_>) -> bool {
    class.origin == Origin::Java && crate::types::java_to_kotlin(&class.jvm_name).is_some()
}

/// Whether a member of a mapped Java class can be called on the Kotlin class (JvmMappedScope).
fn mapped_visible(
    class: &crate::symbols::ClassSymbol<'_>,
    function: &FunctionSymbol<'_>,
    mutable: bool,
) -> bool {
    let descriptor = function.jvm_descriptor.as_deref().unwrap_or_default();
    super::mapped::is_visible(&class.jvm_name, &function.name, descriptor, mutable)
}

/// Whether a hierarchy is that of a mutable Kotlin collection (`MutableList`, ...).
fn is_mutable_collection(classes: &[(ClassId, Substitution)]) -> bool {
    classes
        .iter()
        .any(|(id, _)| id.package == "kotlin.collections" && id.relative.starts_with("Mutable"))
}

/// The classes of a type and its supertypes, nearest first, each with its substitution.
pub fn hierarchy(session: &Session<'_>, ty: &Type) -> Result<Vec<(ClassId, Substitution)>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    let start = match ty {
        Type::Flexible(lower, _) => lower.as_ref().clone(),
        other => other.clone(),
    };
    queue.push_back(start.with_nullable(false));
    while let Some(current) = queue.pop_front() {
        match &current {
            Type::Class { id, args, .. } => {
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Some(class) = session.class(id)? else {
                    continue;
                };
                let map: HashMap<TypeParamId, TypeArg> = class
                    .type_params
                    .iter()
                    .copied()
                    .zip(args.iter().cloned())
                    .collect();
                for supertype in &class.supertypes {
                    queue.push_back(substitute(supertype, &map));
                }
                out.push((id.clone(), map));
                // A Kotlin class mapped to a Java class also shows the Java class's members
                // (JvmMappedScope): `Throwable.getLocalizedMessage()`, `String.codePoints()`.
                if let Some(java) = crate::types::kotlin_to_java(id) {
                    let java_id = crate::session::class_id_of_internal_name(java);
                    queue.push_back(Type::class(java_id, args.clone()));
                }
            }
            Type::Param { id, .. } => {
                for bound in session.type_param(*id).bounds.clone() {
                    queue.push_back(bound.with_nullable(false));
                }
            }
            Type::Flexible(lower, _) => queue.push_back(lower.as_ref().clone()),
            Type::Error => {}
        }
    }
    if !seen.contains(&crate::types::kotlin("Any")) {
        out.push((crate::types::kotlin("Any"), HashMap::new()));
    }
    Ok(out)
}

/// The member functions named `name` of a type: the nearest declaration of each signature (an
/// override hides what it overrides). Static Java methods are left out.
/// The declarations of the supertypes that a member function of a class overrides, by the same
/// signature. A bridge of the class answers to the erasure of each one that differs.
pub fn overridden_functions<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
    function: &FunctionSymbol<'a>,
) -> Result<Vec<Rc<FunctionSymbol<'a>>>, String> {
    let ty = Type::class(
        class.id.clone(),
        class
            .type_params
            .iter()
            .map(|id| TypeArg::Type(Variance::Invariant, Type::param(*id)))
            .collect(),
    );
    let key = signature_key(session, function, &HashMap::new());
    let mut out: Vec<Rc<FunctionSymbol<'a>>> = Vec::new();
    for (id, map) in hierarchy(session, &ty)?.into_iter().skip(1) {
        let Some(owner) = session.class(&id)? else {
            continue;
        };
        for candidate in owner
            .functions
            .iter()
            .filter(|f| f.name == function.name && !f.flags.is_static)
        {
            if signature_key(session, candidate, &map) == key
                && !out.iter().any(|known| Rc::ptr_eq(known, candidate))
            {
                out.push(Rc::clone(candidate));
            }
        }
    }
    Ok(out)
}

/// The supertype properties overridden by `property` (same name, no extension receiver).
pub fn overridden_properties<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
    property: &PropertySymbol<'a>,
) -> Result<Vec<Rc<PropertySymbol<'a>>>, String> {
    if property.receiver.is_some() {
        return Ok(Vec::new());
    }
    let ty = Type::class(
        class.id.clone(),
        class
            .type_params
            .iter()
            .map(|id| TypeArg::Type(Variance::Invariant, Type::param(*id)))
            .collect(),
    );
    let mut out: Vec<Rc<PropertySymbol<'a>>> = Vec::new();
    for (id, _) in hierarchy(session, &ty)?.into_iter().skip(1) {
        let Some(owner) = session.class(&id)? else {
            continue;
        };
        for candidate in owner
            .properties
            .iter()
            .filter(|p| p.name == property.name && !p.is_static && p.receiver.is_none())
        {
            if !out.iter().any(|known| Rc::ptr_eq(known, candidate)) {
                out.push(Rc::clone(candidate));
            }
        }
    }
    Ok(out)
}

pub fn member_functions<'a>(
    session: &Session<'a>,
    ty: &Type,
    name: &str,
) -> Result<Vec<Member<FunctionSymbol<'a>>>, String> {
    let mut found: Vec<Member<FunctionSymbol<'a>>> = Vec::new();
    let mut signatures: HashMap<String, usize> = HashMap::new();
    let classes = hierarchy(session, ty)?;
    let mutable = is_mutable_collection(&classes);
    for (id, map) in classes {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        let mapped = is_mapped_java(&class);
        // Functions declared in the same class are overloads, never overrides of each other; only
        // record their keys into `signatures` after scanning the class so superclass methods with
        // the same erased signature are hidden while same-class overloads are kept.
        let mut class_keys: Vec<(String, usize)> = Vec::new();
        for function in class
            .functions
            .iter()
            .filter(|f| f.name == name && !f.flags.is_static)
            .filter(|f| !mapped || mapped_visible(&class, f, mutable))
        {
            let key = signature_key(session, function, &map);
            match signatures.get(&key) {
                None => {
                    let index = found.len();
                    class_keys.push((key, index));
                    found.push(Member {
                        symbol: Rc::clone(function),
                        substitution: map.clone(),
                    });
                }
                Some(&index) => {
                    // An override inherits the default values of what it overrides.
                    let nearest = &found[index].symbol;
                    let inherits = nearest
                        .params
                        .iter()
                        .zip(&function.params)
                        .any(|(mine, theirs)| !mine.has_default && theirs.has_default);
                    if inherits {
                        let mut params = nearest.params.clone();
                        for (mine, theirs) in params.iter_mut().zip(&function.params) {
                            mine.has_default |= theirs.has_default;
                        }
                        let mut flags = nearest.flags.clone();
                        flags.default_return_type = Some(function.return_type.clone());
                        found[index].symbol = Rc::new(FunctionSymbol {
                            contract: Rc::clone(&nearest.contract),
                            name: nearest.name.clone(),
                            // The defaults are those of the declaration they come from, whose
                            // `$default` method is called.
                            owner: function.owner.clone(),
                            type_params: nearest.type_params.clone(),
                            receiver: nearest.receiver.clone(),
                            params,
                            return_type: nearest.return_type.clone(),
                            visibility: nearest.visibility,
                            modality: nearest.modality,
                            flags,
                            jvm_name: nearest.jvm_name.clone(),
                            jvm_descriptor: nearest.jvm_descriptor.clone(),
                            origin: nearest.origin,
                            declaration: nearest.declaration,
                        });
                    }
                }
            }
        }
        for (key, index) in class_keys {
            signatures.entry(key).or_insert(index);
        }
    }
    Ok(found)
}

/// The member properties named `name` of a type, the nearest first; Java getters (`getName`,
/// `isName`) count as properties of Java classes.
pub fn member_properties<'a>(
    session: &Session<'a>,
    ty: &Type,
    name: &str,
) -> Result<Vec<Member<PropertySymbol<'a>>>, String> {
    let mut found = Vec::new();
    for (id, map) in hierarchy(session, ty)? {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        // A Java field that this code cannot reach (private, or protected with an accessor) is not
        // the property: the accessor is.
        let accessor = if class
            .properties
            .iter()
            .any(|p| p.name == name && p.java_field)
        {
            java_accessor(session, ty, name)?.is_some()
        } else {
            false
        };
        if let Some(property) = class.properties.iter().find(|p| {
            p.name == name
                && !p.is_static
                && !(p.java_field
                    && (p.visibility == crate::symbols::Visibility::Private
                        || (accessor && p.visibility == crate::symbols::Visibility::Protected)))
        }) {
            found.push(Member {
                symbol: Rc::clone(property),
                substitution: map.clone(),
            });
            break;
        }
    }
    Ok(found)
}

/// A Java getter that Kotlin sees as the property `name`: `getName()` or `isName()` (for
/// `Boolean`), with its setter `setName(value)` if there is one.
pub fn java_accessor<'a>(
    session: &Session<'a>,
    ty: &Type,
    name: &str,
) -> Result<Option<JavaAccessor<'a>>, String> {
    let capitalized = capitalize(name);
    let getter_names = [format!("get{capitalized}"), format!("is{capitalized}")];
    let classes = hierarchy(session, ty)?;
    let mutable = is_mutable_collection(&classes);
    for (id, map) in classes {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        if class.origin != Origin::Java {
            continue;
        }
        let mapped = is_mapped_java(&class);
        let getter = class.functions.iter().find(|f| {
            (!mapped || mapped_visible(&class, f, mutable))
                && !f.flags.is_static
                && f.params.is_empty()
                && f.type_params.is_empty()
                && ((f.name == getter_names[0]
                    && !f.return_type.is_class(&crate::types::kotlin("Unit")))
                    || (f.name == getter_names[1]
                        && is_boolean(&f.return_type)
                        && name.starts_with("is")))
        });
        let getter = getter.or_else(|| {
            // `isX` getters keep their name as the property: `isEmpty` for `isEmpty()`.
            class.functions.iter().find(|f| {
                !f.flags.is_static
                    && f.params.is_empty()
                    && f.name == name
                    && name.starts_with("is")
                    && is_boolean(&f.return_type)
            })
        });
        if let Some(getter) = getter {
            let setter = class
                .functions
                .iter()
                .find(|f| {
                    !f.flags.is_static
                        && f.params.len() == 1
                        && f.name == format!("set{capitalized}")
                })
                .map(|setter| Member {
                    symbol: Rc::clone(setter),
                    substitution: map.clone(),
                });
            return Ok(Some((
                Member {
                    symbol: Rc::clone(getter),
                    substitution: map,
                },
                setter,
            )));
        }
    }
    Ok(None)
}

fn is_boolean(ty: &Type) -> bool {
    ty.is_class(&crate::types::kotlin("Boolean"))
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The static members of a class: Java static methods and fields.
pub fn static_functions<'a>(
    session: &Session<'a>,
    class: &ClassId,
    name: &str,
) -> Result<Vec<Rc<FunctionSymbol<'a>>>, String> {
    let mut out = Vec::new();
    let mut current = Some(class.clone());
    // Java statics are inherited from Java superclasses.
    let mut guard = 0;
    while let Some(id) = current.take() {
        guard += 1;
        if guard > 32 {
            break;
        }
        let Some(symbol) = session.class(&id)? else {
            break;
        };
        out.extend(
            symbol
                .functions
                .iter()
                .filter(|f| f.name == name && f.flags.is_static)
                .cloned(),
        );
        if symbol.origin == Origin::Java {
            current = symbol
                .supertypes
                .iter()
                .filter_map(|s| s.class_id().cloned())
                .find(|s| s.package != "kotlin");
        }
    }
    Ok(out)
}

pub fn static_properties<'a>(
    session: &Session<'a>,
    class: &ClassId,
    name: &str,
) -> Result<Vec<Rc<PropertySymbol<'a>>>, String> {
    let mut out = Vec::new();
    let mut current = Some(class.clone());
    let mut guard = 0;
    while let Some(id) = current.take() {
        guard += 1;
        if guard > 32 {
            break;
        }
        let Some(symbol) = session.class(&id)? else {
            break;
        };
        out.extend(
            symbol
                .properties
                .iter()
                .filter(|p| p.name == name && p.is_static)
                .cloned(),
        );
        if symbol.origin == Origin::Java {
            current = symbol
                .supertypes
                .iter()
                .filter_map(|s| s.class_id().cloned())
                .find(|s| s.package != "kotlin");
        }
    }
    Ok(out)
}

/// A key for override matching: the name and the erased parameter types after substitution.
fn signature_key(
    session: &Session<'_>,
    function: &FunctionSymbol<'_>,
    map: &HashMap<TypeParamId, TypeArg>,
) -> String {
    let mut key = function.name.clone();
    for param in &function.params {
        key.push('|');
        key.push_str(&erased_name_in(session, &substitute(&param.ty, map), map));
    }
    if let Some(receiver) = &function.receiver {
        key.push('^');
        key.push_str(&erased_name_in(session, &substitute(receiver, map), map));
    }
    key
}

/// The erasure of a type under a supertype's substitution: a function's own type parameter
/// erases to its bound substituted too (`<R : OUT>` of `Injector<Msg, ..>` is `Msg`).
fn erased_name_in(session: &Session<'_>, ty: &Type, map: &HashMap<TypeParamId, TypeArg>) -> String {
    match ty {
        Type::Param { id, .. } if !map.is_empty() => match session.type_param(*id).bounds.first() {
            Some(bound) => {
                let substituted = substitute(bound, map);
                if &substituted == ty {
                    erased_name(session, ty)
                } else {
                    erased_name_in(session, &substituted, map)
                }
            }
            None => "java/lang/Object".to_owned(),
        },
        _ => erased_name(session, ty),
    }
}

fn erased_name(session: &Session<'_>, ty: &Type) -> String {
    match ty {
        Type::Class { id, .. } => match crate::types::kotlin_to_java(id) {
            Some(java) => java.to_owned(),
            None => id.fq_name(),
        },
        Type::Flexible(lower, _) => erased_name(session, lower),
        Type::Param { id, .. } => {
            let bound = session.type_param(*id).bounds.first().cloned();
            match bound {
                Some(bound) => erased_name(session, &bound),
                None => "java/lang/Object".to_owned(),
            }
        }
        Type::Error => "?".to_owned(),
    }
}

/// The functions and properties named `name` that an importing scope of a file provides.
pub struct ScopeCallables<'a> {
    pub functions: Vec<Rc<FunctionSymbol<'a>>>,
    pub properties: Vec<Rc<PropertySymbol<'a>>>,
}

pub fn importing_scope_callables<'a>(
    session: &Session<'a>,
    file: usize,
    kind: ImportKind,
    name: &str,
) -> Result<ScopeCallables<'a>, String> {
    let mut functions = Vec::new();
    let mut properties = Vec::new();
    let source = &session.module.files[file];
    let mut add_package = |package: &str, member: &str| -> Result<(), String> {
        let scope = session.package(package)?;
        if let Some(found) = scope.functions.get(member) {
            functions.extend(found.iter().cloned());
        }
        if let Some(found) = scope.properties.get(member) {
            properties.extend(found.iter().cloned());
        }
        Ok(())
    };
    match kind {
        ImportKind::DefaultStar => {
            for package in DEFAULT_STAR_PACKAGES {
                add_package(package, name)?;
            }
        }
        ImportKind::ExplicitStar => {
            for import in source.file.imports.iter().filter(|i| i.star) {
                add_package(&import.path.join("."), name)?;
            }
        }
        ImportKind::DefaultSimple => {}
        ImportKind::Package => add_package(&source.package(), name)?,
        ImportKind::ExplicitSimple => {
            for import in source.file.imports.iter().filter(|i| !i.star) {
                let visible = import
                    .alias
                    .as_deref()
                    .unwrap_or_else(|| import.path.last().map(String::as_str).unwrap_or_default());
                if visible != name {
                    continue;
                }
                let (member, prefix) = import.path.split_last().expect("an import has a name");
                add_package(&prefix.join("."), member)?;
            }
        }
    }
    let _ = ClassKind::Class;
    let _ = Owner::Local(0);
    Ok(ScopeCallables {
        functions,
        properties,
    })
}

/// The members of an object that an explicit import names (`import a.B.Companion.member`).
pub fn imported_object_members<'a>(
    session: &Session<'a>,
    file: usize,
    name: &str,
) -> Result<Vec<(ClassId, ScopeCallables<'a>)>, String> {
    let source = &session.module.files[file];
    let mut out = Vec::new();
    for import in source.file.imports.iter().filter(|i| !i.star) {
        let visible = import
            .alias
            .as_deref()
            .unwrap_or_else(|| import.path.last().map(String::as_str).unwrap_or_default());
        if visible != name {
            continue;
        }
        let (member, prefix) = import.path.split_last().expect("an import has a name");
        let parts: Vec<kt_parse::ast::TypePart> = prefix
            .iter()
            .map(|p| kt_parse::ast::TypePart {
                name: p.clone(),
                arguments: Vec::new(),
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        if let Some(crate::resolve::Classifier::Class(id)) =
            session.resolver.classifier_in(&parts, file, &[], &[])?
        {
            let Some(class) = session.class(&id)? else {
                continue;
            };
            let functions = class
                .functions
                .iter()
                .filter(|f| &f.name == member)
                .cloned()
                .collect();
            let properties = class
                .properties
                .iter()
                .filter(|p| &p.name == member)
                .cloned()
                .collect();
            out.push((
                id,
                ScopeCallables {
                    functions,
                    properties,
                },
            ));
        }
    }
    Ok(out)
}

/// The members that a class delegation (`: I by d`) forwards to its delegate: the functions of the
/// interface and of its superinterfaces, the nearest declaration of each name, except the members of
/// `Any` (`equals`, `hashCode`, `toString` are not delegated).
pub fn delegable_members<'a>(
    session: &Session<'a>,
    ty: &Type,
) -> Result<Vec<Rc<FunctionSymbol<'a>>>, String> {
    let mut names: Vec<String> = Vec::new();
    for (id, _) in hierarchy(session, ty)? {
        if matches!(
            id.internal_name().as_str(),
            "kotlin/Any" | "java/lang/Object"
        ) {
            continue;
        }
        let Some(class) = session.class(&id)? else {
            continue;
        };
        for function in &class.functions {
            let any_member = matches!(
                (function.name.as_str(), function.params.len()),
                ("equals", 1) | ("hashCode", 0) | ("toString", 0)
            );
            if function.flags.is_static
                || function.visibility == crate::symbols::Visibility::Private
                || any_member
                || names.contains(&function.name)
            {
                continue;
            }
            names.push(function.name.clone());
        }
    }
    let mut out: Vec<Rc<FunctionSymbol<'a>>> = Vec::new();
    for name in names {
        for member in member_functions(session, ty, &name)? {
            if !out.iter().any(|known| Rc::ptr_eq(known, &member.symbol)) {
                out.push(member.symbol);
            }
        }
    }
    Ok(out)
}
