use super::*;

/// Loads the cell of a captured shared local of an anonymous object (`aload_0; getfield $name`),
/// if the local is one; returns the cell's descriptor.
pub(super) fn load_captured_cell<'a>(
    code: &mut Code<'a>,
    id: LocalId,
) -> Result<Option<String>, String> {
    if code.slots.contains_key(&id) {
        return Ok(None);
    }
    let Some((name, cell)) = code.captured_fields.get(&id).cloned() else {
        return Ok(None);
    };
    if !is_cell(&cell) {
        return Ok(None);
    }
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(op::GETFIELD, this_class, name, cell.clone()));
    Ok(Some(cell))
}

/// The local of a `!!` of a primitive whose operand is a `Ref.ObjectRef` cell (a captured or shared `Int?`, `Long?`,
/// ...): the local itself, or the local smart cast by a `TypeOp`. `None` for any other operand.
pub(super) fn object_cell_operand(code: &Code<'_>, operand: &Expr<'_>) -> Option<LocalId> {
    let id = match operand {
        Expr::GetLocal { id, .. } => *id,
        Expr::TypeOp {
            operator: kt_front::fir::TypeOperator::SmartCast,
            operand,
            ..
        } => match operand.as_ref() {
            Expr::GetLocal { id, .. } => *id,
            _ => return None,
        },
        _ => return None,
    };
    if code.lateinit_locals.contains(&id)
        || code
            .backing_field
            .as_ref()
            .is_some_and(|field| field.local == id)
    {
        return None;
    }
    let object_cell = |cell: &str| cell == "Lkotlin/jvm/internal/Ref$ObjectRef;";
    let shared = code.shared_locals.contains(&id)
        && code
            .slots
            .get(&id)
            .is_some_and(|(_, cell)| object_cell(cell));
    let captured = !code.slots.contains_key(&id)
        && code
            .captured_fields
            .get(&id)
            .is_some_and(|(_, cell)| object_cell(cell));
    (shared || captured).then_some(id)
}

/// Reads the `element` of the `ObjectRef` cell of a local found by `object_cell_operand`, with no cast to the
/// local's type: the `Object` is checked by the `!!`, then read as the primitive (row 15r44g1a).
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:getSharedValue
pub(super) fn read_object_cell<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        code.load(&cell, slot);
        return read_cell_element(code, &cell, None);
    }
    let cell = load_captured_cell(code, id)?
        .ok_or_else(|| "a captured nullable primitive outside its object".to_owned())?;
    read_cell_element(code, &cell, None)
}

/// Stores into a shared local: `aload` of its cell, the value, then `putfield element`.
// Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/JvmSharedVariablesManager.kt:setSharedValue
pub(super) fn store_shared<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    slot: u16,
    cell: &str,
    value: &Expr<'a>,
) -> Result<(), String> {
    code.load(cell, slot);
    store_element(code, facades, cell, value)
}

/// The value of a store into a cell's `element`, as it is stored: a primitive into an `Object` element is
/// boxed (`Integer.valueOf` for `Int?`, as kotlinc does); a `boolean`, `char`, `short` or `byte` value is an
/// `int` on the stack. Any other kind is an error naming the row.
pub(super) fn stored_value<'a>(
    code: &mut Code<'a>,
    pushed: String,
    element: &str,
    what: &str,
    row: &str,
) -> Result<String, String> {
    if element == OBJECT_DESCRIPTOR && !pushed.starts_with('L') {
        return Ok(crate::lambda::box_value(code, &pushed));
    }
    let int_like = matches!(element, "Z" | "S" | "B" | "C") && pushed == "I";
    if pushed != element && !int_like && !(element.starts_with('L') && pushed.starts_with('L')) {
        return Err(format!(
            "{what} of {pushed} to a cell of {element} is not lowered yet ({row})"
        ));
    }
    Ok(pushed)
}

/// Stores into the cell on the stack: the value, then `putfield element`.
pub(super) fn store_element<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    cell: &str,
    value: &Expr<'a>,
) -> Result<(), String> {
    let (class, element) = cell_element(cell);
    let pushed = expression(code, facades, value)?;
    stored_value(
        code,
        pushed,
        &element,
        "an assignment to a shared local",
        "row 15r44g1",
    )?;
    code.insn(Insn::Field(
        op::PUTFIELD,
        class,
        "element".to_owned(),
        element,
    ));
    Ok(())
}

/// The slot and descriptor of a value class over a primitive that a lambda parameter holds, read as its box (not
/// unboxed at each use; `lambda.rs`, `value_class_locals`). `None` for any other expression.
pub(super) fn lambda_box_local(code: &Code<'_>, expr: &Expr<'_>) -> Option<(u16, String)> {
    let Expr::GetLocal { id, .. } = expr else {
        return None;
    };
    if !code.value_class_locals.contains_key(id)
        || code.shared_locals.contains(id)
        || code.lateinit_locals.contains(id)
    {
        return None;
    }
    code.slots.get(id).cloned()
}

/// Pushes the box of a lambda's value class parameter (see `lambda_box_local`) and returns its descriptor.
pub(super) fn push_lambda_box(code: &mut Code<'_>, expr: &Expr<'_>) -> String {
    let (slot, descriptor) = lambda_box_local(code, expr).unwrap_or_default();
    code.load(&descriptor, slot);
    descriptor
}

