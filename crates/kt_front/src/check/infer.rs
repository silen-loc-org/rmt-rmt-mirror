//! Type inference for one call: the callee's type parameters become variables, argument and
//! expected types add subtype constraints, and each variable is fixed to a type.
//!
//! Kotlin: compiler/resolution.common/src/org/jetbrains/kotlin/resolve/calls/inference/ (the
//! constraint system). Fixation here takes the equality bound, else the common supertype of the
//! lower bounds, else the upper bound, which is the result kotlinc reaches for the calls the
//! subset meets; captured types and the variable fixation order heuristics are not ported.

use std::collections::HashMap;

use crate::relations::is_nothing;
use crate::session::{Session, substitute};
use crate::types::{Type, TypeArg, TypeParamId, Variance};

#[derive(Debug, Clone, Default)]
struct Variable {
    original: Option<TypeParamId>,
    lower: Vec<Type>,
    upper: Vec<Type>,
    equal: Vec<Type>,
    fixed: Option<Type>,
    /// Fixed to an intersection of its lower bounds that an upper bound fitted (`listOf(1, 2.5f, 3L)` as a
    /// `List<out Number>` argument). The fixed type is still the intersection, which erases to `Any`.
    intersection: bool,
}

#[derive(Clone)]
pub struct Inference<'s, 'a> {
    session: &'s Session<'a>,
    variables: HashMap<TypeParamId, Variable>,
    order: Vec<TypeParamId>,
    /// Whether some variable had no constraint at all and took its declared bound.
    fell_back: bool,
    /// Whether some variable took `Any` for an intersection of its lower bounds with no upper bound to
    /// fit (`listOf(1, 2.5f)` as an argument): the call is checked again with its parameter's type.
    approximated: bool,
    /// Whether the call is an argument, checked against its parameter's type (see `set_argument_position`).
    argument_position: bool,
}

impl<'s, 'a> Inference<'s, 'a> {
    pub fn new(session: &'s Session<'a>) -> Self {
        Inference {
            session,
            variables: HashMap::new(),
            order: Vec::new(),
            fell_back: false,
            approximated: false,
            argument_position: false,
        }
    }

    /// Whether the call is an argument checked against its parameter's type. kotlinc completes an argument
    /// in the outer call's constraint system, and the intersection of its lower bounds then stays an
    /// intersection (`Object` elements); a call with an expected type of its own (a `return`) fixes the
    /// variable to the upper bound (`CharSequence` in `fun f(): List<CharSequence> = listOf(s, sb)`).
    pub fn set_argument_position(&mut self, argument_position: bool) {
        self.argument_position = argument_position;
    }

    /// Fresh variables for the type parameters, and the substitution that replaces each parameter
    /// with its variable.
    pub fn fresh(&mut self, params: &[TypeParamId]) -> HashMap<TypeParamId, TypeArg> {
        let mut map = HashMap::new();
        for param in params {
            let data = self.session.type_param(*param).clone();
            let fresh = self.session.fresh_param(&data);
            self.variables.insert(
                fresh,
                Variable {
                    original: Some(*param),
                    ..Variable::default()
                },
            );
            self.order.push(fresh);
            map.insert(
                *param,
                TypeArg::Type(Variance::Invariant, Type::param(fresh)),
            );
        }
        // The bounds of the variables refer to the variables.
        for (original, arg) in &map {
            let TypeArg::Type(_, Type::Param { id: fresh, .. }) = arg else {
                continue;
            };
            let bounds: Vec<Type> = self
                .session
                .type_param(*original)
                .bounds
                .iter()
                .map(|bound| substitute(bound, &map))
                .collect();
            self.session.set_param_bounds(*fresh, bounds);
        }
        map
    }

    pub fn is_variable(&self, ty: &Type) -> Option<TypeParamId> {
        match ty {
            Type::Param { id, .. } if self.variables.contains_key(id) => Some(*id),
            _ => None,
        }
    }

    /// The type a variable is fixed to, if it is fixed.
    pub fn fixed_type(&self, id: TypeParamId) -> Option<Type> {
        self.variables.get(&id).and_then(|v| v.fixed.clone())
    }

