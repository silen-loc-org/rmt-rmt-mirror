//! Finding callables by name: members of a type (inherited ones included, with the type's
//! arguments substituted), Java statics and synthetic properties, and the callables of the
//! importing scopes of a file.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::names::ClassId;
use crate::session::{Session, substitute};
use crate::symbols::{
    ClassKind, ClassSymbol, FunctionSymbol, Modality, Origin, Owner, PropertySymbol,
};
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

/// A member's name and erased parameter types, the key that a Java member and the Kotlin stub of the
/// same JVM signature share.
fn erased_members(session: &Session<'_>, function: &FunctionSymbol<'_>) -> (String, String) {
    let params: Vec<String> = function
        .params
        .iter()
        .map(|param| erased_name(session, &param.ty))
        .collect();
    (function.name.clone(), params.join(","))
}

/// The members (name and erased parameter types) that a Java class in the hierarchy inherits from a mapped
/// Java collection and that the Kotlin view hides: a Java subclass of `ArrayList` sees
/// `List.remove(int)` hidden (`removeAt` is its index form), while `remove(Object)` stays, because
/// `MutableCollection.remove(element)` declares the same JVM signature.
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/JvmMappedScope.kt:processFunctionsByName
// (the mapped Java members of a supertype are hidden from a Java class that inherits them);
// derived from kotlinc output for `ArrayList<Int>().remove(3)` (`remove(Object)Z`, `removeAt(I)`).
fn hidden_from_java_subclasses(
    session: &Session<'_>,
    classes: &[(ClassId, Substitution)],
    mutable: bool,
) -> Result<HashSet<(String, String)>, String> {
    let mut hidden = HashSet::new();
    let mut kotlin_declared = HashSet::new();
    for (id, _) in classes {
        let Some(class) = session.class(id)? else {
            continue;
        };
        let collection = crate::types::java_to_kotlin(&class.jvm_name)
            .is_some_and(|(read_only, _)| read_only.package == "kotlin.collections");
        if class.origin == Origin::Java && collection && is_mapped_java(&class) {
            for function in class.functions.iter().filter(|f| !f.flags.is_static) {
                if !mapped_visible(&class, function, mutable) {
                    hidden.insert(erased_members(session, function));
                }
            }
        } else if id.package.starts_with("kotlin.collections") {
            // Kotlin stubs carry no JVM descriptor, so a member is matched by its erased parameters.
            for function in &class.functions {
                kotlin_declared.insert(erased_members(session, function));
            }
        }
    }
    hidden.retain(|member| !kotlin_declared.contains(member));
    Ok(hidden)
}

/// The Java superinterfaces of the mapped Java classes of a hierarchy that are not mapped
/// themselves: `java.util.SequencedCollection` (JDK 21) is a superinterface of `java.util.List`, and
/// its `reversed()`, `getFirst()`, ... are not members of `kotlin.collections.List`. kotlinc's
/// `JvmMappedScope` takes only the members that the mapped Java class declares itself
/// (`isDeclaredInMappedJavaClass`); the others belong to their own class, which is not mapped.
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/JvmMappedScope.kt:processFunctionsByName
// (`isDeclaredInMappedJavaClass`, `javaMappedClassUseSiteScope`); derived from kotlinc output for
// `listOf(1).reversed()` (`CollectionsKt.reversed`) and `listOf(1).getFirst()` (unresolved).
fn outside_mapped_scope(
    session: &Session<'_>,
    classes: &[(ClassId, Substitution)],
) -> Result<HashSet<ClassId>, String> {
    let mut outside = HashSet::new();
    let mut pending: Vec<ClassId> = Vec::new();
    for (id, _) in classes {
        if let Some(class) = session.class(id)?
            && is_mapped_java(&class)
        {
            pending.push(id.clone());
        }
    }
    let mut seen: HashSet<ClassId> = pending.iter().cloned().collect();
    while let Some(id) = pending.pop() {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        for sup in class
            .supertypes
            .iter()
            .filter_map(|t| t.class_id().cloned())
        {
            if !seen.insert(sup.clone()) {
                continue;
            }
            if let Some(class) = session.class(&sup)?
                && class.origin == Origin::Java
                && class.kind == ClassKind::Interface
                && !is_mapped_java(&class)
            {
                outside.insert(sup.clone());
            }
            pending.push(sup);
        }
    }
    Ok(outside)
}

/// Whether a hierarchy is that of a mutable Kotlin collection (`MutableList`, ...).
fn is_mutable_collection(classes: &[(ClassId, Substitution)]) -> bool {
    classes
        .iter()
        .any(|(id, _)| id.package == "kotlin.collections" && id.relative.starts_with("Mutable"))
}

/// The classes of a type and its supertypes, nearest first, each with its substitution.
pub fn hierarchy(session: &Session<'_>, ty: &Type) -> Result<Vec<(ClassId, Substitution)>, String> {
    hierarchy_of(session, ty, true)
}

/// `hierarchy` as Kotlin declares it: the Java classes that a Kotlin class maps to or lists as a
/// supertype (`java/util/ListIterator` of `kotlin/collections/ListIterator`) are listed but not
/// walked, so the mutable Kotlin class that a Java supertype maps to (`MutableIterator`) is not a
/// supertype of a read-only class (kotlinc: `ListIterator` is not a `MutableIterator`).
pub fn kotlin_hierarchy(
    session: &Session<'_>,
    ty: &Type,
) -> Result<Vec<(ClassId, Substitution)>, String> {
    hierarchy_of(session, ty, false)
}

