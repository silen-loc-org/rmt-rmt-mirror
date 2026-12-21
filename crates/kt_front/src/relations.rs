//! Relations between types: supertypes with substitution, subtyping, common supertypes.
//!
//! Kotlin: compiler/fir/... AbstractTypeChecker (core/compiler.common/src/org/jetbrains/kotlin/types/
//! AbstractTypeChecker.kt) for subtyping, NewCommonSuperTypeCalculator.kt for common supertypes.
//! Captured types and intersection types are not modelled; a common supertype of unrelated classes
//! is their nearest shared superclass or `Any`.

use std::collections::HashMap;

use crate::names::ClassId;
use crate::session::{Session, substitute};
use crate::symbols::ClassKind;
use crate::types::{Type, TypeArg, TypeParamId, Variance, kotlin};

impl Session<'_> {
    /// The direct supertypes of a type, with the class's type parameters replaced by the type's
    /// arguments. For a type parameter, its bounds.
    pub fn direct_supertypes(&self, ty: &Type) -> Result<Vec<Type>, String> {
        match ty {
            Type::Class { id, args, .. } => {
                let Some(class) = self.class(id)? else {
                    return Ok(Vec::new());
                };
                let mut map: HashMap<TypeParamId, TypeArg> = class
                    .type_params
                    .iter()
                    .copied()
                    .zip(args.iter().cloned())
                    .collect();
                // An inner class's supertypes mention the outer class's parameters (row 15u42a1).
                if class.is_inner
                    && !ty.outer_args().is_empty()
                    && let Some((outer_relative, _)) = id.relative.rsplit_once('.')
                    && let Some(outer) = self.class(&crate::names::ClassId::new(
                        id.package.clone(),
                        outer_relative,
                    ))?
                {
                    map.extend(
                        outer
                            .type_params
                            .iter()
                            .copied()
                            .zip(ty.outer_args().iter().cloned()),
                    );
                }
                Ok(class
                    .supertypes
                    .iter()
                    .map(|s| substitute(s, &map))
                    .collect())
            }
            Type::Param { id, .. } => Ok(self.type_param(*id).bounds.clone()),
            Type::Flexible(lower, _) => self.direct_supertypes(lower),
            Type::Error => Ok(Vec::new()),
        }
    }

    /// The supertype of `ty` whose class is `target`, with arguments substituted; `None` if `ty`
    /// is not a subtype of that class. Nullability is the one of `ty`. Of several paths to the
    /// class, the first one whose arguments are not flexible wins (a purely implemented Java
    /// collection's Kotlin interface over its Java supertypes), else the first one.
    /// Kotlin: core/compiler.common/src/org/jetbrains/kotlin/types/AbstractTypeChecker.kt:selectOnlyPureKotlinSupertypes
    pub fn supertype_of_class(&self, ty: &Type, target: &ClassId) -> Result<Option<Type>, String> {
        let nullable = ty.is_marked_nullable();
        let mut queue = vec![ty.clone().with_nullable(false)];
        let mut seen = 0;
        let mut first: Option<Type> = None;
        while let Some(current) = queue.pop() {
            seen += 1;
            if seen > 512 {
                break;
            }
            if let Type::Class { id, args, .. } = &current
                && id == target
            {
                let pure = args
                    .iter()
                    .all(|arg| !matches!(arg, TypeArg::Type(_, Type::Flexible(..))));
                if pure || seen == 1 {
                    return Ok(Some(current.with_nullable(nullable)));
                }
                if first.is_none() {
                    first = Some(current.with_nullable(nullable));
                }
                continue;
            }
            if let Type::Flexible(lower, _) = &current {
                queue.push(lower.as_ref().clone());
                continue;
            }
            let mut supertypes = self.direct_supertypes(&current)?;
            supertypes.reverse();
            queue.extend(supertypes);
        }
        Ok(first)
    }

    /// Whether `sub` is a subtype of `sup`.
    pub fn is_subtype(&self, sub: &Type, sup: &Type) -> Result<bool, String> {
        match (sub, sup) {
            (Type::Error, _) | (_, Type::Error) => Ok(true),
            (_, Type::Flexible(lower, upper)) => {
                // Anything between the bounds: it suffices to be below the upper bound.
                let _ = lower;
                self.is_subtype(sub, upper)
            }
            (Type::Flexible(lower, _), _) => self.is_subtype(lower, sup),
            _ => {
                if is_nothing(sub) {
                    return Ok(!sub.is_marked_nullable()
                        || sup.is_marked_nullable()
                        || self.admits_null(sup)?);
                }
                if sub.is_marked_nullable()
                    && !sup.is_marked_nullable()
                    && !self.admits_null(sup)?
                {
                    return Ok(false);
                }
                let sub = sub.clone().with_nullable(false);
                let sup_plain = sup.clone().with_nullable(false);
                match (&sub, &sup_plain) {
                    (Type::Param { id: a, .. }, Type::Param { id: b, .. }) if a == b => Ok(true),
                    // A type parameter is below what its bounds are below.
                    (Type::Param { id, .. }, Type::Param { .. }) => {
                        let bounds = self.type_param(*id).bounds.clone();
                        for bound in bounds {
                            if self.is_subtype(&bound, &sup_plain)? {
                                return Ok(true);
                            }
                        }
                        Ok(false)
                    }
                    (_, Type::Param { .. }) => Ok(false),
                    (_, Type::Class { id, args, .. }) => {
                        if id == &kotlin("Any") {
                            return Ok(true);
                        }
                        let Some(found) = self.supertype_of_class(&sub, id)? else {
                            return Ok(false);
                        };
                        let Some(class) = self.class(id)? else {
                            return Ok(true);
                        };
                        let found_args = found.args().to_vec();
                        for (index, (have, want)) in found_args.iter().zip(args).enumerate() {
                            let declared = class
                                .type_params
                                .get(index)
                                .map(|p| self.type_param(*p).variance)
                                .unwrap_or(Variance::Invariant);
                            if !self.argument_fits(have, want, declared)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
        }
    }

    /// Whether a type argument `have` is contained in `want` for a parameter of this variance.
    fn argument_fits(
        &self,
        have: &TypeArg,
        want: &TypeArg,
        declared: Variance,
    ) -> Result<bool, String> {
        let (want_variance, want_type) = match want {
            TypeArg::Star => return Ok(true),
            TypeArg::Type(variance, ty) => (*variance, ty),
        };
        let (have_variance, have_type) = match have {
            TypeArg::Star => return Ok(false),
            TypeArg::Type(variance, ty) => (*variance, ty),
        };
        let effective = |use_site: Variance| match (declared, use_site) {
            (Variance::Invariant, v) => v,
            (v, _) => v,
        };
        match effective(want_variance) {
            Variance::Out => {
                if effective(have_variance) == Variance::In {
                    return Ok(false);
                }
                self.is_subtype(have_type, want_type)
            }
            Variance::In => {
                if effective(have_variance) == Variance::Out {
                    return Ok(false);
                }
                self.is_subtype(want_type, have_type)
            }
            Variance::Invariant => {
                if effective(have_variance) != Variance::Invariant {
                    return Ok(false);
                }
                Ok(self.is_subtype(have_type, want_type)?
                    && self.is_subtype(want_type, have_type)?)
            }
        }
    }

    /// Whether `null` is a value of the type: a nullable type, or a type parameter whose bound
    /// admits `null` (which is not enough to pass a nullable value, but matters for `Nothing?`).
    fn admits_null(&self, ty: &Type) -> Result<bool, String> {
        Ok(match ty {
            Type::Flexible(..) | Type::Error => true,
            _ => ty.is_marked_nullable(),
        })
    }

    /// The least common supertype of the types, as kotlinc infers it for branches of `if`, `when`
    /// and `?:`, and for the lower bounds of a type variable.
    pub fn common_supertype(&self, types: &[Type]) -> Result<Type, String> {
        // An intersection of interfaces only (`Comparable<*> & Serializable` of `if (c) 1 else "a"`) has no
        // class to be typed as: kotlinc keeps the value as `Object` (no cast after a branch; derived from
        // kotlinc output, `if (c) 1 else "a"` as a local is `Ljava/lang/Object;`, fixture 15u43m1).
        // A Java result is a flexible type (`StringBuilder!`, the return of `append`): its lower bound
        // joins, so `if (c) sb.append("a") else x.toLong()` is the intersection of `Serializable` and
        // `Comparable<*>` too, typed `Any` (no cast after a branch, `Object` join). Derived from kotlinc
        // output (probe 15u35d2ebab `w1`, `w3`); the upstream source is not fetchable at the pinned commit.
        let lower: Vec<Type> = types
            .iter()
            .map(|ty| match ty {
                Type::Flexible(lower, _) => (**lower).clone(),
                other => other.clone(),
            })
            .collect();
        if self.is_interface_only_intersection(&lower)? {
            let nullable = types.iter().any(|ty| ty.is_marked_nullable());
            // A join with a flexible branch is flexible too (`Any!`): a non-null sink checks it (`return v` of
            // `val v = if (c) sb.append("a") else x.toLong()` is `checkNotNull` before `areturn`; derived from
            // kotlinc output, probe 15u35d2ebab1 `w1`, `w2`).
            let any = Type::simple(kotlin("Any"));
            if types.iter().any(|ty| matches!(ty, Type::Flexible(..))) {
                return Ok(Type::Flexible(
                    Box::new(any.clone().with_nullable(nullable)),
                    Box::new(any.with_nullable(true)),
                ));
            }
            return Ok(any.with_nullable(nullable));
        }
        self.common_supertype_at(types, 0)
    }

    /// Whether the least common supertypes of the types are all interfaces, and there are several.
    pub fn is_interface_only_intersection(&self, types: &[Type]) -> Result<bool, String> {
        Ok(match self.least_common_kinds(types)? {
            Some(kinds) => {
                kinds.len() > 1 && kinds.iter().all(|kind| *kind == ClassKind::Interface)
            }
            None => false,
        })
    }

    /// Whether the common supertypes of class types have several least ones (classes or interfaces).
    /// kotlinc infers an intersection type for them (`listOf("a", 1)` is `List<Comparable<*> & Serializable>`),
    /// which is typed `Any` (`listOf(1, 2.0)`, `listOf({ 1 }, { "a" })` and `listOf(listOf(1), listOf("a"))`
    /// are `Object` in kotlinc's output, derived from its Signatures). rmt has no intersection types, so the
    /// caller uses `Any` for that case, and a type argument with several least ones becomes `Any`.
    /// Kotlin: compiler/fir/resolve/src/org/jetbrains/kotlin/fir/resolve/inference/ConeTypeIntersector.kt:intersectTypes
    pub fn is_interface_intersection(&self, types: &[Type]) -> Result<bool, String> {
        Ok(self
            .least_common_kinds(types)?
            .is_some_and(|kinds| kinds.len() > 1))
    }

    /// The kinds of the least common supertypes of class types (`None` when the types are not all classes,
    /// or there are fewer than two of them, or a supertype is unknown).
    fn least_common_kinds(&self, types: &[Type]) -> Result<Option<Vec<ClassKind>>, String> {
        let mut plain: Vec<Type> = Vec::new();
        for ty in types {
            if is_nothing(ty) {
                continue;
            }
            match ty {
                Type::Class { .. } => {
                    let stripped = ty.clone().with_nullable(false);
                    if !plain.contains(&stripped) {
                        plain.push(stripped);
                    }
                }
                _ => return Ok(None),
            }
        }
        if plain.len() < 2 {
            return Ok(None);
        }
        // Classes reached from the first type that every other type is a subtype of.
        let mut candidates: Vec<Type> = Vec::new();
        let mut queue = vec![plain[0].clone()];
        let mut index = 0;
        while index < queue.len() && index < 256 {
            let current = queue[index].clone();
            index += 1;
            if let Type::Class { id, .. } = &current
                && id != &kotlin("Any")
                && !candidates
                    .iter()
                    .any(|c| matches!(c, Type::Class { id: other, .. } if other == id))
            {
                let mut all = true;
                for other in &plain[1..] {
                    if self.supertype_of_class(other, id)?.is_none() {
                        all = false;
                        break;
                    }
                }
                if all {
                    candidates.push(current.clone());
                }
            }
            queue.extend(self.direct_supertypes(&current)?);
        }
        // The least ones: no other candidate is a subtype of them.
        let mut least = Vec::new();
        for candidate in &candidates {
            let Type::Class { id, .. } = candidate else {
                continue;
            };
            let mut below = false;
            for other in &candidates {
                if let Type::Class { id: other_id, .. } = other
                    && other_id != id
                    && self.supertype_of_class(other, id)?.is_some()
                {
                    below = true;
                    break;
                }
            }
            if below {
                continue;
            }
            let Some(symbol) = self.class(id)? else {
                return Ok(None);
            };
            least.push(symbol.kind);
        }
        Ok(Some(least))
    }

    /// The common supertype at a depth of type arguments; past the limit, differing arguments
    /// become `*` (NewCommonSuperTypeCalculator's depth limit), so recursive types terminate.
    fn common_supertype_at(&self, types: &[Type], depth: usize) -> Result<Type, String> {
        let candidates: Vec<&Type> = types
            .iter()
            .filter(|ty| !is_nothing(ty) && !matches!(ty, Type::Error))
            .collect();
        let nullable = types.iter().any(|ty| ty.is_marked_nullable());
        let Some(first) = candidates.first() else {
            return Ok(match types.iter().find(|ty| is_nothing(ty)) {
                Some(nothing) if nullable => nothing.clone().with_nullable(true),
                Some(nothing) => nothing.clone(),
                None => Type::Error,
            });
        };
        let plain: Vec<Type> = candidates
            .iter()
            .map(|ty| (*ty).clone().with_nullable(false))
            .collect();
        if plain.iter().all(|ty| ty == &plain[0]) {
            let result = (*first).clone();
            return Ok(if nullable {
                result.with_nullable(true)
            } else {
                result
            });
        }
        // A type that all others are subtypes of.
        for candidate in &plain {
            let mut all = true;
            for other in &plain {
                if !self.is_subtype(other, candidate)? {
                    all = false;
                    break;
                }
            }
            if all {
                return Ok(candidate.clone().with_nullable(nullable));
            }
        }
        // The nearest supertype class of the first that the others are subtypes of.
        let mut queue = vec![plain[0].clone()];
        let mut index = 0;
        while index < queue.len() && index < 256 {
            let current = queue[index].clone();
            index += 1;
            if let Type::Class { id, .. } = &current {
                let mut all = true;
                let mut args: Vec<Vec<TypeArg>> = Vec::new();
                for other in &plain[1..] {
                    match self.supertype_of_class(other, id)? {
                        Some(found) => args.push(found.args().to_vec()),
                        None => {
                            all = false;
                            break;
                        }
                    }
                }
                if all {
                    let mut merged = Vec::new();
                    for (position, arg) in current.args().iter().enumerate() {
                        if args.iter().all(|other| other.get(position) == Some(arg)) {
                            merged.push(arg.clone());
                        } else {
                            let mut all_types = vec![];
                            if let TypeArg::Type(_, ty) = arg {
                                all_types.push(ty.clone());
                            }
                            for other in &args {
                                if let Some(TypeArg::Type(_, ty)) = other.get(position) {
                                    all_types.push(ty.clone());
                                }
                            }
                            if self.is_interface_intersection(&all_types)? {
                                // An intersection type argument is `Any` in kotlinc's output (derived from its
                                // Signatures; no upstream rule read).
                                // kotlinc writes no projection on this argument (metadata `Function0<Any>`).
                                merged.push(TypeArg::Type(
                                    Variance::Invariant,
                                    Type::any().with_nullable(
                                        all_types.iter().any(|ty| ty.is_marked_nullable()),
                                    ),
                                ));
                            } else if depth >= COMMON_SUPERTYPE_DEPTH {
                                merged.push(TypeArg::Star);
                            } else {
                                // A parameter declared `out` (`Function0<out R>`) has no projection in
                                // kotlinc's metadata: the `out` is the declared variance (derived from
                                // kotlinc output, `listOf({ 1 }, { null })` writes `Function0<Int?>`, row 15u41f4).
                                let declared_out = self.class(id)?.is_some_and(|class| {
                                    class.type_params.get(position).is_some_and(|p| {
                                        self.type_param(*p).variance == Variance::Out
                                    })
                                });
                                let projection = if declared_out {
                                    Variance::Invariant
                                } else {
                                    Variance::Out
                                };
                                merged.push(TypeArg::Type(
                                    projection,
                                    self.common_supertype_at(&all_types, depth + 1)?,
                                ));
                            }
                        }
                    }
                    let Type::Class { id, extension, .. } = current else {
                        return Err("a common supertype is not a class (row 15r44c7f)".to_owned());
                    };
                    return Ok(Type::Class {
                        id,
                        args: merged,
                        nullable,
                        extension,
                        meta: crate::types::TypeMeta::default(),
                    });
                }
            }
            queue.extend(self.direct_supertypes(&current)?);
        }
        Ok(Type::any().with_nullable(nullable))
    }
}

/// How deep type arguments of a common supertype are computed before they become `*`.
const COMMON_SUPERTYPE_DEPTH: usize = 3;

pub fn is_nothing(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.package == "kotlin" && id.relative == "Nothing")
}