pub fn load_local<'a>(code: &mut Code<'a>, id: LocalId) -> Result<String, String> {
    if code.lateinit_locals.contains(&id) {
        if code.shared_locals.contains(&id)
            && let Some((slot, cell)) = code.slots.get(&id).cloned()
        {
            return read_shared_lateinit(code, id, slot, &cell);
        }
        return read_lateinit(code, id);
    }
    if code.shared_locals.contains(&id)
        && let Some((slot, cell)) = code.slots.get(&id).cloned()
    {
        return load_shared(code, id, slot, &cell);
    }
    if let Some(cell) = load_captured_cell(code, id)? {
        let declared = code.captured_types.get(&id).cloned();
        return read_cell_element(code, &cell, declared);
    }
    if id == STACKED {
        let descriptor = code
            .stacked
            .take()
            .ok_or_else(|| "a receiver on the stack is missing".to_owned())?;
        if let Some((slot, temp)) = code.stacked_temp.take() {
            code.load(&temp, slot);
        }
        return Ok(descriptor);
    }
    if let Some((slot, descriptor)) = code.slots.get(&id).cloned() {
        // A `Unit` local whose initializer pushed nothing (`val r = run { Unit }`) holds the `Unit` object, read as
        // `aload` of it (derived from kotlinc output, probe `r19q5b`).
        if descriptor == "V" && code.types.get(&id).is_some_and(is_unit) {
            code.load(UNIT_OBJECT, slot);
            return Ok(UNIT_OBJECT.to_owned());
        }
        code.load(&descriptor, slot);
        if let Some(underlying) = code.value_class_locals.get(&id).cloned() {
            // A platform value class parameter (`Cents!` of a SAM's function value) is checked before its unboxing, once
            // per slot (`aload_0; checkNotNull; aload_0; unbox-impl`; derived from kotlinc output, probe a1).
            if code.platform_parameters.contains(&id) {
                check_platform_slot(code);
            }
            // Unboxed at each use by the class's `unbox-impl` (`aload_0; invokevirtual Qty.unbox-impl()I`, as kotlinc reads
            // a value class parameter of a lambda; derived from kotlinc output, probe `gp_qty`).
            let class = descriptor[1..descriptor.len() - 1].to_owned();
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                class,
                "unbox-impl".to_owned(),
                format!("(){underlying}"),
                false,
            ));
            return Ok(underlying);
        }
        if code.boxed_locals.contains(&id) {
            // A platform wrapper read as an object (a string template part: `StringBuilder.append(Object)`) is
            // not unboxed nor checked (derived from kotlinc output, fixture `sorteddestr15u37j1`, `"$k=$v"`).
            // The flag stays set: the caller's tail (`expression_value`) reads and clears it.
            if code.keep_platform_wrapper && code.platform_parameters.contains(&id) {
                code.check_platform_load = false;
                return Ok(descriptor);
            }
            // Unboxed at each use, as kotlinc reads a boxed parameter (`Integer.intValue`). A platform wrapper
            // (a `SortedMap` loop's value) is checked first, once per slot (`aload; checkNotNull; aload; longValue`).
            if std::mem::take(&mut code.check_platform_load)
                && code.platform_parameters.contains(&id)
            {
                check_platform_slot(code);
            }
            let (method, primitive) = match descriptor.as_str() {
                "Ljava/lang/Integer;" => ("intValue", "I"),
                "Ljava/lang/Long;" => ("longValue", "J"),
                "Ljava/lang/Double;" => ("doubleValue", "D"),
                "Ljava/lang/Float;" => ("floatValue", "F"),
                "Ljava/lang/Byte;" => ("byteValue", "B"),
                "Ljava/lang/Short;" => ("shortValue", "S"),
                "Ljava/lang/Boolean;" => ("booleanValue", "Z"),
                "Ljava/lang/Character;" => ("charValue", "C"),
                other => return Ok(other.to_owned()),
            };
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                descriptor[1..descriptor.len() - 1].to_owned(),
                method.to_owned(),
                format!("(){primitive}"),
                false,
            ));
            return Ok(primitive.to_owned());
        }
        return Ok(descriptor);
    }
    let (name, descriptor) = code
        .captured_fields
        .get(&id)
        .cloned()
        .ok_or_else(|| "a local variable is not lowered yet (row 15u21a3)".to_owned())?;
    let this_class = code
        .this_class
        .clone()
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    let slot = code
        .this_slot
        .ok_or_else(|| "a captured local outside its object".to_owned())?;
    code.load(&format!("L{this_class};"), slot);
    code.insn(Insn::Field(
        op::GETFIELD,
        this_class,
        name,
        descriptor.clone(),
    ));
    Ok(descriptor)
}

/// Pushes the operand of a safe cast: the temporary that holds a computed operand, else the operand.
pub(super) fn push_safe_operand<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    operand: &Expr<'a>,
    temporary: &Option<(u16, String)>,
) -> Result<(), String> {
    match temporary {
        Some((slot, pushed)) => code.load(pushed, *slot),
        None => {
            expression(code, facades, operand)?;
        }
    }
    Ok(())
}

/// Whether a descriptor is a reference: a class or an array.
pub(super) fn is_reference(descriptor: &str) -> bool {
    descriptor.starts_with('L') || descriptor.starts_with('[')
}

/// The element descriptor and the `newarray` type code of a primitive array's class (`kotlin/ByteArray`).
pub(super) fn primitive_array_type(
    constructor: &FunctionSymbol<'_>,
) -> Option<(&'static str, i32)> {
    let Owner::Class(class) = &constructor.owner else {
        return None;
    };
    match class.internal_name().as_str() {
        "kotlin/ByteArray" => Some(("B", op::T_BYTE)),
        "kotlin/ShortArray" => Some(("S", op::T_SHORT)),
        "kotlin/IntArray" => Some(("I", op::T_INT)),
        "kotlin/LongArray" => Some(("J", op::T_LONG)),
        "kotlin/CharArray" => Some(("C", op::T_CHAR)),
        "kotlin/BooleanArray" => Some(("Z", op::T_BOOLEAN)),
        "kotlin/FloatArray" => Some(("F", op::T_FLOAT)),
        "kotlin/DoubleArray" => Some(("D", op::T_DOUBLE)),
        _ => None,
    }
}

/// Whether a constructor makes an array of a size and an `init` lambda: `Array(n) { }` or a primitive
/// array's `IntArray(n) { }`.
pub(super) fn is_array_constructor(constructor: &FunctionSymbol<'_>) -> bool {
    let Owner::Class(class) = &constructor.owner else {
        return false;
    };
    class.internal_name() == "kotlin/Array" || primitive_array_type(constructor).is_some()
}