fn hierarchy_of(
    session: &Session<'_>,
    ty: &Type,
    java_view: bool,
) -> Result<Vec<(ClassId, Substitution)>, String> {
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
                let mut map: HashMap<TypeParamId, TypeArg> = class
                    .type_params
                    .iter()
                    .copied()
                    .zip(args.iter().cloned())
                    .collect();
                // An inner class's supertypes and members mention the outer class's type parameters: they
                // take the outer type arguments of the type (`Bst<Int>.Cursor`, `Iterator<T>` is `Iterator<Int>`).
                if class.is_inner
                    && !current.outer_args().is_empty()
                    && let Some((outer_relative, _)) = id.relative.rsplit_once('.')
                    && let Some(outer) =
                        session.class(&ClassId::new(id.package.clone(), outer_relative))?
                {
                    map.extend(
                        outer
                            .type_params
                            .iter()
                            .copied()
                            .zip(current.outer_args().iter().cloned()),
                    );
                }
                let java_class = id.internal_name().starts_with("java/");
                if java_view || !java_class {
                    for supertype in &class.supertypes {
                        queue.push_back(substitute(supertype, &map));
                    }
                }
                out.push((id.clone(), map));
                // A Kotlin class mapped to a Java class also shows the Java class's members
                // (JvmMappedScope): `Throwable.getLocalizedMessage()`, `String.codePoints()`.
                if let Some(java) = crate::types::kotlin_to_java(id).filter(|_| java_view) {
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

/// The JDK 21 `SequencedCollection` members that a Java collection class declares itself
/// (`LinkedList.getFirst()`). Kotlin's `JvmMappedScope` hides the `List` copies from Kotlin
/// receivers, but a Java class's own declaration stays visible: kotlinc calls
/// `LinkedList.getFirst()` as `Integer` with no check.
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/JvmMappedScope.kt:processFunctionsByName
// (`isDeclaredInMappedJavaClass`); derived from kotlinc output for `LinkedList<Int>().getFirst()`
// (`Integer` result, `checkcast Integer`).
const SEQUENCED_MEMBERS: &[&str] = &["getFirst", "getLast"];

pub fn member_functions<'a>(
    session: &Session<'a>,
    ty: &Type,
    name: &str,
) -> Result<Vec<Member<FunctionSymbol<'a>>>, String> {
    let mut found: Vec<Member<FunctionSymbol<'a>>> = Vec::new();
    let mut signatures: HashMap<String, usize> = HashMap::new();
    let classes = hierarchy(session, ty)?;
    let mutable = is_mutable_collection(&classes);
    let outside_scope = outside_mapped_scope(session, &classes)?;
    let hidden = hidden_from_java_subclasses(session, &classes, mutable)?;
    for (index, (id, map)) in classes.into_iter().enumerate() {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        let mapped = is_mapped_java(&class);
        // `java.lang.String` written as a type (`java.lang.String("abc").getBytes()`) is a Java class to
        // kotlinc: its Java members are visible, except `length()` and `charAt(I)` (the Kotlin `length`
        // property and `get` operator replace them; not in `JvmBuiltInsSignatures`) and `isEmpty()`
        // (kotlinc calls the inline `CharSequence.isEmpty` extension, probe `k2`). The mapped filter
        // (`mapped_visible`) is for the `kotlin.String` view. Derived from kotlinc output, probe `k`
        // (`getBytes()`, `getBytes(Charsets.UTF_8)`, `toUpperCase()`, `trim()`, `hashCode()`, `equals(..)`
        // accepted; `length()` and `charAt(0)` refused) and probe `k2` (bytes, see `s15h242b2`).
        let written_string =
            index == 0 && class.origin == Origin::Java && class.jvm_name == "java/lang/String";
        let outside = outside_scope.contains(&id);
        let java_subclass = class.origin == Origin::Java && !mapped;
        // Functions declared in the same class are overloads, never overrides of each other; only
        // record their keys into `signatures` after scanning the class so superclass methods with
        // the same erased signature are hidden while same-class overloads are kept.
        let mut class_keys: Vec<(String, usize)> = Vec::new();
        for function in class
            .functions
            .iter()
            .filter(|f| f.name == name && !f.flags.is_static)
            .filter(|_| !outside)
            .filter(|f| {
                if written_string {
                    let signature = format!(
                        "{}{}",
                        f.name,
                        f.jvm_descriptor.as_deref().unwrap_or_default()
                    );
                    !matches!(
                        signature.as_str(),
                        "length()I" | "charAt(I)C" | "isEmpty()Z"
                    )
                } else {
                    !mapped || mapped_visible(&class, f, mutable)
                }
            })
            .filter(|f| {
                !java_subclass
                    || SEQUENCED_MEMBERS.contains(&name)
                    || !hidden.contains(&erased_members(session, f))
            })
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
                        flags.body_owner = Some(
                            nearest
                                .flags
                                .body_owner
                                .clone()
                                .unwrap_or_else(|| nearest.owner.clone()),
                        );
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

/// The type of a built-in collection property (`Map.keys`) read on a Java class that overrides its
/// getter (`keySet()`) with a narrower return type: the property is the synthetic one of the Java
/// override, typed as the Java method returns (`ConcurrentHashMap.keys` is a `KeySetView`).
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/scopes/JavaClassUseSiteMemberScope.kt:findGetterOverride
// Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/java/scopes/JavaClassUseSiteMemberScope.kt:syntheticPropertyFromOverride
pub fn java_override_of_builtin_property<'a>(
    session: &Session<'a>,
    ty: &Type,
    property: &PropertySymbol<'a>,
) -> Result<Option<Type>, String> {
    let Owner::Class(owner) = &property.owner else {
        return Ok(None);
    };
    if owner.package != "kotlin.collections"
        || !matches!(owner.relative.as_str(), "Map" | "MutableMap")
    {
        return Ok(None);
    }
    let getter = match property.name.as_str() {
        "keys" => "keySet",
        "values" => "values",
        "entries" => "entrySet",
        _ => return Ok(None),
    };
    for (id, map) in hierarchy(session, ty)? {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        if class.origin != Origin::Java || is_mapped_java(&class) {
            continue;
        }
        let Some(function) = class
            .functions
            .iter()
            .find(|f| f.name == getter && f.params.is_empty() && !f.flags.is_static)
        else {
            continue;
        };
        let returned = substitute(&function.return_type, &map);
        let class_of = |ty: &Type| match ty {
            Type::Flexible(lower, _) => match lower.as_ref() {
                Type::Class { id, .. } => Some(id.clone()),
                _ => None,
            },
            Type::Class { id, .. } => Some(id.clone()),
            _ => None,
        };
        // The return type of the mapped Java method itself (`java.util.Set`) is the property's.
        return Ok(class_of(&returned)
            .filter(|id| id.package != "kotlin.collections")
            .map(|_| returned));
    }
    Ok(None)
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
    let outside_scope = outside_mapped_scope(session, &classes)?;
    for (id, map) in classes {
        let Some(class) = session.class(&id)? else {
            continue;
        };
        if class.origin != Origin::Java {
            continue;
        }
        let mapped = is_mapped_java(&class);
        let outside = outside_scope.contains(&id);
        let getter = class.functions.iter().find(|f| {
            !outside
                && (!mapped || mapped_visible(&class, f, mutable))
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
                let (member, prefix) = import
                    .path
                    .split_last()
                    .expect("the parser starts every import path with a name (parser.rs `import`)");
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
        let (member, prefix) = import
            .path
            .split_last()
            .expect("the parser starts every import path with a name (parser.rs `import`)");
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

/// A member that a class delegation (`: I by d`) forwards to its delegate.
#[derive(Clone)]
pub enum DelegatedMember<'a> {
    /// A function, with the supertype functions it overrides (a bridge answers to the erasure of
    /// each one that erases differently, `Message header(String, String)` of `Req header(..)`).
    /// The substitution is that of the declaring interface as the delegated type sees it
    /// (`T` of `Box<T>` is `String` in `: Box<String> by inner`).
    Function {
        symbol: Rc<FunctionSymbol<'a>>,
        overridden: Vec<Rc<FunctionSymbol<'a>>>,
        substitution: Substitution,
    },
    /// A property: its getter (and a `var`'s setter) forward to the delegate's.
    Property {
        symbol: Rc<PropertySymbol<'a>>,
        substitution: Substitution,
    },
}

impl<'a> DelegatedMember<'a> {
    pub fn name(&self) -> &str {
        match self {
            DelegatedMember::Function { symbol, .. } => &symbol.name,
            DelegatedMember::Property { symbol, .. } => &symbol.name,
        }
    }
}

/// An instance member of a class as kotlinc's IR lists it, with the substitution of its declaring
/// class as seen from the class whose list it is in.
#[derive(Clone)]
enum IrMember<'a> {
    Function(Rc<FunctionSymbol<'a>>),
    Property(Rc<PropertySymbol<'a>>),
}

impl IrMember<'_> {
    fn name(&self) -> &str {
        match self {
            IrMember::Function(function) => &function.name,
            IrMember::Property(property) => &property.name,
        }
    }

    /// The override-matching key: a function's name and erased parameters, a property's name (and
    /// erased receiver), kept apart (`headers` the property and `headers(..)` the function).
    fn key(&self, session: &Session<'_>, map: &Substitution) -> String {
        match self {
            IrMember::Function(function) => format!("f:{}", signature_key(session, function, map)),
            IrMember::Property(property) => match &property.receiver {
                Some(receiver) => format!(
                    "p:{}^{}",
                    property.name,
                    erased_name_in(session, &substitute(receiver, map), map)
                ),
                None => format!("p:{}", property.name),
            },
        }
    }
}

/// The instance members of a class in the order of kotlinc's IR declarations: the class's own
/// members in declaration order, then the fake overrides of the members of its supertypes that it
/// does not override, grouped by name in the order the names first appear in the supertypes'
/// lists (each group in list order, one per signature).
// Kotlin: compiler/ir/ir.tree/src/org/jetbrains/kotlin/ir/overrides/IrFakeOverrideBuilder.kt:buildFakeOverridesForClassImpl
// (`allFromSuper.groupBy { it.override.name }`, `generateOverridesInFunctionGroup`: the fake
// overrides of a group are appended to `current.declarations`). The order of a library class's
// own members (functions, then properties) is not derived from kotlinc yet.
fn ir_members<'a>(
    session: &Session<'a>,
    ty: &Type,
    depth: usize,
) -> Result<Vec<(IrMember<'a>, Substitution)>, String> {
    let Type::Class { id, args, .. } = ty else {
        return Ok(Vec::new());
    };
    if depth > 32
        || matches!(
            id.internal_name().as_str(),
            "kotlin/Any" | "java/lang/Object"
        )
    {
        return Ok(Vec::new());
    }
    let Some(class) = session.class(id)? else {
        return Ok(Vec::new());
    };
    let map: Substitution = class
        .type_params
        .iter()
        .copied()
        .zip(args.iter().cloned())
        .collect();
    let visible =
        |visibility: crate::symbols::Visibility| visibility != crate::symbols::Visibility::Private;
    let mut own: Vec<(u32, IrMember<'a>)> = Vec::new();
    for function in class
        .functions
        .iter()
        .filter(|f| !f.flags.is_static && visible(f.visibility))
    {
        let line = function.declaration.map_or(0, |d| d.line);
        own.push((line, IrMember::Function(Rc::clone(function))));
    }
    for property in class
        .properties
        .iter()
        .filter(|p| !p.is_static && !p.java_field && visible(p.visibility))
    {
        let line = property
            .declaration
            .map(|d| d.line)
            .or(property.constructor_parameter.map(|p| p.line))
            .unwrap_or(0);
        own.push((line, IrMember::Property(Rc::clone(property))));
    }
    if matches!(class.origin, Origin::Source { .. }) {
        own.sort_by_key(|(line, _)| *line);
    }
    let own_keys: HashSet<String> = own
        .iter()
        .map(|(_, member)| member.key(session, &map))
        .collect();
    let mut from_super: Vec<(IrMember<'a>, Substitution)> = Vec::new();
    for supertype in &class.supertypes {
        from_super.extend(ir_members(
            session,
            &substitute(supertype, &map),
            depth + 1,
        )?);
    }
    let mut names: Vec<&str> = Vec::new();
    for (member, _) in &from_super {
        if !names.contains(&member.name()) {
            names.push(member.name());
        }
    }
    let mut overrides: Vec<(IrMember<'a>, Substitution)> = Vec::new();
    let mut keys: HashSet<String> = HashSet::new();
    for name in names {
        for (member, member_map) in from_super.iter().filter(|(m, _)| m.name() == name) {
            let key = member.key(session, member_map);
            if own_keys.contains(&key) || !keys.insert(key) {
                continue;
            }
            overrides.push((member.clone(), member_map.clone()));
        }
    }
    let mut out: Vec<(IrMember<'a>, Substitution)> = own
        .into_iter()
        .map(|(_, member)| (member, map.clone()))
        .collect();
    out.extend(overrides);
    Ok(out)
}

/// The members that a class delegation (`: I by d`) forwards to its delegate, in the order kotlinc
/// writes them: the interface's members as its IR lists them (`ir_members`), grouped by name in
/// the order the names first appear, except the members of `Any` (`equals`, `hashCode`,
/// `toString` are not delegated). The class's own declarations are left out by the back end.
// Kotlin: compiler/fir/entrypoint/src/org/jetbrains/kotlin/fir/backend/Fir2IrFakeOverrideStrategy.kt:convertFakeOverrideToDelegateIfNeeded
// (a fake override of the delegating class that overrides a member of the delegated interface
// becomes a delegated member, in fake-override order).
pub fn delegable_members<'a>(
    session: &Session<'a>,
    ty: &Type,
) -> Result<Vec<DelegatedMember<'a>>, String> {
    let members = ir_members(session, &ty.clone().with_nullable(false), 0)?;
    let mut names: Vec<&str> = Vec::new();
    for (member, _) in &members {
        if !names.contains(&member.name()) {
            names.push(member.name());
        }
    }
    let mut out = Vec::new();
    for name in names {
        for (member, substitution) in members.iter().filter(|(m, _)| m.name() == name) {
            match member {
                IrMember::Function(function) => {
                    let any_member = matches!(
                        (function.name.as_str(), function.params.len()),
                        ("equals", 1) | ("hashCode", 0) | ("toString", 0)
                    );
                    // A Java default method is not delegated, nor a non-abstract member of a built-in
                    // class (mapped to a Java default method, `@PlatformDependent`: `Map.getOrDefault`;
                    // the annotation is not read, all such built-in members are taken to have it).
                    // Kotlin: compiler/fir/fir-jvm/src/org/jetbrains/kotlin/fir/scopes/jvm/FirJvmDelegatedMembersFilter.kt:shouldNotGenerateDelegatedMember
                    let java_default = matches!(function.origin, Origin::Java | Origin::Builtin)
                        && function.modality != crate::symbols::Modality::Abstract;
                    if any_member || java_default {
                        continue;
                    }
                    let overridden = match &function.owner {
                        Owner::Class(owner) => match session.class(owner)? {
                            Some(owner) => overridden_functions(session, &owner, function)?,
                            None => Vec::new(),
                        },
                        _ => Vec::new(),
                    };
                    out.push(DelegatedMember::Function {
                        symbol: Rc::clone(function),
                        overridden,
                        substitution: substitution.clone(),
                    });
                }
                IrMember::Property(property) => {
                    out.push(DelegatedMember::Property {
                        symbol: Rc::clone(property),
                        substitution: substitution.clone(),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// A member of a mutable collection interface that a class implementing only the read-only one
/// gets as a stub throwing `UnsupportedOperationException`, with the substitution of its declaring
/// class as the class sees it (`K`, `V` of `MutableMap` and of `java.util.Map` are the arguments of
/// `Map<String, String>`).
#[derive(Clone)]
pub struct CollectionStub<'a> {
    pub symbol: Rc<FunctionSymbol<'a>>,
    pub substitution: Substitution,
}

/// The Java member of a Kotlin mutable collection function, with the Kotlin parameter names: the
/// stub takes the Java member's types (`putAll(Map<? extends K, ? extends V>)` in its `Signature`,
/// derived from kotlinc output).
fn java_typed_stub<'a>(
    java: &ClassSymbol<'a>,
    function: &Rc<FunctionSymbol<'a>>,
) -> Option<Rc<FunctionSymbol<'a>>> {
    let java_function = java.functions.iter().find(|f| {
        f.name == function.name && f.params.len() == function.params.len() && !f.flags.is_static
    })?;
    let mut params = java_function.params.clone();
    for (param, kotlin) in params.iter_mut().zip(&function.params) {
        param.name.clone_from(&kotlin.name);
    }
    Some(Rc::new(FunctionSymbol {
        name: java_function.name.clone(),
        owner: java_function.owner.clone(),
        type_params: java_function.type_params.clone(),
        receiver: None,
        params,
        return_type: java_function.return_type.clone(),
        visibility: java_function.visibility,
        modality: java_function.modality,
        flags: java_function.flags.clone(),
        jvm_name: java_function.jvm_name.clone(),
        jvm_descriptor: java_function.jvm_descriptor.clone(),
        origin: java_function.origin,
        declaration: java_function.declaration,
        contract: Rc::clone(&java_function.contract),
    }))
}

/// The stubs of an `Iterator` implementation without `MutableIterator`: `MutableIterator.remove()`,
/// typed by `java.util.Iterator.remove()`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
fn iterator_stubs<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
) -> Result<Vec<CollectionStub<'a>>, String> {
    let mutable_id =
        crate::session::class_id_of_internal_name("kotlin/collections/MutableIterator");
    let java_id = crate::session::class_id_of_internal_name("java/util/Iterator");
    let (Some(mutable_iterator), Some(java_iterator)) =
        (session.class(&mutable_id)?, session.class(&java_id)?)
    else {
        return Ok(Vec::new());
    };
    let java = java_iterator
        .type_params
        .iter()
        .copied()
        .zip(args.iter().cloned())
        .collect::<Substitution>();
    let mut out = Vec::new();
    for function in mutable_iterator
        .functions
        .iter()
        .filter(|f| f.name == "remove" && f.params.is_empty() && !f.flags.is_static)
    {
        if let Some(symbol) = java_typed_stub(&java_iterator, function) {
            out.push(CollectionStub {
                symbol,
                substitution: java.clone(),
            });
        }
    }
    Ok(out)
}

/// The stubs of a `ListIterator` implementation without `MutableListIterator`, after the
/// `MutableIterator` stub (`remove()`), in kotlinc's order: `set`, `add`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
fn list_iterator_stubs<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
) -> Result<Vec<CollectionStub<'a>>, String> {
    collection_member_stubs(
        session,
        args,
        "java/util/ListIterator",
        &["kotlin/collections/MutableListIterator"],
        &[("set", 1), ("add", 1)],
    )
}

/// Whether a parameter of a Java member is `int` (a `kotlin/Int` that is not nullable).
fn is_int_param(parameter: &crate::symbols::ValueParam) -> bool {
    matches!(&parameter.ty, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Int")
}

/// The Java member of a `MutableList` function: `removeAt(index)` is `remove(int)`, and
/// `remove(element)` is `remove(Object)`, the other overload of the same name.
fn java_list_stub<'a>(
    java: &ClassSymbol<'a>,
    function: &Rc<FunctionSymbol<'a>>,
) -> Option<Rc<FunctionSymbol<'a>>> {
    let at_index = function.name == "removeAt";
    // `listIterator(index)` is the `int` overload of `listIterator`, as `removeAt` is `remove(int)`.
    let int_param = at_index || function.name == "listIterator";
    let java_name = if at_index {
        "remove"
    } else {
        function.name.as_str()
    };
    let java_function = java.functions.iter().find(|f| {
        f.name == java_name
            && f.params.len() == function.params.len()
            && !f.flags.is_static
            && (f.params.len() != 1 || is_int_param(&f.params[0]) == int_param)
    })?;
    let mut params = java_function.params.clone();
    for (param, kotlin) in params.iter_mut().zip(&function.params) {
        param.name.clone_from(&kotlin.name);
    }
    Some(Rc::new(FunctionSymbol {
        name: function.name.clone(),
        owner: java_function.owner.clone(),
        type_params: java_function.type_params.clone(),
        receiver: None,
        params,
        return_type: java_function.return_type.clone(),
        visibility: java_function.visibility,
        modality: java_function.modality,
        flags: java_function.flags.clone(),
        jvm_name: java_function.jvm_name.clone(),
        jvm_descriptor: java_function.jvm_descriptor.clone(),
        origin: java_function.origin,
        declaration: java_function.declaration,
        contract: Rc::clone(&java_function.contract),
    }))
}

/// The stubs of a `List` implementation without `MutableList`, in kotlinc's order (taken from its
/// output): `add`, `add(index, element)`, `remove(element)`, `addAll` x2, `removeAll`, `retainAll`,
/// `clear`, `set`, `removeAt`, then the Java-only members of `MUTABLE_METHOD_SIGNATURES`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
fn list_stubs<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
) -> Result<Vec<CollectionStub<'a>>, String> {
    collection_member_stubs(
        session,
        args,
        "java/util/List",
        &[
            "kotlin/collections/MutableList",
            "kotlin/collections/MutableCollection",
        ],
        &[
            ("add", 1),
            ("add", 2),
            ("remove", 1),
            ("addAll", 1),
            ("addAll", 2),
            ("removeAll", 1),
            ("retainAll", 1),
            ("clear", 0),
            ("set", 2),
            ("removeAt", 1),
            ("listIterator", 0),
            ("listIterator", 1),
            ("subList", 2),
        ],
    )
}

/// The stubs of a `Set` implementation without `MutableSet`, in kotlinc's order (taken from its
/// output): `add`, `remove(element)`, `addAll`, `removeAll`, `retainAll`, `clear`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
fn set_stubs<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
) -> Result<Vec<CollectionStub<'a>>, String> {
    collection_member_stubs(
        session,
        args,
        "java/util/Set",
        &[
            "kotlin/collections/MutableSet",
            "kotlin/collections/MutableCollection",
        ],
        &[
            ("add", 1),
            ("remove", 1),
            ("addAll", 1),
            ("removeAll", 1),
            ("retainAll", 1),
            ("clear", 0),
        ],
    )
}