    /// Whether the type mentions a variable that is not fixed yet.
    pub fn mentions_unfixed(&self, ty: &Type) -> bool {
        match ty {
            Type::Param { id, .. } => self.variables.get(id).is_some_and(|v| v.fixed.is_none()),
            Type::Class { args, .. } => args.iter().any(|arg| match arg {
                TypeArg::Type(_, inner) => self.mentions_unfixed(inner),
                TypeArg::Star => false,
            }),
            Type::Flexible(lower, upper) => {
                self.mentions_unfixed(lower) || self.mentions_unfixed(upper)
            }
            Type::Error => false,
        }
    }

    /// The variables mentioned by a type.
    pub fn variables_in(&self, ty: &Type, out: &mut Vec<TypeParamId>) {
        match ty {
            Type::Param { id, .. } if self.variables.contains_key(id) => {
                if !out.contains(id) {
                    out.push(*id);
                }
            }
            Type::Class { args, .. } => {
                for arg in args {
                    if let TypeArg::Type(_, inner) = arg {
                        self.variables_in(inner, out);
                    }
                }
            }
            Type::Flexible(lower, upper) => {
                self.variables_in(lower, out);
                self.variables_in(upper, out);
            }
            _ => {}
        }
    }

    /// Adds `sub <: sup`; `false` if it cannot hold.
    pub fn add_subtype(&mut self, sub: &Type, sup: &Type) -> Result<bool, String> {
        let sub = self.apply(sub);
        let sup = self.apply(sup);
        if matches!(sub, Type::Error) || matches!(sup, Type::Error) {
            return Ok(true);
        }
        if let Some(variable) = self.is_variable(&sup) {
            let bound = if sup.is_marked_nullable() {
                sub.clone().with_nullable(false)
            } else {
                sub.clone()
            };
            // A value must fit the variable's declared bounds that name no other variable (`C : Array<*>` of
            // `where C : Array<*>, C : R` rejects a `String`).
            if matches!(bound, Type::Class { .. }) {
                let declared = self.session.type_param(variable).bounds.clone();
                for declared in declared {
                    let declared = self.apply(&declared);
                    if !matches!(declared, Type::Class { .. }) {
                        continue;
                    }
                    if !self.mentions_unfixed(&declared) {
                        if !self.session.is_subtype(&bound, &declared)? {
                            return Ok(false);
                        }
                    } else {
                        // A bound that names other variables (`R : ClosedRange<T>` of `kotlin.ranges`' `R.contains`)
                        // is incorporated: the value's supertype's arguments constrain them (`T` becomes `Char`).
                        // Derived from kotlinc output (`CharRange`/`MutableList` receivers of `contains(x)`).
                        if !self.add_subtype(&bound.clone().with_nullable(false), &declared)? {
                            return Ok(false);
                        }
                    }
                }
            }
            // A value must also fit the variable's exact (equality) constraints that are known: a `ClosedRange<T>`
            // receiver fixes `T` to `Char`, so an `Any` argument does not take `T` (kotlinc picks the `Iterable`
            // extension of `CharRange.contains(x)` for `x: Any`; derived from kotlinc output).
            let equal = self
                .variables
                .get(&variable)
                .map(|e| e.equal.clone())
                .unwrap_or_default();
            for equal in equal {
                let equal = self.apply(&equal);
                if !self.mentions_unfixed(&equal) && !self.session.is_subtype(&bound, &equal)? {
                    return Ok(false);
                }
            }
            let entry = self.variables.get_mut(&variable).ok_or_else(|| {
                format!("inference variable {variable:?} is not there (row 15r44c7f)")
            })?;
            if !entry.lower.contains(&bound) {
                entry.lower.push(bound);
            }
            return Ok(true);
        }
        if let Some(variable) = self.is_variable(&sub) {
            if sub.is_marked_nullable()
                && !sup.is_marked_nullable()
                && !matches!(sup, Type::Flexible(..))
            {
                return Ok(false);
            }
            let entry = self.variables.get_mut(&variable).ok_or_else(|| {
                format!("inference variable {variable:?} is not there (row 15r44c7f)")
            })?;
            let bound = sup.clone();
            if !entry.upper.contains(&bound) {
                entry.upper.push(bound);
            }
            return Ok(true);
        }
        match (&sub, &sup) {
            // A flexible value bounds a variable that is the lower part of a flexible type
            // (`Callable { it.call() }` gives `V!` the flexible `T!`): the variable keeps the flexibility.
            (Type::Flexible(..), Type::Flexible(sup_lower, _))
                if self.is_variable(sup_lower).is_some() =>
            {
                return self.add_subtype(&sub, &sup_lower.clone());
            }
            (Type::Flexible(lower, _), _) => return self.add_subtype(&lower.clone(), &sup),
            (_, Type::Flexible(_, upper)) => return self.add_subtype(&sub, &upper.clone()),
            _ => {}
        }
        if is_nothing(&sub) {
            return Ok(!sub.is_marked_nullable() || sup.is_marked_nullable());
        }
        if sub.is_marked_nullable() && !sup.is_marked_nullable() {
            return Ok(false);
        }
        let Type::Class { id, args, .. } = &sup else {
            if !self.mentions_unfixed(&sub) && !self.mentions_unfixed(&sup) {
                return self.session.is_subtype(&sub, &sup);
            }
            return Ok(sub.clone().with_nullable(false) == sup.clone().with_nullable(false));
        };
        if id.package == "kotlin" && id.relative == "Any" {
            return Ok(true);
        }
        let Some(found) = self
            .session
            .supertype_of_class(&sub.clone().with_nullable(false), id)?
        else {
            return Ok(false);
        };
        let Some(class) = self.session.class(id)? else {
            return Ok(true);
        };
        let found_args = found.args().to_vec();
        for (index, (have, want)) in found_args.iter().zip(args).enumerate() {
            let declared = class
                .type_params
                .get(index)
                .map(|p| self.session.type_param(*p).variance)
                .unwrap_or(Variance::Invariant);
            let (want_variance, want_type) = match want {
                TypeArg::Star => continue,
                TypeArg::Type(variance, ty) => (*variance, ty.clone()),
            };
            let (have_variance, have_type) = match have {
                TypeArg::Star => (Variance::Out, Type::nullable_any()),
                TypeArg::Type(variance, ty) => (*variance, ty.clone()),
            };
            let variance = if declared == Variance::Invariant {
                want_variance
            } else {
                declared
            };
            let ok = match variance {
                Variance::Out => self.add_subtype(&have_type, &want_type)?,
                Variance::In => self.add_subtype(&want_type, &have_type)?,
                Variance::Invariant => {
                    if have_variance != Variance::Invariant && declared == Variance::Invariant {
                        // A projected argument only fits a projection.
                        self.add_subtype(&have_type, &want_type)?
                    } else {
                        self.add_equal(&have_type, &want_type)?
                    }
                }
            };
            if !ok {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn add_equal(&mut self, left: &Type, right: &Type) -> Result<bool, String> {
        let left = self.apply(left);
        let right = self.apply(right);
        // `Error` accepts any type and bounds nothing, as in `add_subtype`.
        if matches!(left, Type::Error) || matches!(right, Type::Error) {
            return Ok(true);
        }
        // A nullable variable (`T?`) is not an equality bound: `T? == X` is two subtype bounds, so a flexible
        // `X` gives the variable its lower part, not the flexible type (`Locale!?` gives `Locale`). Kotlin:
        // compiler/resolution.common/src/org/jetbrains/kotlin/resolve/calls/inference/components/ConstraintInjector.kt:addInitialEqualityConstraint
        // (`!typeVariable.isRigidType() || typeVariable.isMarkedNullable()` goes through `addInitialEqualityConstraintThroughSubtyping`).
        let nullable_variable = (self.is_variable(&right).is_some() && right.is_marked_nullable())
            || (self.is_variable(&left).is_some() && left.is_marked_nullable());
        if nullable_variable {
            return Ok(self.add_subtype(&left, &right)? && self.add_subtype(&right, &left)?);
        }
        if let Some(variable) = self.is_variable(&right) {
            let entry = self.variables.get_mut(&variable).ok_or_else(|| {
                format!("inference variable {variable:?} is not there (row 15r44c7f)")
            })?;
            if !entry.equal.contains(&left) {
                entry.equal.push(left.clone());
            }
            return Ok(true);
        }
        if let Some(variable) = self.is_variable(&left) {
            let entry = self.variables.get_mut(&variable).ok_or_else(|| {
                format!("inference variable {variable:?} is not there (row 15r44c7f)")
            })?;
            if !entry.equal.contains(&right) {
                entry.equal.push(right.clone());
            }
            return Ok(true);
        }
        Ok(self.add_subtype(&left, &right)? && self.add_subtype(&right, &left)?)
    }

    /// The type with the fixed variables replaced by their types.
    pub fn apply(&self, ty: &Type) -> Type {
        let map: HashMap<TypeParamId, TypeArg> = self
            .variables
            .iter()
            .filter_map(|(id, variable)| {
                variable
                    .fixed
                    .as_ref()
                    .map(|fixed| (*id, TypeArg::Type(Variance::Invariant, fixed.clone())))
            })
            .collect();
        if map.is_empty() {
            ty.clone()
        } else {
            substitute(ty, &map)
        }
    }

    /// The type with each variable that is not fixed replaced by `Error`: the expected type of a nested call that
    /// the call's other arguments only bound from below (`Pair<K, V>` of `mapOf(1 to "a", "b" to 2)`, where the
    /// inner `to` would take `V` itself as its `B`).
    pub fn without_unfixed(&self, ty: &Type) -> Type {
        let map: HashMap<TypeParamId, TypeArg> = self
            .variables
            .iter()
            .filter(|(_, variable)| variable.fixed.is_none())
            .map(|(id, _)| (*id, TypeArg::Type(Variance::Invariant, Type::Error)))
            .collect();
        substitute(&self.apply(ty), &map)
    }

    /// The lower bounds of a variable, as far as they are known (unfixed variables are kept as they are).
    pub fn lower_bounds(&self, variable: TypeParamId) -> Vec<Type> {
        self.variables
            .get(&variable)
            .map(|state| state.lower.iter().map(|ty| self.apply(ty)).collect())
            .unwrap_or_default()
    }

    /// The upper bound of a variable that has no other bound yet, when it names no open variable.
    pub fn proper_upper_bound(&self, variable: TypeParamId) -> Option<Type> {
        let state = self.variables.get(&variable)?;
        if state.fixed.is_some() || !state.equal.is_empty() || !state.lower.is_empty() {
            return None;
        }
        state
            .upper
            .iter()
            .map(|ty| self.apply(ty))
            .find(|ty| !self.mentions_unfixed(ty) && !matches!(ty, Type::Error))
    }

    /// The equality bound of a variable that has no other bound yet, when it names no open variable
    /// (`T` of `MutableList<T>` against an expected `MutableList<(Int) -> Int>`).
    pub fn proper_equal_bound(&self, variable: TypeParamId) -> Option<Type> {
        let state = self.variables.get(&variable)?;
        if state.fixed.is_some() || !state.lower.is_empty() {
            return None;
        }
        state
            .equal
            .iter()
            .map(|ty| self.apply(ty))
            .find(|ty| !self.mentions_unfixed(ty) && !matches!(ty, Type::Error))
    }

    /// Fixes a variable from its bounds.
    pub fn fix(&mut self, variable: TypeParamId) -> Result<Type, String> {
        if let Some(fixed) = self.variables.get(&variable).and_then(|v| v.fixed.clone()) {
            return Ok(fixed);
        }
        let state = self.variables.get(&variable).cloned().unwrap_or_default();
        let concrete = |types: &[Type], this: &Self| -> Vec<Type> {
            types
                .iter()
                .map(|ty| this.apply(ty))
                .filter(|ty| !this.mentions_unfixed(ty))
                .collect()
        };
        let equal = concrete(&state.equal, self);
        let lower = concrete(&state.lower, self);
        let upper = concrete(&state.upper, self);
        let mut fitted_intersection = false;
        let result = if let Some(first) = equal.first() {
            first.clone()
        } else if !lower.is_empty() {
            // Several least common supertypes: kotlinc's intersection, which erases to `Object`; rmt has no
            // intersection types, so `Any` stands for it when nothing above fits it.
            let intersection = self.session.is_interface_intersection(&lower)?;
            let common = if intersection {
                Type::simple(crate::types::kotlin("Any"))
                    .with_nullable(lower.iter().any(|ty| ty.is_marked_nullable()))
            } else {
                self.session.common_supertype(&lower)?
            };
            // The common supertype of the lower bounds may be a class that no upper bound allows (`String`
            // and `StringBuilder` have `Comparable<*>` and `CharSequence` in common, and an expected
            // `List<CharSequence>` is the upper bound): an upper bound that every lower bound fits is the
            // result then.
            let mut fitting = None;
            // A lower bound of `Nothing?` (a `null` argument) says nothing about the result: the upper bound does, as
            // kotlinc fixes `val v: Int? = tryOr(null) { abort() }` to the expected `Int?` (measured with kotlinc 2.4.21,
            // fixture `keepnothing15u49aba`). A non-null `Nothing` lower bound (a lambda that throws, `BD({ throw }, ..)`
            // in `nothingclass15g7w`) keeps its fixing.
            // With no upper bound either, and a diverging lambda among the lower bounds (`println(tryOr(null) { abort() })`),
            // kotlinc fixes it to the declared bound `Any?` (measured with kotlinc 2.4.21, fixture `trynothing15u49abaa`: the
            // lambda is `()Ljava/lang/Object;`). A `null` alone (`listOf("b" to null)`, fixture `initcastline15s3`) keeps `Nothing?`.
            let diverging = lower
                .iter()
                .any(|ty| crate::relations::is_nothing(ty) && !ty.is_marked_nullable());
            if crate::relations::is_nothing(&common) && common.is_marked_nullable() {
                fitting = if upper.is_empty() {
                    if diverging {
                        let declared = state
                            .original
                            .and_then(|original| {
                                self.session.type_param(original).bounds.first().cloned()
                            })
                            .unwrap_or_else(Type::nullable_any);
                        Some(self.apply(&declared))
                    } else {
                        None
                    }
                } else {
                    upper
                        .iter()
                        .find(|bound| !bound.is_class(&crate::types::kotlin("Any")))
                        .or(upper.first())
                        .cloned()
                };
            } else if !upper.is_empty() {
                let mut is_upper = false;
                for bound in &upper {
                    if self.session.is_subtype(&common, bound)? {
                        is_upper = true;
                        break;
                    }
                }
                if !is_upper {
                    for bound in &upper {
                        let mut all = true;
                        for low in &lower {
                            if !self.session.is_subtype(low, bound)? {
                                all = false;
                                break;
                            }
                        }
                        if all {
                            fitting = Some(bound.clone());
                            break;
                        }
                    }
                }
            }
            if intersection && fitting.is_none() {
                self.approximated = true;
            }
            fitted_intersection = intersection && fitting.is_some() && self.argument_position;
            fitting.unwrap_or(common)
        } else if let Some(first) = upper
            .iter()
            .find(|ty| !ty.is_class(&crate::types::kotlin("Any")))
        {
            first.clone()
        } else if let Some(first) = upper.first() {
            first.clone()
        } else {
            self.fell_back = true;
            let bound = state
                .original
                .and_then(|original| self.session.type_param(original).bounds.first().cloned())
                .unwrap_or_else(Type::nullable_any);
            self.apply(&bound)
        };
        if let Some(entry) = self.variables.get_mut(&variable) {
            entry.fixed = Some(result.clone());
            entry.intersection = fitted_intersection;
        }
        // An upper bound that names another variable (`C : R` of `where C : CharSequence, C : R`) gives that
        // variable the fixed type as a lower bound.
        let bounds = self.session.type_param(variable).bounds.clone();
        for bound in &bounds {
            if self.mentions_unfixed(&self.apply(bound)) {
                self.add_subtype(&result, bound)?;
            }
        }
        Ok(result)
    }

    /// Whether a variable was fixed without any constraint (to its declared bound): the call's type
    /// then depends on a context the call was checked without.
    /// Whether a variable has an equality bound (from the expected type of the call), which fixes it.
    pub fn has_equal_bound(&self, variable: TypeParamId) -> bool {
        self.variables
            .get(&variable)
            .is_some_and(|v| v.fixed.is_none() && !v.equal.is_empty())
    }

    pub fn fell_back(&self) -> bool {
        self.fell_back
    }

    /// Whether a variable took the approximated intersection `Any` (see `approximated`).
    pub fn approximated(&self) -> bool {
        self.approximated
    }

    /// The element type of a vararg parameter for its array. kotlinc's backend approximates an intersection
    /// to the common supertype of its components, `Any` for `Number & Comparable<*>` and for `A & J` (no
    /// class in common), so a variable fixed to an intersection that an upper bound fitted still has
    /// `Object` elements. Kotlin: compiler/resolution.common/src/org/jetbrains/kotlin/types/AbstractTypeApproximator.kt:approximateIntersectionType
    /// (`FrontendToBackendTypesApproximation` in TypeApproximatorConfiguration.kt uses `TO_COMMON_SUPERTYPE`:
    /// `commonSuperType` of the components). Measured with kotlinc 2.4.21, fixture `intervararg15u35e1`:
    /// `sumAll(listOf(1, 2.5f, 3L))` is `anewarray Object`.
    pub fn vararg_element(&self, declared: &Type) -> Type {
        let applied = self.apply(declared);
        if let Type::Param { id, .. } = declared
            && self.variables.get(id).is_some_and(|v| v.intersection)
        {
            return Type::simple(crate::types::kotlin("Any"))
                .with_nullable(applied.is_marked_nullable());
        }
        applied
    }

    /// Whether a variable is fixed or has some bound.
    pub fn has_bounds(&self, variable: TypeParamId) -> bool {
        self.variables.get(&variable).is_some_and(|v| {
            v.fixed.is_some() || !v.lower.is_empty() || !v.upper.is_empty() || !v.equal.is_empty()
        })
    }

    /// Whether a variable has an upper bound (from an expected type, or a declared bound).
    pub fn has_upper_bound(&self, variable: TypeParamId) -> bool {
        self.variables
            .get(&variable)
            .is_some_and(|v| !v.upper.is_empty())
    }

    /// Fixes a variable if it has some bound; a variable without any is left open.
    pub fn fix_if_constrained(&mut self, variable: TypeParamId) -> Result<(), String> {
        let constrained = self
            .variables
            .get(&variable)
            .is_some_and(|v| !v.lower.is_empty() || !v.upper.is_empty() || !v.equal.is_empty());
        if constrained {
            self.fix(variable)?;
        }
        Ok(())
    }

    /// The variables that have some bound now.
    pub fn bounded_variables(&self) -> Vec<TypeParamId> {
        self.variables
            .keys()
            .filter(|id| self.has_bounds(**id))
            .copied()
            .collect()
    }

    /// Fixes a variable that has an equality or an upper bound; a variable with only lower bounds stays open,
    /// as kotlinc keeps it while a later nested call adds its own lower bound (`mapOf("a" to 1, "b" to "x")`:
    /// `V` gets `Int` from the first pair and `String` from the second). Derived from kotlinc output (fixture
    /// `mapmixed15r44a1a7a3c`, the `Signature` of `mapOf`'s `Map<String, Object>`); upstream fixation order not read.
    pub fn fix_if_bounded(&mut self, variable: TypeParamId) -> Result<(), String> {
        let bounded = self
            .variables
            .get(&variable)
            .is_some_and(|v| !v.upper.is_empty() || !v.equal.is_empty());
        if bounded {
            self.fix(variable)?;
        }
        Ok(())
    }

    /// Fixes a variable whose bounds are being read (a lambda's input). The variables whose declared
    /// bound names it are fixed first when they are constrained: their fixed type then bounds it
    /// (`reduce<S, T : S>` on a `List<Int>`: `T` is `Int` from the receiver, so `Int` bounds `S`).
    /// Derived from kotlinc output (`reduce`'s `S` is `Int`, fixture `reduce15u17`); the upstream fixation
    /// order was not read for this rule.
    pub fn fix_with_dependents(&mut self, variable: TypeParamId) -> Result<(), String> {
        let mut dependents = Vec::new();
        for other in self.order.clone() {
            if other == variable || self.fixed_type(other).is_some() {
                continue;
            }
            let mut named = Vec::new();
            for bound in self.session.type_param(other).bounds.clone() {
                self.variables_in(&bound, &mut named);
            }
            if named.contains(&variable) {
                dependents.push(other);
            }
        }
        for other in dependents {
            self.fix_if_constrained(other)?;
        }
        self.fix(variable)?;
        Ok(())
    }

    /// Fixes every variable that is not fixed yet, in the order they were made.
    pub fn fix_all(&mut self) -> Result<(), String> {
        for variable in self.order.clone() {
            self.fix(variable)?;
        }
        Ok(())
    }

    /// The fixed type of each variable, for substitution into the callee's signature.
    pub fn solution(&self) -> HashMap<TypeParamId, TypeArg> {
        self.variables
            .iter()
            .map(|(id, variable)| {
                (
                    *id,
                    TypeArg::Type(
                        Variance::Invariant,
                        variable.fixed.clone().unwrap_or(Type::Error),
                    ),
                )
            })
            .collect()
    }

    /// The fixed types of the callee's type parameters, in order.
    pub fn type_arguments(
        &self,
        params: &[TypeParamId],
        map: &HashMap<TypeParamId, TypeArg>,
    ) -> Vec<Type> {
        params
            .iter()
            .map(|param| match map.get(param) {
                Some(TypeArg::Type(_, ty)) => self.apply(ty),
                _ => Type::Error,
            })
            .collect()
    }
}