/// The type arguments of a reference to a generic function, read from its function type (`KFunctionN<params..., R>`):
/// each type parameter must be the declared type of the one parameter or of the result. `None` when one is not
/// recovered this way.
pub(super) fn reference_type_args(function: &FunctionSymbol<'_>, ty: &Type) -> Option<Vec<Type>> {
    let Type::Class { args, .. } = ty else {
        return None;
    };
    let concrete: Vec<Type> = args
        .iter()
        .map(|arg| match arg {
            TypeArg::Type(_, ty) => ty.clone(),
            TypeArg::Star => Type::Error,
        })
        .collect();
    let (result, params) = concrete.split_last()?;
    if params.len() != function.params.len() || function.receiver.is_some() {
        return None;
    }
    function
        .type_params
        .iter()
        .map(|id| {
            let is =
                |declared: &Type| matches!(declared, Type::Param { id: other, .. } if other == id);
            let found = function
                .params
                .iter()
                .position(|p| is(&p.ty))
                .map(|index| params[index].clone())
                .or_else(|| is(&function.return_type).then(|| result.clone()));
            found.filter(|found| !matches!(found, Type::Error))
        })
        .collect()
}

/// The type `ty` of a generic function's declaration with its type parameters replaced by `type_args` (in the order of
/// `function.type_params`).
pub(super) fn substitute_reference(
    ty: &Type,
    function: &FunctionSymbol<'_>,
    type_args: &[Type],
) -> Type {
    let map: HashMap<TypeParamId, TypeArg> = function
        .type_params
        .iter()
        .zip(type_args)
        .map(|(id, argument)| (*id, TypeArg::Type(Variance::Invariant, argument.clone())))
        .collect();
    kt_front::session::substitute(ty, &map)
}