/// The stubs of a `Collection` implementation without `MutableCollection`, in kotlinc's order (taken
/// from its output): `add`, `remove(element)`, `addAll`, `removeAll`, `retainAll`, `clear`, then
/// `removeIf` (a Java-only member of `MUTABLE_METHOD_SIGNATURES`).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
fn collection_stubs_of<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
) -> Result<Vec<CollectionStub<'a>>, String> {
    collection_member_stubs(
        session,
        args,
        "java/util/Collection",
        &["kotlin/collections/MutableCollection"],
        &[
            ("add", 1),
            ("remove", 1),
            ("addAll", 1),
            ("removeAll", 1),
            ("retainAll", 1),
            ("clear", 0),
        ],
    )
}

/// The stubs of a read-only collection class without its mutable counterpart: the mutable Kotlin
/// functions of `members` (name, arity), searched in `mutable_ids` in order, typed by the Java
/// interface `java_name`; then the Java-only members of `MUTABLE_METHOD_SIGNATURES`; then
/// `toArray`, which is not a throwing stub (`CollectionToArray`).
fn collection_member_stubs<'a>(
    session: &Session<'a>,
    args: &[TypeArg],
    java_name: &str,
    mutable_ids: &[&str],
    members: &[(&str, usize)],
) -> Result<Vec<CollectionStub<'a>>, String> {
    let java_id = crate::session::class_id_of_internal_name(java_name);
    let Some(java_class) = session.class(&java_id)? else {
        return Ok(Vec::new());
    };
    let mut mutable_classes = Vec::new();
    for id in mutable_ids {
        let id = crate::session::class_id_of_internal_name(id);
        let Some(class) = session.class(&id)? else {
            return Ok(Vec::new());
        };
        mutable_classes.push(class);
    }
    let java: Substitution = java_class
        .type_params
        .iter()
        .copied()
        .zip(args.iter().cloned())
        .collect();
    let mut out: Vec<CollectionStub<'a>> = Vec::new();
    for (name, arity) in members {
        let found = mutable_classes.iter().find_map(|class| {
            class
                .functions
                .iter()
                .find(|f| f.name == *name && f.params.len() == *arity && !f.flags.is_static)
        });
        if let Some(function) = found.and_then(|f| java_list_stub(&java_class, f)) {
            out.push(CollectionStub {
                symbol: function,
                substitution: java.clone(),
            });
        }
    }
    push_mutable_only_stubs(&java_class, java_name, &java, &mut out);
    // `toArray` is not a throwing stub: it returns the collection's array (`CollectionToArray`).
    for arity in [1, 0] {
        if let Some(function) = java_class
            .functions
            .iter()
            .find(|f| f.name == "toArray" && f.params.len() == arity && !f.flags.is_static)
        {
            out.push(CollectionStub {
                symbol: Rc::clone(function),
                substitution: java.clone(),
            });
        }
    }
    Ok(out)
}