/// Reads the `init` of an array constructor. A reference to a library or `inline` function, a bound reference whose
/// receiver is not a stable non-null local, a `var` function value, a nullable or captured `Function1` are refused,
/// with the row each belongs to.
pub(super) fn array_init<'a, 'b>(
    argument: &'b Argument<'a>,
    code: &Code<'a>,
) -> Result<ArrayInit<'a, 'b>, String> {
    match argument {
        Argument::Value(Expr::Lambda(lambda)) => Ok(ArrayInit::Lambda(lambda)),
        Argument::Value(Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: None,
            sam: None,
            ty,
            ..
        }) => {
            let function: &Rc<FunctionSymbol<'a>> = function;
            let is_int = |ty: &Type| -> Result<bool, String> { Ok(descriptor(ty)? == "I") };
            let extension = match &function.receiver {
                Some(receiver) => is_int(receiver)? && function.params.is_empty(),
                None => false,
            };
            // A library function and an `inline` one are inlined by kotlinc with their own line numbers and SMAP, not
            // lowered yet (row 15u1a1, probes `a1a` `abs` and `a1c` `inline fun`).
            // A library `@InlineOnly` function (`kotlin.math.abs`) is called directly too: kotlinc inlines its body
            // with no line entries of its own (see `Code::array_init_library_call`).
            let library_inline =
                function.flags.inline && !matches!(function.origin, Origin::Source { .. });
            // A generic `inline` function of this module (`inline fun <T> gi(i: T): T`) is expanded with the type
            // arguments the reference's function type gives (`::gi` as `(Int) -> Int`); each type parameter must be
            // the parameter's or the result's type (derived from kotlinc output, probe `g3`; `::gi<Int>` is a syntax
            // error in this position, and `inline fun <T> gi(i: Int): Int` fails to infer T).
            let generic = !function.type_params.is_empty();
            let type_args = if generic {
                reference_type_args(function, ty)
            } else {
                Some(Vec::new())
            };
            let generic_inline = generic
                && function.flags.inline
                && matches!(function.origin, Origin::Source { .. })
                && function.receiver.is_none();
            let param_ty = type_args.as_ref().and_then(|args| {
                function
                    .params
                    .first()
                    .map(|p| substitute_reference(&p.ty, function, args))
            });
            let direct = matches!(function.owner, Owner::Package { .. })
                && (library_inline
                    || matches!(function.origin, Origin::Source { .. }))
                && type_args.is_some()
                && (!generic || generic_inline)
                && (extension
                    || (function.receiver.is_none()
                        && function.params.len() == 1
                        && match &param_ty {
                            Some(param) => is_int(param)?,
                            None => false,
                        }));
            if !direct {
                // A library function is inlined by kotlinc with its own increment line (row 15u1a1a); an `inline`
                // function with its SMAP and body line (row 15u1a1b).
                let row = if !matches!(function.origin, Origin::Source { .. }) {
                    "15u1a1a"
                } else if function.flags.inline && function.type_params.is_empty() {
                    "15u1a1b"
                } else if function.flags.inline {
                    "15u1a1ba"
                } else {
                    "15u1a1"
                };
                return Err(format!(
                    "an array constructor with a reference to {} is not lowered yet (row {row})",
                    function.name
                ));
            }
            let descriptor = function_descriptor(function)?;
            if descriptor.ends_with(")V") {
                return Err(format!(
                    "an array constructor with a reference to {} that returns Unit is not lowered yet (row 15u1b)",
                    function.name
                ));
            }
            Ok(ArrayInit::Function(
                Rc::clone(function),
                extension,
                type_args.unwrap_or_default(),
            ))
        }
        Argument::Value(
            value @ Expr::GetLocal {
                id,
                ty: Type::Class {
                    id: class,
                    nullable: false,
                    ..
                },
                ..
            },
        ) if *id != STACKED
            && class.internal_name() == "kotlin/Function1"
            && code.slots.contains_key(id)
            && !code.shared_locals.contains(id)
            && !code.var_locals.contains(id) =>
        {
            Ok(ArrayInit::Value(value))
        }
        // A bound reference (`bx::f`) is a member call on its receiver, read in place (derived from kotlinc output,
        // `aload_0; iload; invokevirtual Box.f`). A receiver that is not a stable non-null local is not lowered yet.
        Argument::Value(Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            sam: None,
            ..
        }) if matches!(
            &**receiver,
            Expr::GetLocal { id, ty: Type::Class { nullable: false, .. }, .. }
                if *id != STACKED
                    && code.slots.contains_key(id)
                    && !code.shared_locals.contains(id)
                    && !code.var_locals.contains(id)
        ) && matches!(function.owner, Owner::Class(_))
            // A private member of another class (an outer class, from a nested one) is called through its owner's
            // `access$f` (row 15u1a3bb); the call path requests it (`call_member`).
            && (function.visibility == kt_front::symbols::Visibility::Public
                || function.visibility == kt_front::symbols::Visibility::Private)
            && matches!(function.origin, Origin::Source { .. })
            && !function.flags.inline
            && function.type_params.is_empty()
            && function.receiver.is_none()
            && function.params.len() == 1
            && descriptor(&function.params[0].ty)? == "I" =>
        {
            Ok(ArrayInit::Bound(Rc::clone(function), receiver.clone(), true))
        }
        // A bound reference whose receiver is a `var` local, captured (its `Ref` cell is read through `element`, probe
        // `a2`) or not, or computed, not nullable: copied to a temporary once, before the loop (see `ArrayInit::Bound`).
        // A private member of the outer class is called through its `access$f` (`Array(3, Box(4)::f)` in `Box.Inner`,
        // derived from kotlinc output, probe `a3`: `invokestatic Box.access$f(LBox;I)I`).
        Argument::Value(Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            sam: None,
            ..
        }) if matches!(receiver.ty(), Type::Class { nullable: false, .. })
            && match &**receiver {
                Expr::GetLocal { id, .. } => {
                    *id != STACKED
                        && code.slots.contains_key(id)
                        && (code.shared_locals.contains(id) || code.var_locals.contains(id))
                }
                Expr::This { .. } => false,
                _ => true,
            }
            && matches!(function.owner, Owner::Class(_))
            && matches!(function.visibility, kt_front::symbols::Visibility::Public | kt_front::symbols::Visibility::Private)
            && matches!(function.origin, Origin::Source { .. })
            && !function.flags.inline
            && function.type_params.is_empty()
            && function.receiver.is_none()
            && function.params.len() == 1
            && descriptor(&function.params[0].ty)? == "I" =>
        {
            Ok(ArrayInit::Bound(Rc::clone(function), receiver.clone(), false))
        }
        // `this::f` of a private member of the class being lowered: `aload_0; iload; invokespecial f` (derived from
        // kotlinc output, probe `c2`), read in place like a stable local receiver.
        Argument::Value(Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            bound: Some(receiver),
            sam: None,
            ..
        }) if matches!(&**receiver, Expr::This { ty: Type::Class { nullable: false, .. }, .. })
            && matches!(function.owner, Owner::Class(_))
            && (function.visibility == kt_front::symbols::Visibility::Public
                || (function.visibility == kt_front::symbols::Visibility::Private
                    && matches!(&function.owner, Owner::Class(class) if class.internal_name() == code.owner)))
            && matches!(function.origin, Origin::Source { .. })
            && !function.flags.inline
            && function.type_params.is_empty()
            && function.receiver.is_none()
            && function.params.len() == 1
            && descriptor(&function.params[0].ty)? == "I" =>
        {
            Ok(ArrayInit::Bound(Rc::clone(function), receiver.clone(), true))
        }
        // A bound reference whose receiver is a captured or nullable local, or whose member is not a plain one.
        Argument::Value(Expr::CallableReference { bound: Some(_), .. }) => Err(
            "an array constructor with a bound reference is not lowered yet (row 15u1a3b)".to_owned(),
        ),
        // A `var` function value is copied to a temporary once, before the loop, as kotlinc does (derived from kotlinc
        // output, `Array(3, f)` with `var f = ::sq`: `aload_0; astore 4` after the array is created). A captured
        // `var` is refused (row 15u1a2a).
        Argument::Value(
            value @ Expr::GetLocal {
                id,
                ty: Type::Class {
                    id: class,
                    nullable: false,
                    ..
                },
                ..
            },
        ) if *id != STACKED
            && class.internal_name() == "kotlin/Function1"
            && code.slots.contains_key(id)
            && (code.shared_locals.contains(id) || code.var_locals.contains(id)) =>
        {
            Ok(ArrayInit::Value(value))
        }
        Argument::Value(Expr::GetLocal { id, .. }) if code.var_locals.contains(id) => Err(
            "an array constructor with a captured or nullable `var` function value is not lowered yet (row 15u1a2a)"
                .to_owned(),
        ),
        // A function value that is not a local is computed once, before the loop (derived from kotlinc output,
        // `Array(3, makeF())` is `invokestatic makeF; astore` after the array is created).
        Argument::Value(value)
            if !matches!(
                value,
                Expr::GetLocal { .. } | Expr::Lambda(_) | Expr::CallableReference { .. }
            ) && matches!(value.ty(), Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Function1") =>
        {
            Ok(ArrayInit::Value(value))
        }
        _ => Err(
            "an array constructor with a function value that is not a local is not lowered yet (row 15u1a2)"
                .to_owned(),
        ),
    }
}

/// The descriptor of an array whose element is a type parameter that is reified, and the name of its
/// `reifiedOperationMarker` when the function is compiled on its own (`None` where it is inlined). An array of a
/// type parameter that is not reified is refused (row 15u1b1). `nullable` is `arrayOfNulls<T>`, whose marker names
/// the nullable `T?`. Derived from kotlinc output (`mk(n, x)` has `iconst_0; ldc "T"` before `anewarray Object`,
/// `arrayOfNulls<T>` has `ldc "T?"`).
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
pub(super) fn reified_array(
    code: &Code<'_>,
    facades: &Module<'_>,
    ty: &Type,
    nullable: bool,
) -> Result<(String, Option<String>), String> {
    let mut array = descriptor(ty)?;
    if !mentions_type_parameter(ty) {
        return Ok((array, None));
    }
    let Some((param, depth)) = reified_leaf(ty) else {
        return Err(format!(
            "an array of {array} is not lowered yet (row 15u1b1)"
        ));
    };
    match reified_operand(code, facades, param) {
        // The marker names the element: `Array<Array<T>>` is `anewarray [Object` with `ldc "[T"` (the element is
        // `Array<T>`, one `[` in front of `T`), and `Array<T>` is `ldc "T"`. The erased descriptor keeps `depth`
        // `[` in front of `Object`.
        Some(ReifiedOperand::Marker(name)) => {
            if nullable && depth > 1 {
                return Err(format!(
                    "an arrayOfNulls of an array of {array} is not lowered yet (row 15u1b1ab)"
                ));
            }
            array = format!("{}Ljava/lang/Object;", "[".repeat(depth));
            Ok((
                array,
                Some(format!(
                    "{}{name}{}",
                    "[".repeat(depth.saturating_sub(1)),
                    if nullable { "?" } else { "" }
                )),
            ))
        }
        // Inlined, the array is `depth` `[` in front of the boxed class of the type argument.
        Some(ReifiedOperand::Bound(argument)) => {
            array = format!(
                "{}{}",
                "[".repeat(depth),
                crate::lambda::boxed(&descriptor(&argument)?)
            );
            Ok((array, None))
        }
        None => Err(format!(
            "an array of {array} with a type parameter that is not reified, or nested in another type, is not lowered yet (row 15u1b1)"
        )),
    }
}

/// The type parameter at the bottom of an array type, and the number of arrays around it (`Array<Array<T>>` is
/// `(T, 2)` and `Array<T>` is `(T, 1)`). `None` for an array of anything else.
// Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
pub(super) fn reified_leaf(ty: &Type) -> Option<(&Type, usize)> {
    match ty {
        Type::Param { .. } => Some((ty, 0)),
        Type::Class { id, args, .. } if id.internal_name() == "kotlin/Array" => {
            let [TypeArg::Type(_, inner)] = args.as_slice() else {
                return None;
            };
            reified_leaf(inner).map(|(param, depth)| (param, depth + 1))
        }
        _ => None,
    }
}

/// Whether a type has a type parameter anywhere in its arguments (`Array<Array<T>>` as well as `Array<T>`).
pub(super) fn mentions_type_parameter(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Class { args, .. } => args
            .iter()
            .any(|argument| matches!(argument, TypeArg::Type(_, inner) if mentions_type_parameter(inner))),
        _ => false,
    }
}

/// The `Array(n) { init }` and `IntArray(n) { init }` constructors, as kotlinc expands them: a counted loop
/// that stores the value of `init` at each index of a new array. A size that is a constant or a local is
/// read where it is needed; any other size is stored in a temporary first. The loop's index, the array and
/// the lambda's parameter (the index copied to a temporary) are temporaries of the expression. The value is
/// boxed for a reference element. Derived from kotlinc output (`Array(3) { it * 2 }` is `anewarray Integer`,
/// `iconst_3`, a `while` over `i < 3` with `i` copied to a temporary, and `Integer.valueOf` before `aastore`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/ArrayConstructorLowering.kt:ArrayConstructorTransformer.visitConstructorCall
pub(super) fn array_constructor<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    args: &[Argument<'a>],
    ty: &Type,
    line: u32,
) -> Result<String, String> {
    let [Argument::Value(size), init_argument] = args else {
        return Err("an array constructor takes its size and its init".to_owned());
    };
    let init = array_init(init_argument, code)?;
    // An array of a reified type parameter (`Array(n) { x }` with `x: T`): in the function itself the element is
    // `Object`, after a `reifiedOperationMarker` of operation 0 (`NEW_ARRAY`), and where the function is inlined it is
    // the boxed class of the type argument. Derived from kotlinc output (`mk(n, x)`: `iload_0; iconst_0; ldc "T";
    // invokestatic reifiedOperationMarker; anewarray Object`; the call site `anewarray Integer`).
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/ReifiedTypeInliner.kt:processNewArray
    let (array, marker) = reified_array(code, facades, ty, false)?;
    let element = array
        .strip_prefix('[')
        .ok_or_else(|| format!("an array constructor of {array} is not lowered yet (row 15u1b)"))?
        .to_owned();
    if element == "V" || matches!(&init, ArrayInit::Lambda(lambda) if lambda.parameters.len() != 1)
    {
        return Err(format!(
            "an array constructor of {array} is not lowered yet (row 15u1b)"
        ));
    }
    if matches!(init, ArrayInit::Value(_))
        && !is_reference(&element)
        && !matches!(element.as_str(), "I" | "J" | "D" | "F")
    {
        return Err(format!(
            "an array constructor of {array} with a function value is not lowered yet (row 15u1a2)"
        ));
    }
    code.line(line);
    let scope = code.open_scope();
    // The index is `var index = 0`, the first temporary.
    code.push_int(0);
    let index = code.temporary("I");
    code.store("I", index);
    // The size: a constant is pushed where it is read, a parameter or local is read in place, and any
    // other size is computed once into a temporary.
    let size_slot = if constant_int_in(size, Some(facades)).is_some() {
        None
    } else if let Expr::GetLocal { id, .. } = size
        && *id != STACKED
        && code.slots.contains_key(id)
        && !code.shared_locals.contains(id)
        && !code.var_locals.contains(id)
    {
        None
    } else {
        if expression(code, facades, size)? != "I" {
            return Err("an array size that is not an Int is not lowered yet".to_owned());
        }
        let slot = code.temporary("I");
        code.store("I", slot);
        Some(slot)
    };
    let push_size = |code: &mut Code<'a>| -> Result<(), String> {
        match (size_slot, size) {
            (Some(slot), _) => code.load("I", slot),
            (None, Expr::GetLocal { id, .. }) => {
                let (slot, _) = code.slot_of(*id)?;
                code.load("I", slot);
            }
            (None, _) => code.push_int(constant_int_in(size, Some(facades)).unwrap_or(0)),
        }
        Ok(())
    };
    // The array is created with the size, and kept in a temporary.
    push_size(code)?;
    if let Some(name) = &marker {
        emit_reified_marker(code, 0, name);
    }
    new_array(code, &element);
    let result = code.temporary(&array);
    code.store(&array, result);
    // A function value that is not a local is computed once, into a temporary, before the loop.
    let function_slot = match &init {
        ArrayInit::Value(value)
            if !matches!(value, Expr::GetLocal { id, .. }
                if !(code.var_locals.contains(id) || code.shared_locals.contains(id))) =>
        {
            let descriptor = expression(code, facades, value)?;
            let slot = code.temporary(&descriptor);
            code.store(&descriptor, slot);
            Some((slot, descriptor))
        }
        _ => None,
    };
    // A bound reference whose receiver is copied is evaluated once into a temporary, before the loop.
    let receiver_slot = match &init {
        ArrayInit::Bound(_, receiver, false) => {
            let descriptor = expression(code, facades, receiver)?;
            let slot = code.temporary(&descriptor);
            code.store(&descriptor, slot);
            Some((slot, descriptor))
        }
        _ => None,
    };
    // `while (index < size) { val i = index; array[i] = init(i); index++ }`
    let head = code.here();
    let finish = code.new_label();
    code.load("I", index);
    // A bound of `0` is tested with `ifge`, as kotlinc tests `i < 0` (`Array(0) { }`).
    if constant_int_in(size, Some(facades)) == Some(0) {
        code.insn(Insn::Jump(op::IFGE, finish));
    } else {
        push_size(code)?;
        code.insn(Insn::Jump(op::IF_ICMPGE, finish));
    }
    let parameter = code.temporary("I");
    code.load("I", index);
    code.store("I", parameter);
    if let ArrayInit::Lambda(lambda) = &init {
        code.alias(lambda.parameters[0], parameter, "I");
    }
    code.load(&array, result);
    code.load("I", parameter);
    // A `Unit` body that is `println` or `print` is marked again at the increment, with the constructor's line, as
    // `println` forgets its line (derived from kotlinc output: `Array(3) { println(it) }` has `line 5: 0` and
    // `line 5: 27` at the `iinc`; a call that is not `println`, `foo(it)`, and a `Unit` literal are not marked).
    let mut mark_increment = false;
    let print = |function: &FunctionSymbol<'a>| {
        is_println(function)
            || (function.name == "print"
                && matches!(&function.owner, Owner::Package { package, .. } if package == "kotlin.io"))
    };
    let pushed = match &init {
        ArrayInit::Lambda(lambda) => {
            // A `Unit` body of statements that are all `println` or `print` calls: kotlinc marks the line again before
            // a statement that follows a `println`, as `println` forgets its line (derived from kotlinc output,
            // `println(it); println(it)` has `line 2: 23` before the second call and `line 2: 34` at the increment).
            // Any other block of several statements (a local declared in it) is not lowered yet (row 15u1b2).
            let pushed = match &*lambda.body {
                Expr::Block { statements, .. }
                    if element == "Lkotlin/Unit;" && statements.len() > 1 =>
                {
                    // The locals of the block end where its last `println` is computed, before the `Unit` element
                    // (derived from kotlinc output, `Array(2) { val y = it; println(y) }`: `y` is live from its store
                    // to the call's `invokevirtual`, then `getstatic kotlin/Unit.INSTANCE`).
                    let scope = code.open_scope();
                    let count = statements.len();
                    for (at, statement) in statements.iter().enumerate() {
                        match statement {
                            Statement::Expr(
                                call @ Expr::Call {
                                    function,
                                    dispatch: None,
                                    ..
                                },
                            ) if print(function) => {
                                // A statement that follows another is marked with its own line, as `println`
                                // forgets its line (derived from kotlinc output: `println(y)` on line 4 after `val y`
                                // is `line 4` at its first instruction, `println(y + 1)` on line 5 is `line 5`).
                                if at > 0 {
                                    let mapped = code.map_line(call.line());
                                    code.line_forced(mapped);
                                }
                                if expression(code, facades, call)? != "V" {
                                    return Err(format!(
                                        "an array constructor of {array} whose init returns Unit is not lowered yet (row 15u1b)"
                                    ));
                                }
                            }
                            Statement::Local { .. } if at + 1 < count => {
                                block_statements(code, facades, std::slice::from_ref(statement))?;
                            }
                            _ => {
                                return Err(format!(
                                    "an array constructor of {array} whose init is a block of several statements that are not all `println` or `print` or a local before them is not lowered yet (row 15u1b2a)"
                                ));
                            }
                        }
                    }
                    let end = code.here();
                    code.close_scope(scope, end);
                    "V".to_owned()
                }
                // A block body of a value (not `Unit`) ends its locals where its value is computed, before the
                // boxing that the element needs (derived from kotlinc output, `Array(4) { i -> val sq = i * i;
                // sq + 1 }`: `sq` is live from its store to `iadd`, the `LocalVariableTable` length 4).
                _ => {
                    code.branch_block =
                        element != "Lkotlin/Unit;" && matches!(&*lambda.body, Expr::Block { .. });
                    expression(code, facades, &lambda.body)?
                }
            };
            if pushed != "V" {
                // A value body that starts on a line after the lambda's `{` marks the increment again with the
                // constructor's line (derived from kotlinc output: `Array(4) {\n i * i + 1\n}` has `line 2` at the
                // `iinc`; a body on the `{` line, `Array(4) { i -> i * i + 1\n}`, has none).
                mark_increment =
                    element != "Lkotlin/Unit;" && body_start_line(&lambda.body) != lambda.line;
                pushed
            } else if element == "Lkotlin/Unit;" {
                mark_increment = match &*lambda.body {
                    Expr::Call {
                        function,
                        dispatch: None,
                        ..
                    } => print(function),
                    Expr::Block { statements, .. } => match statements.last() {
                        Some(Statement::Expr(Expr::Call {
                            function,
                            dispatch: None,
                            ..
                        })) => print(function),
                        _ => false,
                    },
                    _ => false,
                };
                // A `Unit` body leaves the `Unit` object as the element (derived from kotlinc output:
                // `Array(3) { println(it) }` is `println; getstatic kotlin/Unit.INSTANCE; aastore`).
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    "Lkotlin/Unit;".to_owned(),
                ));
                "Lkotlin/Unit;".to_owned()
            } else {
                return Err(format!(
                    "an array constructor of {array} whose init returns Unit is not lowered yet (row 15u1b)"
                ));
            }
        }
        // `init` is `::f` of a top-level `f(Int)`: `f(i)` is called on the index, as kotlinc inlines the reference
        // (derived from kotlinc output, `Array(3, ::sq)` is `aload; iload; iload; invokestatic sq; Integer.valueOf;
        // aastore`, with no line of its own).
        ArrayInit::Function(function, extension, type_args) => {
            // The index is pushed, then the call reads it as its only argument, or as its receiver for an extension,
            // so `f(i)` / `i.f()` is lowered as a call is (derived from kotlinc output, `Array(3, ::sq)` is
            // `aload; iload; iload; invokestatic sq; Integer.valueOf; aastore`, with no line of its own).
            code.load("I", parameter);
            code.stacked = Some("I".to_owned());
            let stacked = |ty: Type| Expr::GetLocal {
                id: STACKED,
                ty,
                line,
            };
            let (args, extension_arg) = if *extension {
                let receiver = function.receiver.clone().ok_or_else(|| {
                    format!("{}: an extension has a receiver type", function.name)
                })?;
                (Vec::new(), Some(Box::new(stacked(receiver))))
            } else {
                (
                    vec![Argument::Value(stacked(substitute_reference(
                        &function.params[0].ty,
                        function,
                        type_args,
                    )))],
                    None,
                )
            };
            let call = Expr::Call {
                function: Rc::clone(function),
                dispatch: None,
                extension: extension_arg,
                type_args: type_args.clone(),
                args,
                safe: false,
                in_operator: false,
                ty: function.return_type.clone(),
                line,
                end_line: line,
                site: 0,
            };
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/LineNumberMapper.kt:markLineNumberAfterInlineIfNeeded
            let library_call = function.flags.inline;
            code.array_init_library_call = library_call;
            let value = expression(code, facades, &call);
            code.array_init_library_call = false;
            // A library `@InlineOnly` function's increment is marked with the constructor's line (`line 4: 24` at the
            // `iinc`, derived from kotlinc output, probe `e1`); see `mark_increment`.
            if library_call {
                mark_increment = true;
            }
            value?
        }
        // `init` is a function value `f` (`Function1`): `f.invoke(i)` with the boxed index, and a primitive
        // element is read from the `Number` it returns (derived from kotlinc output, `IntArray(3, f)`:
        // `aload; iload; aload_0; iload; Integer.valueOf; invokeinterface Function1.invoke; checkcast Number;
        // intValue; iastore`; a reference element stores the `Object` as it is, with no checkcast).
        ArrayInit::Bound(function, receiver, in_place) => {
            code.alias(ARRAY_INIT_ARGUMENT, parameter, "I");
            let dispatch = match &receiver_slot {
                Some((slot, descriptor)) if !in_place => {
                    code.alias(ARRAY_INIT_RECEIVER, *slot, descriptor);
                    Expr::GetLocal {
                        id: ARRAY_INIT_RECEIVER,
                        ty: receiver.ty(),
                        line,
                    }
                }
                _ => (**receiver).clone(),
            };
            let call = Expr::Call {
                function: Rc::clone(function),
                dispatch: Some(Box::new(dispatch)),
                extension: None,
                type_args: Vec::new(),
                args: vec![Argument::Value(Expr::GetLocal {
                    id: ARRAY_INIT_ARGUMENT,
                    ty: function.params[0].ty.clone(),
                    line,
                })],
                safe: false,
                in_operator: false,
                ty: function.return_type.clone(),
                line,
                end_line: line,
                site: 0,
            };
            expression(code, facades, &call)?
        }
        ArrayInit::Value(value) => {
            match &function_slot {
                Some((slot, descriptor)) => code.load(descriptor, *slot),
                None => {
                    expression(code, facades, value)?;
                }
            }
            code.load("I", parameter);
            crate::lambda::box_value(code, "I");
            code.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/jvm/functions/Function1".to_owned(),
                "invoke".to_owned(),
                "(Ljava/lang/Object;)Ljava/lang/Object;".to_owned(),
                true,
            ));
            if is_reference(&element) {
                OBJECT_DESCRIPTOR.to_owned()
            } else {
                crate::lambda::unbox_result(code, &element)?
            }
        }
    };
    if is_reference(&element) {
        // A primitive value is boxed into the reference element (`Integer.valueOf`).
        if !is_reference(&pushed) {
            // A value class element (`Array(3) { Flag(it) }` of `Array<Flag>`) is boxed by its `box-impl`, not by
            // the wrapper of its underlying `int` (`Integer`, a `VerifyError`/`ArrayStoreException`; derived from
            // kotlinc output, probe `p2`, sweep `d24`).
            match array_element_type(ty) {
                Some(element_ty) => {
                    box_for(code, &pushed, &element_ty);
                }
                None => {
                    crate::lambda::box_value(code, &pushed);
                }
            }
        }
    } else if pushed != element {
        return Err(format!(
            "an array constructor of {array} whose init returns {pushed} is not lowered yet (row 15u1b)"
        ));
    }
    code.op(array_store_opcode(&element));
    if mark_increment {
        let mapped = code.map_line(line);
        code.line_forced(mapped);
    }
    code.insn(Insn::Iinc(i32::from(index), 1));
    code.insn(Insn::Jump(op::GOTO, head));
    code.mark(finish);
    code.load(&array, result);
    code.close_scope(scope, finish);
    Ok(array)
}