/// The Java members that only the mutable Kotlin class shows (`MUTABLE_METHOD_SIGNATURES`) and that
/// no stub declared yet, in the class file's order.
fn push_mutable_only_stubs<'a>(
    java_class: &ClassSymbol<'a>,
    class_name: &str,
    java: &Substitution,
    out: &mut Vec<CollectionStub<'a>>,
) {
    for function in &java_class.functions {
        let descriptor = function.jvm_descriptor.as_deref().unwrap_or_default();
        let mutable_only = super::mapped::is_mutable_only(class_name, &function.name, descriptor);
        let declared = out.iter().any(|stub| {
            stub.symbol.name == function.name && stub.symbol.params.len() == function.params.len()
        });
        if mutable_only && !declared && !function.flags.is_static {
            out.push(CollectionStub {
                symbol: Rc::clone(function),
                substitution: java.clone(),
            });
        }
    }
}

/// The stubs of the mutable members of the read-only collection interfaces that a class implements
/// without their mutable counterparts, in kotlinc's order: the functions declared in the mutable
/// Kotlin interface, then the members of the Java interface that only the mutable one shows
/// (`replaceAll`, `putIfAbsent`, ..., `JvmBuiltInsSignatures.MUTABLE_METHOD_SIGNATURES`) in the
/// class file's order. Only `Map` is handled yet.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
// (a pair applies when the class is a strict subtype of the read-only class and not a subtype of
// the mutable one; `candidatesForStubs`: the mutable class's own functions and its abstract fake
// overrides of no read-only member).
// The order of `MutableMap`'s own functions (`put`, `remove`, `remove(key, value)`, `putAll`,
// `clear`, as `Maps.kt` declares them) is not in the built-ins metadata; it is taken from kotlinc
// output.
pub fn collection_stubs<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
) -> Result<Vec<CollectionStub<'a>>, String> {
    let own = own_collection_stubs(session, class)?;
    // A stub that a source superclass already has is inherited, not written again: kotlinc adds a stub only where
    // no non-abstract member is inherited (`class Sub : Base()` with `Base : Iterator<Int>` has no `remove`).
    // Derived from kotlinc output, probes `i1`..`i3` (fixture foriterinh15u35j1b1).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/caches/CollectionStubComputer.kt:computeStubsForCollectionClasses
    if own.is_empty() {
        return Ok(own);
    }
    // Every superclass of the chain counts, library ones too: `class C<T> : AbstractList<T>()` gets no
    // stub, because the stdlib `AbstractList` already has them in its class file.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/CollectionStubMethodLowering.kt:computeStubsForSuperClasses
    // (`superClassChain` of the immediate superclass; the stubs of each one are `alreadyPresent`).
    let mut inherited = Vec::new();
    let mut superclass = direct_superclass(session, class)?;
    while let Some(current) = superclass {
        inherited.extend(own_collection_stubs(session, &current)?);
        superclass = direct_superclass(session, &current)?;
    }
    Ok(own
        .into_iter()
        .filter(|stub| {
            !inherited.iter().any(|kept| {
                kept.symbol.name == stub.symbol.name
                    && kept.symbol.params.len() == stub.symbol.params.len()
            })
        })
        .collect())
}