/// The element type of an `Array<T>` type (`Array<Flag>` gives `Flag`), if it is a class type argument.
pub(super) fn array_element_type(ty: &Type) -> Option<Type> {
    match ty {
        Type::Class { args, .. } => match args.first() {
            Some(TypeArg::Type(_, element)) => Some(element.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The line the body of a lambda starts on: its first statement's line for a block (the block's own line is the
/// lambda's), else the body's.
pub(super) fn body_start_line(body: &Expr<'_>) -> u32 {
    match body {
        Expr::Block {
            statements, line, ..
        } => match statements.first() {
            Some(Statement::Expr(value)) => value.line(),
            Some(Statement::Local { line, .. }) => *line,
            _ => *line,
        },
        other => other.line(),
    }
}

/// Whether an array's element type is a type parameter (`Array<T>`), whose erasure is not the element
/// kotlinc creates.
pub(super) fn has_type_parameter(ty: &Type) -> bool {
    matches!(ty, Type::Class { args, .. } if args.iter().any(|argument| matches!(argument, TypeArg::Type(_, Type::Param { .. }))))
}

/// Creates an array of `element` (a descriptor) with the size on the stack: `newarray` of a primitive,
/// `anewarray` of a class or an array descriptor.
pub(super) fn new_array(code: &mut Code<'_>, element: &str) {
    let atype = match element {
        "Z" => op::T_BOOLEAN,
        "C" => op::T_CHAR,
        "F" => op::T_FLOAT,
        "D" => op::T_DOUBLE,
        "B" => op::T_BYTE,
        "S" => op::T_SHORT,
        "I" => op::T_INT,
        "J" => op::T_LONG,
        _ => {
            let class = element
                .strip_prefix('L')
                .and_then(|name| name.strip_suffix(';'))
                .unwrap_or(element)
                .to_owned();
            code.insn(Insn::Type(op::ANEWARRAY, class));
            return;
        }
    };
    code.insn(Insn::IntOp(op::NEWARRAY, atype));
}

/// `arrayOfNulls<T>(size)`: an array of `size` nulls of the element type of its result (`anewarray`, derived
/// from kotlinc output: `anewarray String` for `arrayOfNulls<String>(3)`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/intrinsics/IrIntrinsicMethods.kt:arrayOfNulls
pub(super) fn array_of_nulls<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    size: &Expr<'a>,
    ty: &Type,
) -> Result<String, String> {
    let (array, marker) = reified_array(code, facades, ty, true)?;
    let element = array
        .strip_prefix('[')
        .ok_or_else(|| format!("arrayOfNulls of {array} is not lowered yet (row 15u1b)"))?
        .to_owned();
    if element == "V" {
        return Err(format!(
            "arrayOfNulls of {array} is not lowered yet (row 15u1b)"
        ));
    }
    if expression(code, facades, size)? != "I" {
        return Err("an array size that is not an Int is not lowered yet".to_owned());
    }
    if let Some(name) = &marker {
        emit_reified_marker(code, 0, name);
    }
    new_array(code, &element);
    Ok(array)
}

/// The store of an array element: `iastore` for `int`, `aastore` for a reference (derived from the element).
pub(super) fn array_store_opcode(element: &str) -> i32 {
    match element {
        "Z" | "B" => op::BASTORE,
        "C" => op::CASTORE,
        "S" => op::SASTORE,
        "I" => op::IASTORE,
        "J" => op::LASTORE,
        "F" => op::FASTORE,
        "D" => op::DASTORE,
        _ => op::AASTORE,
    }
}

/// The type with its reified type parameters replaced by the types of the call that inlines them.
pub fn substitute_reified(ty: &Type, reified: &[(TypeParamId, Type)]) -> Type {
    let map: HashMap<TypeParamId, TypeArg> = reified
        .iter()
        .map(|(id, argument)| (*id, TypeArg::Type(Variance::Invariant, argument.clone())))
        .collect();
    kt_front::session::substitute(ty, &map)
}

/// The name kotlinc gives the class of a lambda, from the name of its method (`f$lambda$0` is `f$1`, and
/// a lambda in it is `f$1$1`): the lambdas of a function are numbered from 1 in the order they occur.
pub(super) fn lambda_class_name(method: &str) -> String {
    let mut parts = method.split('$');
    let mut name = vec![parts.next().unwrap_or_default().to_owned()];
    for part in parts {
        match part.parse::<u32>() {
            Ok(number) => name.push((number + 1).to_string()),
            Err(_) if part == "lambda" => {}
            Err(_) => name.push(part.to_owned()),
        }
    }
    name.join("$")
}

/// Whether the expression is a call of an inline library function (expanded by `library::expand`).
/// The line of a field initializer, marked at the start of its field store; a mark of another line
/// at the same offset (a vararg's first element line) is written after it rather than replacing it.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
pub(crate) fn mark_field_line(code: &mut Code<'_>, initializer: &Expr<'_>) {
    let before = code.lines.len();
    code.line(initializer.line());
    code.pinned_line = (code.lines.len() > before).then(|| code.lines.len() - 1);
}

/// The line of a field initializer marked again at its `putfield`/`putstatic` when the value's code
/// ended on another line (a `byteArrayOf(` whose elements are on the lines after it). An inline
/// call's expansion keeps its own handling (`field_store_line`).
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
pub(crate) fn mark_field_store_line(code: &mut Code<'_>, initializer: &Expr<'_>) {
    code.pinned_line = None;
    let line = initializer.line();
    // After the expansion of a source inline function, kotlinc's last line is reset, so the store's
    // line is written again (`private val lens = Header.composite(get(), set())`).
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFieldAccess
    if line != 0
        && matches!(initializer, Expr::Call { function, .. }
            if function.flags.inline && function.flags.body_class.is_none())
    {
        code.line_mark(line);
    } else if line != 0
        && !matches!(initializer, Expr::Call { function, .. } if function.flags.inline)
        && code.lines.last().is_some_and(|&(_, last)| last != line)
    {
        code.line(line);
    }
}

pub(crate) fn is_inline_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, safe: false, .. }
        if function.flags.inline && function.flags.body_class.is_some())
}

/// An inline call with a value argument that is not a lambda (`with("abc") { .. }`): its argument is a temporary, which
/// the `if` initializer's local keeps a slot ahead of (see `Statement::Local`). `run { .. }` has only a lambda.
pub(super) fn inline_call_with_value_argument(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, args, safe: false, .. }
        if function.flags.inline && function.flags.body_class.is_some()
            && args.iter().any(|argument| matches!(argument, Argument::Value(value) if !matches!(value, Expr::Lambda(..)))))
}

/// Whether a call's declared result type is a type parameter, which is `Unit` at this call (`run`'s `R`).
pub(super) fn generic_unit_result(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { function, .. } if !is_unit(&function.return_type))
}

/// Whether an expression is an inline call with a lambda argument (`run { }`, `let { }`), an expansion
/// of the lambda's body. A library inline function without a lambda (`println`) is not one.
pub(super) fn is_inline_lambda_call(expr: &Expr<'_>) -> bool {
    matches!(expr, Expr::Call { args, .. }
        if is_inline_call(expr) && args.iter().any(|arg| matches!(arg, Argument::Value(Expr::Lambda(_)))))
}