/// The non-interface supertype of a class, if it has one.
fn direct_superclass<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
) -> Result<Option<Rc<ClassSymbol<'a>>>, String> {
    for supertype in &class.supertypes {
        let Type::Class { id, .. } = supertype else {
            continue;
        };
        let Some(superclass) = session.class(id)? else {
            continue;
        };
        if superclass.kind != ClassKind::Interface {
            return Ok(Some(superclass));
        }
    }
    Ok(None)
}

/// The stubs a class gets from its own supertypes, before those of a superclass are left out.
fn own_collection_stubs<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
) -> Result<Vec<CollectionStub<'a>>, String> {
    if class.kind == ClassKind::Interface {
        return Ok(Vec::new());
    }
    let mut map_args = None;
    let mut mutable = false;
    let mut iterator_args = None;
    let mut mutable_iterator = false;
    let mut list_iterator_args = None;
    let mut mutable_list_iterator = false;
    let mut list_args = None;
    let mut mutable_list = false;
    let mut set_args = None;
    let mut mutable_set = false;
    let mut collection_args = None;
    let mut mutable_collection = false;
    let mut entry_args = None;
    let mut mutable_entry = false;
    for supertype in &class.supertypes {
        for (id, substitution) in kotlin_hierarchy(session, supertype)? {
            match id.internal_name().as_str() {
                "kotlin/collections/ListIterator" => {
                    if let Some(list_iterator) = session.class(&id)? {
                        list_iterator_args = list_iterator
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableListIterator" => mutable_list_iterator = true,
                "kotlin/collections/Iterator" => {
                    if let Some(iterator) = session.class(&id)? {
                        iterator_args = iterator
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableIterator" => mutable_iterator = true,
                "kotlin/collections/Map" => {
                    if let Some(map) = session.class(&id)? {
                        map_args = map
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableMap" => mutable = true,
                "kotlin/collections/Map$Entry" => {
                    if let Some(entry) = session.class(&id)? {
                        entry_args = entry
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableMap$MutableEntry" => mutable_entry = true,
                "kotlin/collections/List" => {
                    if let Some(list) = session.class(&id)? {
                        list_args = list
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableList" => mutable_list = true,
                "kotlin/collections/Set" => {
                    if let Some(set) = session.class(&id)? {
                        set_args = set
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableSet" => mutable_set = true,
                "kotlin/collections/Collection" => {
                    if let Some(collection) = session.class(&id)? {
                        collection_args = collection
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableCollection" => mutable_collection = true,
                _ => {}
            }
        }
    }
    if let (Some(args), false) = (iterator_args, mutable_iterator) {
        let mut out = iterator_stubs(session, &args)?;
        if let (Some(args), false) = (list_iterator_args, mutable_list_iterator) {
            out.extend(list_iterator_stubs(session, &args)?);
        }
        return Ok(out);
    }
    if let (Some(args), false) = (list_args, mutable_list) {
        return list_stubs(session, &args);
    }
    if let (Some(args), false) = (set_args, mutable_set) {
        return set_stubs(session, &args);
    }
    if let (Some(args), false) = (collection_args, mutable_collection) {
        return collection_stubs_of(session, &args);
    }
    if let (Some(args), false) = (entry_args, mutable_entry) {
        return collection_member_stubs(
            session,
            &args,
            "java/util/Map$Entry",
            &["kotlin/collections/MutableMap$MutableEntry"],
            &[("setValue", 1)],
        );
    }
    let (Some(args), false) = (map_args, mutable) else {
        return Ok(Vec::new());
    };
    let mutable_id = crate::session::class_id_of_internal_name("kotlin/collections/MutableMap");
    let java_id = crate::session::class_id_of_internal_name("java/util/Map");
    let (Some(mutable_map), Some(java_map)) =
        (session.class(&mutable_id)?, session.class(&java_id)?)
    else {
        return Ok(Vec::new());
    };
    let substitution_of = |params: &[TypeParamId]| -> Substitution {
        params.iter().copied().zip(args.iter().cloned()).collect()
    };
    let mut out: Vec<CollectionStub<'a>> = Vec::new();
    let java = substitution_of(&java_map.type_params);
    // A stub takes the types of the Java member that the Kotlin one maps to, with the Kotlin
    // parameter names: `putAll(from: Map<out K, V>)` is `putAll(Map<? extends K, ? extends V>)`
    // in its `Signature` (derived from kotlinc output).
    let java_typed = |function: &Rc<FunctionSymbol<'a>>| java_typed_stub(&java_map, function);
    for (name, arity) in [
        ("put", 2),
        ("remove", 1),
        ("remove", 2),
        ("putAll", 1),
        ("clear", 0),
    ] {
        if let Some(function) = mutable_map
            .functions
            .iter()
            .find(|f| f.name == name && f.params.len() == arity && !f.flags.is_static)
            .and_then(java_typed)
        {
            out.push(CollectionStub {
                symbol: function,
                substitution: java.clone(),
            });
        }
    }
    push_mutable_only_stubs(&java_map, "java/util/Map", &java, &mut out);
    Ok(out)
}

/// A member of a built-in collection with a special JVM bridge (`Map.get(K)` is
/// `get(Object)`, `Map.size` is `size()`) that a class inherits from a Java superclass without
/// overriding it, with the Java method that implements it.
#[derive(Clone)]
pub struct JavaSpecialMember<'a> {
    /// The built-in function (`Map.get`), or `None` for a property.
    pub function: Option<Rc<FunctionSymbol<'a>>>,
    /// The built-in property (`Map.size`), or `None` for a function.
    pub property: Option<Rc<PropertySymbol<'a>>>,
    /// The arguments of the built-in class as the class sees them (`K`, `V` of `Map`).
    pub substitution: Substitution,
    /// The Java method's name (`keySet` for `keys`) and erased descriptor.
    pub java_name: String,
    pub java_descriptor: String,
}

/// The members of `Map` with special bridges that a class extending a Java map class
/// (`LinkedHashMap`) inherits, in kotlinc's fake-override order: grouped by name in the order the
/// names first appear in the superclass's members (`ir_members`: the Java classes' methods in class
/// file order, then the built-in interfaces' members). Only members whose Java implementation is
/// open and not abstract, and that the class does not declare, are listed.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (a non-abstract, non-final fake override with a special bridge gets a bridge calling the
// superclass's method with `invokespecial`) and compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt
// (`specialMethodsWithDefaults`, `specialProperties`). Only `Map` is handled.
pub fn java_collection_special_members<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
) -> Result<Vec<JavaSpecialMember<'a>>, String> {
    if class.kind == ClassKind::Interface {
        return Ok(Vec::new());
    }
    let Some(superclass) = class.supertypes.iter().find(|supertype| {
        let Type::Class { id, .. } = supertype else {
            return false;
        };
        matches!(session.class(id), Ok(Some(c)) if c.kind == ClassKind::Class && (c.origin == Origin::Java || is_stdlib_abstract_collection(&id.internal_name())))
    }) else {
        return Ok(Vec::new());
    };
    let mut map_args = None;
    let mut collection_args = None;
    // The built-in types the class has (`kotlin/collections/MutableList`): a member of a built-in
    // type that the class does not have is not inherited (`LinkedHashMap` has no `contains`).
    let mut present: Vec<String> = Vec::new();
    for (id, substitution) in hierarchy(session, superclass)? {
        let name = id.internal_name();
        present.push(name.clone());
        let target = match name.as_str() {
            "kotlin/collections/Map" => &mut map_args,
            "kotlin/collections/Collection" => &mut collection_args,
            _ => continue,
        };
        if let Some(owner) = session.class(&id)? {
            *target = owner
                .type_params
                .iter()
                .map(|p| substitution.get(p).cloned())
                .collect::<Option<Vec<TypeArg>>>();
        }
    }
    if map_args.is_none() && collection_args.is_none() {
        return Ok(Vec::new());
    }
    let class_of = |name: &str| crate::session::class_id_of_internal_name(name);
    let (Some(map), Some(mutable_map), Some(collection), Some(mutable_collection)) = (
        session.class(&class_of("kotlin/collections/Map"))?,
        session.class(&class_of("kotlin/collections/MutableMap"))?,
        session.class(&class_of("kotlin/collections/Collection"))?,
        session.class(&class_of("kotlin/collections/MutableCollection"))?,
    ) else {
        return Ok(Vec::new());
    };
    let (Some(list), Some(mutable_list)) = (
        session.class(&class_of("kotlin/collections/List"))?,
        session.class(&class_of("kotlin/collections/MutableList"))?,
    ) else {
        return Ok(Vec::new());
    };
    // (built-in class, name, arity or `None` for a property, Java name, Java descriptor)
    const OBJECT: &str = "Ljava/lang/Object;";
    let table: Vec<(&ClassSymbol<'a>, &str, Option<usize>, &str, String)> = vec![
        (
            &map,
            "containsKey",
            Some(1),
            "containsKey",
            format!("({OBJECT})Z"),
        ),
        (
            &map,
            "containsValue",
            Some(1),
            "containsValue",
            format!("({OBJECT})Z"),
        ),
        (&map, "get", Some(1), "get", format!("({OBJECT}){OBJECT}")),
        (
            &map,
            "getOrDefault",
            Some(2),
            "getOrDefault",
            format!("({OBJECT}{OBJECT}){OBJECT}"),
        ),
        (
            &mutable_map,
            "remove",
            Some(1),
            "remove",
            format!("({OBJECT}){OBJECT}"),
        ),
        (
            &mutable_map,
            "remove",
            Some(2),
            "remove",
            format!("({OBJECT}{OBJECT})Z"),
        ),
        (&map, "size", None, "size", "()I".to_owned()),
        (&map, "keys", None, "keySet", "()Ljava/util/Set;".to_owned()),
        (
            &map,
            "values",
            None,
            "values",
            "()Ljava/util/Collection;".to_owned(),
        ),
        (
            &map,
            "entries",
            None,
            "entrySet",
            "()Ljava/util/Set;".to_owned(),
        ),
        (
            &collection,
            "contains",
            Some(1),
            "contains",
            format!("({OBJECT})Z"),
        ),
        (
            &mutable_collection,
            "remove",
            Some(1),
            "remove",
            format!("({OBJECT})Z"),
        ),
        (&collection, "size", None, "size", "()I".to_owned()),
        (&list, "indexOf", Some(1), "indexOf", format!("({OBJECT})I")),
        (
            &list,
            "lastIndexOf",
            Some(1),
            "lastIndexOf",
            format!("({OBJECT})I"),
        ),
        // `MutableList.removeAt` is the Java `remove(int)`: the bridge is named `removeAt`, the
        // special bridge `remove` (`specialMethods`: `removeAt`, `needsGenericSignature`).
        // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/SpecialBridgeMethods.kt:specialMethods
        (
            &mutable_list,
            "removeAt",
            Some(1),
            "remove",
            format!("(I){OBJECT}"),
        ),
    ];
    let superclass_is_abstract_mutable_map = matches!(superclass, Type::Class { id, .. } if id.internal_name() == "kotlin/collections/AbstractMutableMap");
    let members = ir_members(session, superclass, 0)?;
    let position = |name: &str, arity: Option<usize>| {
        members.iter().position(|(member, _)| match member {
            IrMember::Function(f) => f.name == name && arity.is_none_or(|a| f.params.len() == a),
            IrMember::Property(p) => p.name == name,
        })
    };
    let mut order: Vec<(usize, usize, usize)> = Vec::new();
    for (index, (_, name, arity, _, _)) in table.iter().enumerate() {
        let (Some(first), Some(own)) = (position(name, None), position(name, *arity)) else {
            continue;
        };
        order.push((first, own, index));
    }
    order.sort_unstable();
    let mut out = Vec::new();
    for (_, _, index) in order {
        let (owner, name, arity, java_name, java_descriptor) = &table[index];
        let owner_name = owner.id.internal_name();
        if !present.iter().any(|name| name == &owner_name) {
            continue;
        }
        // `AbstractMutableMap` extends `java.util.AbstractMap`, which implements `size()`, `keySet()` and
        // `values()`: kotlinc writes no bridge for them, only for the members it does not implement
        // (derived from kotlinc output, probe `absbag15u42a6b3baabaa`, `Store : AbstractMutableMap<String, Int>`).
        if arity.is_none() && superclass_is_abstract_mutable_map {
            continue;
        }
        let owner_args = if owner_name.starts_with("kotlin/collections/Map")
            || owner_name == "kotlin/collections/MutableMap"
        {
            &map_args
        } else {
            &collection_args
        };
        let Some(owner_args) = owner_args else {
            continue;
        };
        let declared = match arity {
            Some(arity) => class
                .functions
                .iter()
                .any(|f| f.name == *name && f.params.len() == *arity),
            None => class.properties.iter().any(|p| p.name == *name),
        };
        if declared {
            continue;
        }
        // The Java implementation: the first class up the superclass chain declaring the method.
        let mut implementation = None;
        let mut current = Some(superclass.clone());
        while let Some(Type::Class { id, .. }) = current.take() {
            let Some(java) = session.class(&id)? else {
                break;
            };
            if java.origin != Origin::Java && !is_stdlib_abstract_collection(&id.internal_name()) {
                break;
            }
            if let Some(found) = java.functions.iter().find(|f| {
                f.name == *java_name
                    && !f.flags.is_static
                    && f.jvm_descriptor.as_deref() == Some(java_descriptor.as_str())
            }) {
                implementation = Some(Rc::clone(found));
                break;
            }
            current = java.supertypes.iter().find(|s| {
                matches!(s, Type::Class { id, .. } if matches!(session.class(id), Ok(Some(c)) if c.kind == ClassKind::Class))
            }).cloned();
        }
        // A method the superclasses do not declare but the built-in interface implements by default
        // (`AbstractMap.getOrDefault`, `Map`'s default method): `invokespecial` still resolves to it.
        // Derived from kotlinc output (`mapabs15u42a6b2baa`).
        // (Metadata functions carry no JVM descriptor, so the built-in's name and arity are matched.)
        let implementation = implementation.or_else(|| {
            let arity = (*arity)?;
            owner
                .functions
                .iter()
                .find(|f| f.name == *name && f.params.len() == arity && !f.flags.is_static)
                .map(Rc::clone)
        });
        let Some(implementation) = implementation else {
            continue;
        };
        if implementation.modality != crate::symbols::Modality::Open {
            continue;
        }
        let substitution: Substitution = owner
            .type_params
            .iter()
            .copied()
            .zip(owner_args.iter().cloned())
            .collect();
        let (function, property) = match arity {
            Some(arity) => match owner
                .functions
                .iter()
                .find(|f| f.name == *name && f.params.len() == *arity && !f.flags.is_static)
            {
                Some(f) => (Some(Rc::clone(f)), None),
                None => continue,
            },
            None => match owner.properties.iter().find(|p| p.name == *name) {
                Some(p) => (None, Some(Rc::clone(p))),
                None => continue,
            },
        };
        out.push(JavaSpecialMember {
            function,
            property,
            substitution,
            java_name: (*java_name).to_owned(),
            java_descriptor: java_descriptor.clone(),
        });
    }
    Ok(out)
}

/// The stdlib's abstract collection classes that a class extends (`class D : AbstractList<String>()`):
/// read from the Kotlin metadata, not a Java class file, but their members are walked like a Java
/// superclass's (`java_collection_special_members`).
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (the fake override `contains` of `AbstractCollection`, inherited through `AbstractList` or
// `AbstractSet`, is not abstract: it gets a bridge calling the superclass with `invokespecial`).
// The list of classes is derived from kotlinc output (`coll15u42a6b2b`).
pub fn is_stdlib_abstract_collection(internal: &str) -> bool {
    matches!(
        internal,
        "kotlin/collections/AbstractList"
            | "kotlin/collections/AbstractSet"
            | "kotlin/collections/AbstractCollection"
            | "kotlin/collections/AbstractMap"
            | "kotlin/collections/AbstractMutableMap"
    )
}

/// A member of a read-only `List` that an abstract class implementing it does not implement, with
/// the special bridge of its erasure: `contains`, `indexOf` and `lastIndexOf` of the element type
/// (`contains(String)` of `List<String>`), or the `size` property (`getSize()`).
#[derive(Clone)]
pub struct AbstractListMember<'a> {
    /// The built-in function (`List.contains`), or `None` for a property.
    pub function: Option<Rc<FunctionSymbol<'a>>>,
    /// The built-in property (`List.size`), or `None` for a function.
    pub property: Option<Rc<PropertySymbol<'a>>>,
    /// The arguments of `List` as the class sees them (`E` of `List<E>`).
    pub substitution: Substitution,
}

/// The `TypeIntrinsics` method that checks `is` of a mutable collection type, or `None` for a type
/// that has none here. Derived from kotlinc output (`abstractlist15r42a`, `abstractlist15r42c`).
pub fn mutable_type_check(internal: &str) -> Option<&'static str> {
    match internal {
        "kotlin/collections/MutableList" => Some("isMutableList"),
        "kotlin/collections/MutableSet" => Some("isMutableSet"),
        "kotlin/collections/MutableMap" => Some("isMutableMap"),
        "kotlin/collections/MutableCollection" => Some("isMutableCollection"),
        _ => None,
    }
}

/// The members of a read-only `List` that an abstract class implementing `List<E>` declares
/// abstract, in kotlinc's order: `contains`, `indexOf`, `lastIndexOf`, then `size`. A member the
/// class declares itself is not listed. Only a class whose element type is not a mutable collection
/// other than `MutableList` is handled.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/BridgeLowering.kt:createBridges
// (the abstract fake overrides of a read-only `List` that have special bridges; derived from kotlinc
// output: `abstractlist15r42a`, `meta15r42`).
pub fn abstract_list_members<'a>(
    session: &Session<'a>,
    class: &ClassSymbol<'a>,
) -> Result<Vec<AbstractListMember<'a>>, String> {
    if class.kind != ClassKind::Class || class.modality != Modality::Abstract {
        return Ok(Vec::new());
    }
    let mut list_args = None;
    let mut mutable = false;
    for supertype in &class.supertypes {
        if let Type::Class { id, .. } = supertype
            && matches!(session.class(id), Ok(Some(c)) if c.kind == ClassKind::Class && c.origin == Origin::Java)
        {
            // A Java superclass has its own members (`java_collection_special_members`).
            return Ok(Vec::new());
        }
        for (id, substitution) in kotlin_hierarchy(session, supertype)? {
            match id.internal_name().as_str() {
                "kotlin/collections/List" => {
                    if let Some(list) = session.class(&id)? {
                        list_args = list
                            .type_params
                            .iter()
                            .map(|p| substitution.get(p).cloned())
                            .collect::<Option<Vec<TypeArg>>>();
                    }
                }
                "kotlin/collections/MutableList" => mutable = true,
                _ => {}
            }
        }
    }
    let (Some(args), false) = (list_args, mutable) else {
        return Ok(Vec::new());
    };
    let list_id = crate::session::class_id_of_internal_name("kotlin/collections/List");
    let Some(list) = session.class(&list_id)? else {
        return Ok(Vec::new());
    };
    let substitution: Substitution = list
        .type_params
        .iter()
        .copied()
        .zip(args.iter().cloned())
        .collect();
    let mut out = Vec::new();
    for name in ["contains", "indexOf", "lastIndexOf"] {
        if class
            .functions
            .iter()
            .any(|f| f.name == name && f.params.len() == 1)
        {
            continue;
        }
        let Some(function) = list
            .functions
            .iter()
            .find(|f| f.name == name && f.params.len() == 1 && !f.flags.is_static)
        else {
            continue;
        };
        // A superclass that has the member non-abstract (the stdlib `AbstractList` has `contains`, `indexOf`,
        // `lastIndexOf`) provides it: no abstract member here.
        // Derived from kotlinc output, probes `p1` (`X2 : AbstractList<String>`, `X5<T> : AbstractList<T>`).
        let mut inherited = false;
        let mut superclass = direct_superclass(session, class)?;
        while let Some(current) = superclass {
            inherited |= current.functions.iter().any(|f| {
                f.name == name
                    && f.params.len() == 1
                    && f.modality != crate::symbols::Modality::Abstract
            });
            superclass = direct_superclass(session, &current)?;
        }
        if inherited {
            continue;
        }
        // A type parameter or `Any` element erases to `Object`, the erasure of the member itself: kotlinc
        // emits no abstract member and no special bridge (`X1 : List<Any>`, `Direct<T> : List<T>`).
        // Derived from kotlinc output, probes `p1` and `absl15u42a6b2a`.
        let element = substitute(&function.params[0].ty, &substitution);
        if matches!(&element, Type::Param { .. })
            || matches!(&element, Type::Class { id, .. } if id.internal_name() == "kotlin/Any")
        {
            continue;
        }
        // A mutable element type without a `TypeIntrinsics` check (`MutableIterable`, `MutableMap.MutableEntry`)
        // is not handled yet.
        if let Type::Class { id, .. } = &element {
            let name = id.internal_name();
            let mutable = name.starts_with("kotlin/collections/Mutable")
                || name == "kotlin/collections/MutableMap$MutableEntry";
            if mutable && mutable_type_check(&name).is_none() {
                continue;
            }
        }
        out.push(AbstractListMember {
            function: Some(Rc::clone(function)),
            property: None,
            substitution: substitution.clone(),
        });
    }
    if !class.properties.iter().any(|p| p.name == "size")
        && let Some(size) = list.properties.iter().find(|p| p.name == "size")
    {
        out.push(AbstractListMember {
            function: None,
            property: Some(Rc::clone(size)),
            substitution: substitution.clone(),
        });
    }
    Ok(out)
}
