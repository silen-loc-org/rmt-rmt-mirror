//! Lambdas and calls of function values, as kotlinc 2.4 compiles them for JVM 8. A lambda is a
//! private static method of the enclosing class, named after the enclosing function
//! (`main$lambda$0`), and its value is made by an `invokedynamic` through `LambdaMetafactory`. A
//! call of a function value is an `invokeinterface` of `FunctionN.invoke`, with boxed arguments.

use crate::module::Module;
use kt_asm::opcodes as op;
use kt_asm::symbols::{Constant, Handle};
use kt_asm::tree::{Insn, MethodNode};
use kt_front::fir::{Argument, Capture, Expr, Lambda, LocalAccessor, Statement};
use kt_front::symbols::{FunctionSymbol, Origin, Owner, Visibility};
use kt_front::types::{Type, TypeArg};

use crate::code::{
    self, Code, block_statements, expression, load_current_this, load_receiver,
    receiver_capture_name,
};

const OBJECT: &str = "Ljava/lang/Object;";
const UNIT: &str = "Lkotlin/Unit;";
const METAFACTORY: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";

/// Whether a type is a function type `FunctionN` of the standard library.
pub fn is_function_type(ty: &Type) -> bool {
    matches!(ty, Type::Class { id, .. } if id.package == "kotlin"
        && id.relative.strip_prefix("Function").is_some_and(|rest| rest.parse::<u32>().is_ok()))
}

/// A call of `invoke` on a class that implements `FunctionN`: `invokeinterface FunctionN.invoke`
/// with boxed arguments, and the `Object` result cast to the call's type (a `Unit` result is
/// dropped).
fn invoke_implementor<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    result: &Type,
    call_line: u32,
) -> Result<String, String> {
    if call_line != 0 && receiver.line() != 0 && receiver.line() != call_line {
        code.line(receiver.line());
    }
    let receiver_descriptor = expression(code, facades, receiver)?;
    if !receiver_descriptor.starts_with('L') {
        return Err(format!(
            "{}: a function value must be a reference",
            function.name
        ));
    }
    let receiver_class = receiver_descriptor
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'));
    let interface = match receiver_class {
        Some(class) if facades.is_interface(class) && !class.starts_with("kotlin/reflect/") => {
            class.to_owned()
        }
        // A property reference typed `KProperty1` is called through its own `invoke`, which the
        // interface declares (unlike the synthetic `KFunctionN`). Derived from kotlinc output
        // (fixture `propref15r19c`: `KProperty1.invoke`, `KMutableProperty1.invoke`; `bext15r19f`: `KProperty0.invoke`).
        // A bound property reference (`user::upper`) is called the same way through `KProperty0.invoke`.
        // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PropertyReferenceLowering.kt:propertyReferenceClassFor
        Some(
            class @ ("kotlin/reflect/KProperty0"
            | "kotlin/reflect/KProperty1"
            | "kotlin/reflect/KMutableProperty1"),
        ) => class.to_owned(),
        _ => format!("kotlin/jvm/functions/Function{}", args.len()),
    };
    // A property read, or a local initialized by a callable reference (typed `KFunction`), is cast to the
    // interface it is called through, as kotlinc casts it.
    let reflect_local = matches!(receiver, Expr::GetLocal { .. })
        && receiver_descriptor == "Lkotlin/reflect/KFunction;";
    if (matches!(receiver, Expr::GetProperty { .. }) || reflect_local)
        && receiver_descriptor != format!("L{interface};")
    {
        code.insn(Insn::Type(op::CHECKCAST, interface.clone()));
    }
    if call_line != 0 && call_line != receiver.line() {
        code.line(call_line);
    }
    let mut moved = false;
    for argument in args {
        let Argument::Value(value) = argument else {
            return Err(format!(
                "{}: only plain arguments are lowered yet",
                function.name
            ));
        };
        if value.line() != 0 {
            code.line(value.line());
            if value.line() != call_line {
                moved = true;
            }
        }
        let pushed = expression(code, facades, value)?;
        if code::is_function_invoke(value) && pushed.starts_with('L') {
            code.drop_checkcast();
        }
        box_value(code, &pushed);
    }
    if moved && call_line != 0 {
        code.line(call_line);
    }
    // A source class that implements a function type by delegation (`(Request) -> R by handler`)
    // is called through its own `invoke`, which the delegation declares with the erasure of the
    // type's arguments (derived from kotlinc output: `RoutingHandler.invoke` calls
    // `RoutingMatch.invoke(Request)Object`).
    let own_invoke = receiver_class
        .filter(|class| !facades.is_interface(class) && facades.declares_invoke(class))
        .and_then(|class| {
            let supertypes = facades.direct_supertypes(class)?;
            supertypes.iter().find_map(|supertype| {
                let Type::Class { id, .. } = supertype else {
                    return None;
                };
                if id.internal_name() != format!("kotlin/Function{}", args.len()) {
                    return None;
                }
                let (params, ret) = function_types(supertype).ok()?;
                let erased = |ty: &Type| match ty {
                    Type::Param { .. } => Some(OBJECT.to_owned()),
                    other => code::descriptor(other)
                        .ok()
                        .filter(|d| d.starts_with('L') || d.starts_with('[')),
                };
                let params: Option<String> = params.iter().map(erased).collect();
                Some((class.to_owned(), format!("({}){}", params?, erased(&ret)?)))
            })
        });
    // A source class that only inherits the function type's `invoke` (`sealed class BodyMode :
    // (InputStream) -> Body`, whose subclasses override it) is called through that inherited
    // method, by its erased signature, on the class itself (derived from kotlinc output:
    // `URLConnectionHttpClient` calls `BodyMode.invoke(Object)Object`).
    let inherited_invoke = receiver_class.filter(|class| {
        own_invoke.is_none()
            && !facades.is_interface(class)
            && facades.function_arity(class) == Some(args.len())
    });
    if let Some((class, descriptor)) = own_invoke {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class,
            "invoke".to_owned(),
            descriptor,
            false,
        ));
    } else if let Some(class) = inherited_invoke {
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.to_owned(),
            "invoke".to_owned(),
            format!("({})Ljava/lang/Object;", OBJECT.repeat(args.len())),
            false,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKEINTERFACE,
            interface,
            "invoke".to_owned(),
            format!("({})Ljava/lang/Object;", OBJECT.repeat(args.len())),
            true,
        ));
    }
    let wanted = match result {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => {
            code.op(op::POP);
            return Ok("V".to_owned());
        }
        other => code::descriptor(other)?,
    };
    if wanted != OBJECT && wanted.starts_with('L') {
        // The call's own result cast is made by the call's use of the value (see `expression`).
    } else if wanted.starts_with('[') {
        code.insn(Insn::Type(op::CHECKCAST, wanted.clone()));
    }
    unbox_result(code, &wanted)
}

/// The parameter types and the return type of a function type.
pub fn function_types(ty: &Type) -> Result<(Vec<Type>, Type), String> {
    let Type::Class { args, .. } = ty else {
        return Err(format!(
            "a function value of type {ty:?} is not lowered yet"
        ));
    };
    if !is_function_type(ty) {
        return Err(format!(
            "a function value of type {ty:?} is not lowered yet"
        ));
    }
    let mut types = args
        .iter()
        .map(|argument| match argument {
            TypeArg::Type(_, argument) => Ok(argument.clone()),
            TypeArg::Star => Err("a star-projected function type is not lowered yet".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ret = types
        .pop()
        .ok_or_else(|| "a function type has no return type".to_owned())?;
    Ok((types, ret))
}

/// The JVM interface of a function type, as its descriptor: `Lkotlin/jvm/functions/Function1;`.
pub(crate) fn function_interface(ty: &Type) -> Result<String, String> {
    code::descriptor(ty)
}

/// The interface that a lambda's value implements: its function type's, or the functional interface it is
/// converted to (`Get { }`).
pub(crate) fn lambda_interface(lambda: &Lambda<'_>, ty: &Type) -> Result<String, String> {
    match &lambda.sam {
        Some((owner, _)) => Ok(format!("L{};", code::jvm_name(&owner.internal_name()))),
        None => function_interface(ty),
    }
}

/// The method of a lambda's class: `invoke`, or the abstract method of the functional interface.
pub(crate) fn lambda_method(lambda: &Lambda<'_>) -> String {
    match &lambda.sam {
        Some((_, sam)) => code::method_name(sam),
        None => "invoke".to_owned(),
    }
}

/// The erased descriptor of a lambda's method, which its bridge has: `(Object, ...)Object` for a function
/// type, the abstract method's erasure for a SAM conversion.
pub(crate) fn lambda_erased(lambda: &Lambda<'_>, arity: usize) -> Result<String, String> {
    match &lambda.sam {
        Some((_, sam)) => code::function_descriptor(sam),
        None => Ok(format!("({})Ljava/lang/Object;", OBJECT.repeat(arity))),
    }
}

/// The return descriptor of a lambda: a `Unit` result is the `Unit` object, not `void`.
pub(crate) fn lambda_return(ty: &Type) -> Result<String, String> {
    match ty {
        Type::Class { id, .. } if id.internal_name() == "kotlin/Unit" => Ok(UNIT.to_owned()),
        other => code::return_descriptor(other),
    }
}

/// Whether a result type is a type parameter (possibly platform-typed): it is erased to its bound.
pub(crate) fn returns_type_parameter(ty: &Type) -> bool {
    match ty {
        Type::Param { .. } => true,
        Type::Flexible(lower, _) => matches!(lower.as_ref(), Type::Param { .. }),
        _ => false,
    }
}

/// The parameter descriptors of a method descriptor: `(Ljava/lang/Object;I)V` has `Ljava/lang/Object;` and `I`.
pub fn parameter_descriptors(method: &str) -> Vec<&str> {
    let bytes = method.as_bytes();
    let end = method.find(')').unwrap_or(1);
    let mut parameters = Vec::new();
    let mut start = 1;
    while start < end {
        let mut next = start;
        while bytes[next] == b'[' {
            next += 1;
        }
        next = if bytes[next] == b'L' {
            method[next..end]
                .find(';')
                .map_or(end, |semicolon| next + semicolon + 1)
        } else {
            next + 1
        };
        parameters.push(&method[start..next]);
        start = next;
    }
    parameters
}

/// Whether a descriptor is a primitive (`I`, `Z`, ...), not a reference or an array.
pub fn is_primitive_descriptor(descriptor: &str) -> bool {
    !descriptor.starts_with('L') && !descriptor.starts_with('[') && descriptor != "V"
}

/// Adapts the erased result of a user delegate's `getValue` (`returned`) to the property's descriptor (`wanted`):
/// a primitive result is boxed for an `Object` or wrapper property, and an `Object` result is cast or unboxed to
/// the property's type (`unbox_result`, as a generic `T` is). Derived from kotlinc output (probe `v1`: `getX()Object`
/// calls `Plain.getValue` then `Integer.valueOf`; probes `d1`, `v10`: a generic `T` cast). Anything else is refused.
pub fn adapt_accessor_result<'a>(
    code: &mut Code<'a>,
    returned: &str,
    wanted: &str,
    refuse: &str,
) -> Result<(), String> {
    if returned == wanted {
        return Ok(());
    }
    if is_primitive_descriptor(returned)
        && (wanted == "Ljava/lang/Object;" || wanted == boxed(returned))
    {
        box_value(code, returned);
        return Ok(());
    }
    if returned == "Ljava/lang/Object;" && wanted != "V" {
        unbox_result(code, wanted)?;
        return Ok(());
    }
    Err(refuse.to_owned())
}

/// Adapts a value to a user delegate's `setValue` parameter (`parameter`): a primitive is boxed for an `Object`
/// parameter, and an `Int` for a `Number` parameter (boxed, then `checkcast java/lang/Number`). Derived from kotlinc
/// output (probe `v2`, `v8`: `Object`; probe `v9`: `Number`, `Integer.valueOf` then `checkcast Number`).
pub fn adapt_accessor_value<'a>(
    code: &mut Code<'a>,
    value: &str,
    parameter: &str,
    refuse: &str,
) -> Result<(), String> {
    if is_primitive_descriptor(value) {
        if parameter == "Ljava/lang/Object;" {
            box_value(code, value);
            return Ok(());
        }
        if value == "I" && parameter == "Ljava/lang/Number;" {
            box_value(code, value);
            code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
            return Ok(());
        }
    }
    if value == parameter || parameter == "Ljava/lang/Object;" {
        return Ok(());
    }
    Err(refuse.to_owned())
}

/// The boxed descriptor of a value descriptor, as a generic type argument or a bootstrap type sees
/// it: a primitive is its wrapper class.
pub fn boxed(descriptor: &str) -> String {
    match descriptor {
        "I" => "Ljava/lang/Integer;",
        "Z" => "Ljava/lang/Boolean;",
        "C" => "Ljava/lang/Character;",
        "J" => "Ljava/lang/Long;",
        "D" => "Ljava/lang/Double;",
        "F" => "Ljava/lang/Float;",
        "B" => "Ljava/lang/Byte;",
        "S" => "Ljava/lang/Short;",
        other => other,
    }
    .to_owned()
}

/// Boxes the value on the stack (`Integer.valueOf` and the like); references are left as they are.
pub fn box_value<'a>(code: &mut Code<'a>, descriptor: &str) -> String {
    let (owner, parameter) = match descriptor {
        "I" => ("java/lang/Integer", "I"),
        "Z" => ("java/lang/Boolean", "Z"),
        "C" => ("java/lang/Character", "C"),
        "J" => ("java/lang/Long", "J"),
        "D" => ("java/lang/Double", "D"),
        "F" => ("java/lang/Float", "F"),
        "B" => ("java/lang/Byte", "B"),
        "S" => ("java/lang/Short", "S"),
        _ => return descriptor.to_owned(),
    };
    let line_expanded = code.line_after_expansion
        && !code.in_reference
        && !code.inside_condition
        && code.expansion_inline_only;
    let expansion_before = code.line_expansion_before.take();
    // A suspend lambda's state machine boxes through `Boxing.boxInt` and its siblings, as kotlinc's coroutine bodies do
    // (derived from kotlinc 2.4.21 output, fixture `seqyield15u35f2`).
    if code.suspend_state {
        let name = format!("box{}", &owner["java/lang/".len()..])
            .replace("Integer", "Int")
            .replace("Character", "Char");
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/coroutines/jvm/internal/Boxing".to_owned(),
            name,
            format!("({parameter})L{owner};"),
            false,
        ));
    } else {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            owner.to_owned(),
            "valueOf".to_owned(),
            format!("({parameter})L{owner};"),
            false,
        ));
    }
    // The line an expansion wrote before its value's boxing is kotlinc's next mark, which comes after the
    // `valueOf` (derived from kotlinc output: `s?.isEmpty()` has no line at its `valueOf`, `s.isEmpty()`
    // has its line at the `areturn`).
    if line_expanded {
        code.move_line_after_box(expansion_before);
    }
    boxed(descriptor)
}

/// Turns the `Object` that `FunctionN.invoke` returns into the value of the call's return type.
/// A `Unit` result is dropped, and a primitive is read from its wrapper with `Number` or the
/// wrapper's own accessor, as kotlinc does.
pub fn unbox_result<'a>(code: &mut Code<'a>, descriptor: &str) -> Result<String, String> {
    let number = |code: &mut Code<'a>, method: &str, descriptor: &str| {
        code.insn(Insn::Type(op::CHECKCAST, "java/lang/Number".to_owned()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            "java/lang/Number".to_owned(),
            method.to_owned(),
            descriptor.to_owned(),
            false,
        ));
    };
    match descriptor {
        "V" => code.op(op::POP),
        "I" => number(code, "intValue", "()I"),
        "B" => number(code, "byteValue", "()B"),
        "S" => number(code, "shortValue", "()S"),
        "J" => number(code, "longValue", "()J"),
        "D" => number(code, "doubleValue", "()D"),
        "F" => number(code, "floatValue", "()F"),
        "Z" | "C" => {
            let (wrapper, method, result) = if descriptor == "Z" {
                ("java/lang/Boolean", "booleanValue", "()Z")
            } else {
                ("java/lang/Character", "charValue", "()C")
            };
            code.insn(Insn::Type(op::CHECKCAST, wrapper.to_owned()));
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                wrapper.to_owned(),
                method.to_owned(),
                result.to_owned(),
                false,
            ));
        }
        d if d.starts_with('L') => {
            if d != OBJECT {
                code.insn(Insn::Type(op::CHECKCAST, d[1..d.len() - 1].to_owned()));
            }
        }
        // An array is cast by its descriptor, which is its internal name.
        d if d.starts_with('[') => {
            code.insn(Insn::Type(op::CHECKCAST, d.to_owned()));
        }
        other => {
            return Err(format!(
                "a result of type {other} of a function value is not lowered yet"
            ));
        }
    }
    Ok(if descriptor == "V" {
        "V".to_owned()
    } else {
        descriptor.to_owned()
    })
}

/// Pops a value that nothing uses.
fn discard<'a>(code: &mut Code<'a>, descriptor: &str) {
    match descriptor {
        "V" => {}
        "J" | "D" => code.op(op::POP2),
        _ => code.op(op::POP),
    }
}

/// A platform value returned by a lambda of a non-null result is checked, as a function's is
/// (`{ n -> Pattern.quote(n) }` of a `(String) -> String`).
fn checked_platform_return<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: &str,
    return_descriptor: &str,
) {
    if code.lambda_returns_non_null
        && return_descriptor.starts_with('L')
        && return_descriptor != OBJECT
        && (pushed.starts_with('L') || pushed.starts_with('['))
        && let Some(text) = code::platform_text(value)
    {
        code.op(op::DUP);
        code.insn(Insn::Ldc(Constant::String(text)));
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullExpressionValue".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
}

/// The body of a lambda method: its statements, or its expression, then the return. A `Unit`
/// lambda returns the `Unit` object at the lambda's line.
/// Whether the parameters of a lambda converted to a SAM interface are platform types, so kotlinc
/// writes no non-null check on them: the SAM method is a Java method (`Predicate<Key> { it.name }`,
/// `Comparator`), not a Kotlin `fun interface`'s, whose parameters are declared. A lambda given
/// through a function value (`sam_via_function`, `MutableSet.removeIf`) is checked.
// Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:generateNonNullAssertion
// (the check follows the IR parameter's nullability; a Java SAM method's parameters are platform
// types). Derived from kotlinc output, `samctor15s4i2`.
fn sam_parameters_platform(lambda: &Lambda<'_>) -> bool {
    !lambda.sam_via_function
        && lambda
            .sam
            .as_ref()
            .is_some_and(|(_, sam)| sam.origin == kt_front::symbols::Origin::Java)
}

/// The `invoke` of a reference class whose body is the call its lambda makes: the parameters of the
/// lambda in the slots after `this`, the non-null checks on entry, and the body. Lines are the
/// lambda's, which the body of a reference does not have.
pub(crate) fn lower_reference_invoke<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    checked: bool,
    void_return: bool,
) -> Result<String, String> {
    let (params, ret) = function_types(&lambda.ty)?;
    // A reference's body has no lines of its own, and no `nop` after the expansion of its call.
    code.in_reference = true;
    let start = code.new_label();
    code.mark(start);
    for (index, (id, ty)) in lambda.parameters.iter().zip(&params).enumerate() {
        let descriptor = code::descriptor(ty)?;
        code.names.insert(*id, format!("p{index}"));
        code.parameter(*id, &descriptor, start);
    }
    for (id, ty) in lambda.parameters.iter().zip(&params) {
        let Some((slot, descriptor)) = code.slots.get(id).cloned() else {
            continue;
        };
        if checked
            && descriptor.starts_with('L')
            && matches!(
                ty,
                Type::Class {
                    nullable: false,
                    ..
                }
            )
        {
            let name = code.names.get(id).cloned().unwrap_or_default();
            code.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            code.insn(Insn::Ldc(Constant::String(name)));
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
    }
    // The body of a reference is its call, whose value is boxed: the `invoke` of the function type
    // returns an object.
    let lambda_result = lambda_return(&ret)?;
    code.line(lambda.line);
    let pushed = expression(code, facades, &lambda.body)?;
    // A `void` invoke (a library function with a primitive parameter) returns the call's `void` itself.
    let return_descriptor = if void_return {
        if pushed != "V" {
            return Err(format!("a void reference body pushes {pushed}"));
        }
        "V".to_owned()
    } else if lambda_result.starts_with('L') || lambda_result == UNIT {
        lambda_result
    } else {
        crate::lambda::box_value(code, &pushed);
        boxed(&lambda_result)
    };
    code.return_value(&return_descriptor);
    Ok(return_descriptor)
}

pub(crate) fn lower_body<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    body: &Expr<'a>,
    return_descriptor: &str,
    line: u32,
) -> Result<(), String> {
    // A lambda returning a non-null `kotlin.Result` is lowered as its `Object` (the underlying value, as a function
    // returning `Result` is), and boxed by its `box-impl` after the whole value, not at each branch of it (derived from
    // kotlinc output, probe `target/probe-15u44e2/c06`: `intParser$lambda$0` ends `box-impl; areturn` after the `?:`).
    let wanted = if return_descriptor == "Lkotlin/Result;" {
        OBJECT
    } else {
        return_descriptor
    };
    match body {
        Expr::Block {
            statements,
            end_line,
            ..
        } if return_descriptor == "V" => {
            block_statements(code, facades, statements)?;
            // A closing line that is the line of the last statement has no entry of its own (`{ task.run() }`),
            // unless that statement is an inline call, whose expansion leaves the return its own entry (`{ println(1) }`).
            let ends_inline_call = matches!(
                statements.last(),
                Some(Statement::Expr(Expr::Call { function, .. })) if function.flags.inline
            );
            if ends_inline_call || code.last_line() != Some(*end_line) {
                code.line_forced(*end_line);
            }
            code.op(op::RETURN);
            Ok(())
        }
        Expr::Block {
            statements,
            end_line,
            ..
        } if return_descriptor == UNIT => {
            block_statements(code, facades, statements)?;
            code.line_mark(*end_line);
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                UNIT.to_owned(),
            ));
            code.return_value(UNIT);
            Ok(())
        }
        // An empty body of a lambda whose result is a nullable `Unit` returns the `Unit` object.
        Expr::Block { statements, .. } if statements.is_empty() => {
            code.insn(Insn::Field(
                op::GETSTATIC,
                "kotlin/Unit".to_owned(),
                "INSTANCE".to_owned(),
                UNIT.to_owned(),
            ));
            code.return_value(return_descriptor);
            Ok(())
        }
        Expr::Block { statements, .. } => {
            // The last statement is the value of the lambda.
            let Some((Statement::Expr(value), rest)) = statements.split_last() else {
                return Err(
                    "a lambda that returns a value needs a value as its last statement".to_owned(),
                );
            };
            // The components of a destructured parameter (`{ (a, b) -> .. }`) are the lambda's own
            // statements; the body after them is a block of its own, whose locals end where its
            // value is computed, before the cast and the return (derived from kotlinc output,
            // `toHeader$lambda$0`: `token` and `params` end before the `checkcast`).
            let parameters = rest
                .iter()
                .take_while(|statement| {
                    matches!(
                        statement,
                        Statement::Destructuring {
                            value: Expr::GetLocal { line: 0, .. },
                            ..
                        }
                    )
                })
                .count();
            block_statements(code, facades, &rest[..parameters])?;
            let scope = (parameters > 0 && parameters < rest.len()).then(|| code.open_scope());
            block_statements(code, facades, &rest[parameters..])?;
            // A value after an inline call's expansion (which reset kotlinc's last line) marks its line again,
            // even when it repeats the line (`lazy { println(..); "v" }`, `w13`, `s49`; derived from kotlinc output).
            // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitConst
            let after_reset = code.line_reset_at.is_some_and(|at| at >= code.line_count())
                && !matches!(value, Expr::Call { function, .. } if function.flags.inline);
            if after_reset {
                code.line_again(value.line());
            } else {
                code.line(value.line());
            }
            // A lambda whose value is a call of a function returning `Nothing` (`{ abort("no") }` of a generic `T`)
            // discards the call and ends with kotlinc's `KotlinNothingValueException`, with no cast and no return
            // (derived from kotlinc output, sweep `d37`: `tryOr<String?>(null) { abort("no") }`, `main$lambda$11`).
            if code::ends_with_nothing_exception(value) {
                let pushed = crate::code::expression(code, facades, value)?;
                discard(code, &pushed);
                code::nothing_value_exception(code);
                if let Some(scope) = scope {
                    let end = code.here();
                    code.close_scope(scope, end);
                }
                return Ok(());
            }
            let pushed = crate::code::expression_returning(code, facades, value, wanted)?;
            let pushed = keep_boxed_function_result(code, value, pushed, wanted);
            let unboxed = pushed.clone();
            let join_mark = code.line_marked_at_end();
            let pushed = box_lambda_result(code, value, pushed, wanted);
            // A join's mark before the `box-impl` of a `Result` moves to the `areturn`, after the box (kotlinc:
            // `line 13: 20`, `line 13: 42` in `orDefault$lambda$0`; `boolParser$lambda$0` ends `line 6: 88`).
            if join_mark && unboxed != pushed && return_descriptor == "Lkotlin/Result;" {
                code.line_at_return(value.line());
            }
            if let Some(scope) = scope {
                let end = code.here();
                code.close_scope(scope, end);
            }
            // A value that is `Nothing` (a labeled return, a throw) has returned already.
            if pushed == "V" {
                return Ok(());
            }
            checked_platform_return(code, value, &pushed, wanted);
            checkcast_result(code, &pushed, wanted)?;
            let lines_before = code.line_count();
            let last_before = code.last_line();
            code::closing_line_of(code, value);
            // The return of an inline call's value is on the call's line again, as kotlinc writes it
            // (`x.uppercase()`, `x.trim()`); a value that ends on a later line (`a.let {\n}`) has
            // its closing line there already (which may have replaced an entry at the same place).
            if matches!(value, Expr::Call { function, .. } if function.flags.inline)
                && code.line_count() == lines_before
                && code.last_line() == last_before
            {
                code.line_at_return(value.line());
            }
            code.return_value(return_descriptor);
            Ok(())
        }
        expression_body => {
            code.line(expression_body.line());
            let pushed = crate::code::expression_returning(code, facades, expression_body, wanted)?;
            let pushed = keep_boxed_function_result(code, expression_body, pushed, wanted);
            let pushed = box_lambda_result(code, expression_body, pushed, wanted);
            checked_platform_return(code, expression_body, &pushed, wanted);
            if return_descriptor == "V" {
                discard(code, &pushed);
                if expression_body.line() != line {
                    code.line_forced(line);
                }
                code.op(op::RETURN);
            } else if return_descriptor == UNIT {
                discard(code, &pushed);
                code.line_forced(line);
                code.insn(Insn::Field(
                    op::GETSTATIC,
                    "kotlin/Unit".to_owned(),
                    "INSTANCE".to_owned(),
                    UNIT.to_owned(),
                ));
                code.return_value(UNIT);
            } else if pushed == "V" {
                // A body that throws ends the method with its `athrow`, and has no value to return.
                return Ok(());
            } else {
                checkcast_result(code, &pushed, wanted)?;
                let lines_before = code.line_count();
                let last_before = code.last_line();
                code::closing_line_of(code, expression_body);
                // The return of an inline call's value is on the call's line again, as kotlinc writes it
                // (`x.uppercase()`, `x.trim()`); a value that ends on a later line has its closing
                // line there already.
                if matches!(expression_body, Expr::Call { function, .. } if function.flags.inline)
                    && code.line_count() == lines_before
                    && code.last_line() == last_before
                {
                    code.line_at_return(expression_body.line());
                }
                code.return_value(return_descriptor);
            }
            Ok(())
        }
    }
}

/// The value of a lambda body, cast to the result of its function type when it is a reference of
/// another type (a `String` for a `CharSequence` result, as kotlinc casts it).
/// The result of a function value's call returned as its wrapper (`{ l(x) }` of a class lambda whose
/// `invoke` returns `Integer`) is kept boxed: kotlinc does not unbox it to box it again, it casts the
/// `Object` the call returns to the wrapper (derived from kotlinc output, probe `k1`).
/// The internal name of a nullable value class of the module over a reference (`Email?` over `String`), whose value is
/// the underlying `null`-or-value on the stack.
fn nullable_module_value_class(ty: &Type) -> Option<String> {
    match ty {
        Type::Class {
            id, nullable: true, ..
        } if code::module_value_class_underlying(&id.internal_name())
            .is_some_and(|d| d.starts_with('L')) =>
        {
            Some(id.internal_name())
        }
        _ => None,
    }
}

/// A non-null `kotlin.Result` that a lambda returns is boxed by its `box-impl`: the lambda's method hands the boxed
/// `Result` to its caller, as kotlinc's lambda methods return `kotlin.Result` (`{ s -> mk(s) }` as `(String) -> Result<String>` returns the boxed `Result`; derived from kotlinc
/// output, probe `c5_orDefault`: `orDefault$lambda$0` returns `kotlin.Result`, and its value is boxed).
fn box_lambda_result<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: String,
    wanted: &str,
) -> String {
    if (wanted == "Lkotlin/Result;" || wanted == "Ljava/lang/Object;")
        && pushed == "Ljava/lang/Object;"
        && !code.sam_mangled_result
        && crate::code::is_non_null_result(&value.ty())
    {
        crate::code::box_for(code, &pushed, &value.ty())
    } else if wanted == "Ljava/lang/Object;"
        && !pushed.starts_with(['L', '['])
        && crate::code::primitive_value_class_box(&value.ty()).is_some()
    {
        // A value class over a primitive that a lambda returns as an `Object` is boxed by its `box-impl`, not by its
        // wrapper (`{ it }` for `(Qty) -> Any` returns `Qty`; derived from kotlinc output, probe `u1`).
        crate::code::box_for(code, &pushed, &value.ty())
    } else if (wanted == "Ljava/lang/Object;"
        || nullable_module_value_class(&value.ty())
            .is_some_and(|class| wanted == format!("L{class};")))
        && crate::code::nullable_reference_value_class(&value.ty(), &pushed)
    {
        // A nullable value class over a reference that a lambda returns as an `Object` (`{ it?.email }` of `Email?`) is
        // boxed null-safely, `dup; ifnull; box-impl; goto; pop; aconst_null` (derived from kotlinc output, probe `p3`).
        crate::code::box_checked(code, &pushed, &value.ty())
    } else {
        pushed
    }
}

fn keep_boxed_function_result<'a>(
    code: &mut Code<'a>,
    value: &Expr<'a>,
    pushed: String,
    wanted: &str,
) -> String {
    let wrapper = boxed(&pushed);
    if wanted.starts_with('L')
        && !pushed.starts_with(['L', '['])
        && wrapper == wanted
        && crate::code::is_function_invoke(value)
        && code.drop_unbox()
    {
        code.insn(Insn::Type(
            op::CHECKCAST,
            wrapper[1..wrapper.len() - 1].to_owned(),
        ));
        return wrapper;
    }
    pushed
}

pub(crate) fn checkcast_result(
    code: &mut Code<'_>,
    pushed: &str,
    wanted: &str,
) -> Result<(), String> {
    if pushed == wanted {
        return Ok(());
    }
    // The underlying value of a value class over a primitive that a lambda returns as its box: `box-impl` (derived from
    // kotlinc output, probe `gr_qty`).
    if let Some(class) = wanted
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        && !pushed.starts_with('L')
        && code::module_value_class_underlying(class).as_deref() == Some(pushed)
    {
        code.insn(Insn::Method(
            op::INVOKESTATIC,
            class.to_owned(),
            "box-impl".to_owned(),
            format!("({pushed})L{class};"),
            false,
        ));
        return Ok(());
    }
    // A primitive result of a lambda whose SAM returns a type parameter is boxed (`Integer.valueOf`).
    if !pushed.starts_with('L') && boxed(pushed) == wanted {
        box_value(code, pushed);
        return Ok(());
    }
    // A primitive result of another class (`it.a` for a `Comparable<*>?` result) is boxed, then cast to the
    // result class as a reference is (derived from kotlinc output: `compareBy({ it.a })` has `Integer.valueOf`
    // then `checkcast Comparable`).
    if !pushed.starts_with('L') && wanted.starts_with('L') && boxed(pushed) != pushed {
        box_value(code, pushed);
        return checkcast_result(code, &boxed(pushed), wanted);
    }
    // A primitive read from an erased `Object` (`it.first` of a `Pair<Int, Int>` returned by a lambda whose result is
    // `Int`, as the `map` lambda of `generateSequence(Pair(0, 1))`) is unboxed through its `Number`, as kotlinc reads
    // it (derived from kotlinc output, probe r7: `main$lambda$1(Pair)I` is `getFirst; checkcast Number; intValue; ireturn`).
    if pushed == OBJECT && is_primitive_descriptor(wanted) {
        unbox_result(code, wanted)?;
        return Ok(());
    }
    if !(pushed.starts_with('L') && wanted.starts_with('L')) {
        return Err("a lambda body does not have the type of its function type".to_owned());
    }
    // The erased value of a generic call is cast to the lambda's result once, not to the call's own
    // type first: kotlinc coerces the `Object` the call returns to the type it is needed as (derived
    // from kotlinc output: `{ m.f(it) }` for a `(T) -> CharSequence` has only `checkcast
    // CharSequence` after `invoke`).
    let insns = code.insns();
    if let [
        ..,
        Insn::Method(_, _, _, descriptor, _),
        Insn::Type(op::CHECKCAST, class),
    ] = insns
        && descriptor.ends_with(")Ljava/lang/Object;")
        && pushed == format!("L{class};")
    {
        code.pop_insn();
    }
    if wanted != OBJECT {
        code.insn(Insn::Type(
            op::CHECKCAST,
            wanted[1..wanted.len() - 1].to_owned(),
        ));
    }
    Ok(())
}

/// The getter of a local delegated property (`val numbers by lazy { .. }`): a private static method of the
/// facade that takes the hidden `numbers$delegate` `Lazy` and returns its value, through the `getValue` of the
/// `Lazy` (the delegate kept in a temporary, the result checked or unboxed). Its parameter is named
/// `$numbers$delegate`, and it has a `Signature` when a type is generic.
/// Derived from kotlinc output (probes `a`, `c`, `d1`: `main$lambda$1(Lazy)List` reads `numbers$delegate`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
pub fn delegate_getter<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    line: u32,
    user: Option<&LocalAccessor<'a>>,
    map: Option<usize>,
    interface: Option<usize>,
) -> Result<MethodNode, String> {
    // A getter in an inlined lambda is named after the lambda's base and its next number, after the lambdas it
    // numbers before (`main$lambda$0$1` after the `lazy` lambda `main$lambda$0$0`). Derived from kotlinc output,
    // probe `lambdalazy15u35a2c`. A getter of a non-inline lambda is refused (row 15u35a2c).
    // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
    let name = match &function.jvm_name {
        Some(placeholder) => {
            let name = if let Some((base, count)) = code.lambda_scope.last_mut() {
                let name = format!("{base}${count}");
                *count += 1;
                name
            } else if code.is_lambda {
                // In a non-inline lambda, the lambda's own counter, as its `lazy` lambda takes it (`main$lambda$0$1`).
                let ordinal = code.next_lambda_index(facades);
                format!("{}${ordinal}", code.function_name)
            } else {
                return Err(
                    "a local delegated property in a lambda of a class is not lowered yet (row 15u35a2c)".to_owned(),
                );
            };
            facades.name_delegate_getter(placeholder, name.clone());
            name
        }
        None => function.name.clone(),
    };
    let mut body = Code::default();
    body.owner = code.owner.clone();
    let start = body.new_label();
    body.mark(start);
    let parameter = &function.params[0];
    let lazy = code::descriptor(&parameter.ty)?;
    let descriptor = code::descriptor(&function.return_type)?;
    body.anonymous_parameter(&parameter.name, &lazy, start);
    body.line(line);
    body.insn(Insn::Var(op::ALOAD, 0));
    if let Some(index) = interface {
        interface_delegate_read(&mut body, &code.owner, index, &descriptor)?;
        body.return_value(&descriptor);
    } else {
        match (map, user) {
            // A `Map` delegate (row 15u35a1a): the map is copied to a temporary, and `$$delegatedProperties[index]`
            // is the key's property (derived from kotlinc output, probe `maplocal15u35a1a`: `main$lambda$0(Map)I`).
            (Some(index), _) => map_delegate_read(&mut body, line, index, &descriptor)?,
            // A user delegate's `getValue(null, $$delegatedProperties[index])` (row 15u35a1), derived from kotlinc output
            // (probe `v`: `main$lambda$0(D)I` calls `D.getValue` with `aconst_null` and the `aaload` of the array).
            (None, Some(user)) => {
                user_delegate_load(&mut body, &code.owner, user);
                user_delegate_invoke(&mut body, &lazy, user)?;
                // A `getValue` that returns a subtype (`Int` for an `Any` property) is boxed, a generic one cast (row 15r44a1a7).
                let returned = code::descriptor(&user.accessor.return_type)?;
                adapt_accessor_result(
                    &mut body,
                    &returned,
                    &descriptor,
                    &format!(
                        "{}: a local delegate whose getValue returns {returned} for a {descriptor} property is not lowered yet (row 15r44a1a7)",
                        function.name
                    ),
                )?;
                body.return_value(&descriptor);
            }
            (None, None) => crate::class::delegate_value(&mut body, line, &descriptor, None),
        }
    }
    let end = body.new_label();
    body.mark(end);
    let generic =
        code::has_type_arguments(&parameter.ty) || code::has_type_arguments(&function.return_type);
    let signature = if generic {
        let parameter_signature = code::parameter_generic_descriptor(&parameter.ty, &[], facades)?;
        let return_signature =
            code::parameter_generic_descriptor(&function.return_type, &[], facades)?;
        Some(format!("({parameter_signature}){return_signature}"))
    } else {
        None
    };
    Ok(MethodNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
        name,
        descriptor: format!("({lazy}){descriptor}"),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body.finish(end)),
    })
}

/// Pushes the arguments of a user delegate's accessor after the delegate: `null` as `thisRef`, then
/// `$$delegatedProperties[index]` (`getstatic`, `iconst`, `aaload`). The caller loads the value of a `setValue`
/// and then calls `user_delegate_invoke`.
fn user_delegate_load(body: &mut Code<'_>, facade: &str, user: &LocalAccessor<'_>) {
    body.op(op::ACONST_NULL);
    body.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        "$$delegatedProperties".to_owned(),
        "[Lkotlin/reflect/KProperty;".to_owned(),
    ));
    body.push_int(user.index as i32);
    body.op(op::AALOAD);
}

/// The body of a `val` `Map` delegate's getter (row 15u35a1a), after `aload_0` of the map parameter: the map is
/// copied to a temporary, then `MapsKt.getOrImplicitDefaultNullable(map, $$delegatedProperties[index].getName())`,
/// cast and unboxed as the property's type. The line is set again at the return.
/// Derived from kotlinc output (probe `maplocal15u35a1a`: `main$lambda$0(Map)I` and `labels$lambda$0(Map)String`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
fn map_delegate_read(
    body: &mut Code<'_>,
    line: u32,
    index: usize,
    descriptor: &str,
) -> Result<(), String> {
    let (unbox, cast) = crate::class::map_value_cast("a local `Map` delegate", descriptor)?;
    let map = body.temporary("Ljava/util/Map;");
    body.store("Ljava/util/Map;", map);
    body.insn(Insn::Field(
        op::GETSTATIC,
        body.owner.clone(),
        "$$delegatedProperties".to_owned(),
        "[Lkotlin/reflect/KProperty;".to_owned(),
    ));
    body.push_int(index as i32);
    body.op(op::AALOAD);
    body.load("Ljava/util/Map;", map);
    body.op(op::SWAP);
    body.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/reflect/KProperty".to_owned(),
        "getName".to_owned(),
        "()Ljava/lang/String;".to_owned(),
        true,
    ));
    body.insn(Insn::Method(
        op::INVOKESTATIC,
        "kotlin/collections/MapsKt".to_owned(),
        "getOrImplicitDefaultNullable".to_owned(),
        "(Ljava/util/Map;Ljava/lang/Object;)Ljava/lang/Object;".to_owned(),
        false,
    ));
    if let Some(cast) = cast {
        body.insn(Insn::Type(op::CHECKCAST, cast));
    }
    if let Some((owner, method, unbox_descriptor)) = unbox {
        body.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            owner.to_owned(),
            method.to_owned(),
            unbox_descriptor.to_owned(),
            false,
        ));
    }
    body.line_again(line);
    body.return_value(descriptor);
    Ok(())
}

/// The body of a `var` `Map` delegate's setter (row 15u35a1aa), after the line: `Map.put(map, $$delegatedProperties[index]
/// .getName(), boxed value)` then `pop`. Derived from kotlinc output (probes `maplocalvar15u35a1aa` for `Int`/`Long`, and
/// `p1` of row 15u35a1aaa for the others, fixture `localmap15u35a1aaa`: `main$lambda$1(Map, String)V`, `main$lambda$3(Map, Z)V`,
/// `main$lambda$15(Map, Object)V`). A primitive is boxed with its wrapper's `valueOf` into a temporary, and the property is
/// held in a temporary before it. A reference (`String`, `Any`, ...) is stored as it is, so the property is pushed on the
/// stack and the map is swapped under it, as in the getter. Arrays stay refused (a child row of 15r44a1a3b2).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
fn map_delegate_write(
    body: &mut Code<'_>,
    line: u32,
    index: usize,
    map_descriptor: &str,
    value_descriptor: &str,
    slot: u16,
) -> Result<(), String> {
    let boxed = match value_descriptor {
        "I" => Some((
            "java/lang/Integer",
            "(I)Ljava/lang/Integer;",
            "Ljava/lang/Integer;",
        )),
        "J" => Some(("java/lang/Long", "(J)Ljava/lang/Long;", "Ljava/lang/Long;")),
        "Z" => Some((
            "java/lang/Boolean",
            "(Z)Ljava/lang/Boolean;",
            "Ljava/lang/Boolean;",
        )),
        "C" => Some((
            "java/lang/Character",
            "(C)Ljava/lang/Character;",
            "Ljava/lang/Character;",
        )),
        "B" => Some(("java/lang/Byte", "(B)Ljava/lang/Byte;", "Ljava/lang/Byte;")),
        "S" => Some((
            "java/lang/Short",
            "(S)Ljava/lang/Short;",
            "Ljava/lang/Short;",
        )),
        "F" => Some((
            "java/lang/Float",
            "(F)Ljava/lang/Float;",
            "Ljava/lang/Float;",
        )),
        "D" => Some((
            "java/lang/Double",
            "(D)Ljava/lang/Double;",
            "Ljava/lang/Double;",
        )),
        _ if value_descriptor.starts_with('L') => None,
        _ => {
            return Err(format!(
                "line {line}: a local `var` `Map` delegate of type {value_descriptor} is not lowered yet (row 15r44a1a3b2)"
            ));
        }
    };
    body.insn(Insn::Var(op::ALOAD, 0));
    let map = body.temporary(map_descriptor);
    body.store(map_descriptor, map);
    body.insn(Insn::Field(
        op::GETSTATIC,
        body.owner.clone(),
        "$$delegatedProperties".to_owned(),
        "[Lkotlin/reflect/KProperty;".to_owned(),
    ));
    body.push_int(index as i32);
    body.op(op::AALOAD);
    match boxed {
        Some((wrapper, valueof, wrapper_descriptor)) => {
            let property = body.temporary("Lkotlin/reflect/KProperty;");
            body.store("Lkotlin/reflect/KProperty;", property);
            body.load(value_descriptor, slot);
            body.insn(Insn::Method(
                op::INVOKESTATIC,
                wrapper.to_owned(),
                "valueOf".to_owned(),
                valueof.to_owned(),
                false,
            ));
            let boxed_slot = body.temporary(wrapper_descriptor);
            body.store(wrapper_descriptor, boxed_slot);
            body.load(map_descriptor, map);
            body.load("Lkotlin/reflect/KProperty;", property);
            body.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/reflect/KProperty".to_owned(),
                "getName".to_owned(),
                "()Ljava/lang/String;".to_owned(),
                true,
            ));
            body.load(wrapper_descriptor, boxed_slot);
        }
        None => {
            body.load(map_descriptor, map);
            body.op(op::SWAP);
            body.insn(Insn::Method(
                op::INVOKEINTERFACE,
                "kotlin/reflect/KProperty".to_owned(),
                "getName".to_owned(),
                "()Ljava/lang/String;".to_owned(),
                true,
            ));
            body.load(value_descriptor, slot);
        }
    }
    body.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Map".to_owned(),
        "put".to_owned(),
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;".to_owned(),
        true,
    ));
    body.op(op::POP);
    body.line_again(line);
    Ok(())
}

/// The getter of a local `Delegates.observable` `var` (row 15u35a1ab): `getValue(null, $$delegatedProperties[index])`
/// through the `ReadWriteProperty` interface, the `Object` result cast and unboxed as the property's type. The
/// interface's parameters are erased, so the result is `Object`. Derived from kotlinc output (probe `obslocal15u35a1ab`:
/// `main$lambda$1(ReadWriteProperty)I`). The delegate is the parameter, loaded by the caller.
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
fn interface_delegate_read(
    body: &mut Code<'_>,
    facade: &str,
    index: usize,
    descriptor: &str,
) -> Result<(), String> {
    crate::class::interface_value_cast("a local `Delegates` property", descriptor)?;
    interface_property_load(body, facade, index);
    body.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "getValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;)Ljava/lang/Object;".to_owned(),
        true,
    ));
    unbox_result(body, descriptor)?;
    Ok(())
}

/// The setter of a local `Delegates.observable` `var` (row 15u35a1ab): `setValue(null, $$delegatedProperties[index],
/// boxed value)` through the `ReadWriteProperty` interface. Derived from kotlinc output (probe `obslocal15u35a1ab`:
/// `main$lambda$2(ReadWriteProperty, I)V`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
fn interface_delegate_write(
    body: &mut Code<'_>,
    facade: &str,
    index: usize,
    value_descriptor: &str,
    slot: u16,
) -> Result<(), String> {
    crate::class::interface_value_cast("a local `Delegates` property", value_descriptor)?;
    body.insn(Insn::Var(op::ALOAD, 0));
    interface_property_load(body, facade, index);
    body.load(value_descriptor, slot);
    box_value(body, value_descriptor);
    body.insn(Insn::Method(
        op::INVOKEINTERFACE,
        "kotlin/properties/ReadWriteProperty".to_owned(),
        "setValue".to_owned(),
        "(Ljava/lang/Object;Lkotlin/reflect/KProperty;Ljava/lang/Object;)V".to_owned(),
        true,
    ));
    Ok(())
}

/// Pushes `null` as `thisRef` and `$$delegatedProperties[index]` for an interface accessor (row 15u35a1ab).
fn interface_property_load(body: &mut Code<'_>, facade: &str, index: usize) {
    body.op(op::ACONST_NULL);
    body.insn(Insn::Field(
        op::GETSTATIC,
        facade.to_owned(),
        "$$delegatedProperties".to_owned(),
        "[Lkotlin/reflect/KProperty;".to_owned(),
    ));
    body.push_int(index as i32);
    body.op(op::AALOAD);
}

/// The accessor's `invokevirtual` on the delegate's class (`delegate`, a descriptor), with the erased descriptor
/// of the accessor (`(Ljava/lang/Object;Lkotlin/reflect/KProperty;)I` for `getValue`).
fn user_delegate_invoke(
    body: &mut Code<'_>,
    delegate: &str,
    user: &LocalAccessor<'_>,
) -> Result<(), String> {
    let mut parameters = String::new();
    for parameter in &user.accessor.params {
        parameters.push_str(&code::descriptor(&parameter.ty)?);
    }
    let returned = code::descriptor(&user.accessor.return_type)?;
    body.insn(Insn::Method(
        op::INVOKEVIRTUAL,
        delegate[1..delegate.len() - 1].to_owned(),
        user.accessor.name.clone(),
        format!("({parameters}){returned}"),
        false,
    ));
    Ok(())
}

/// The setter of a local delegated `var` (row 15u35a1): a private static method of the facade that takes the
/// hidden `name$delegate` and the value (`<set-?>`), and calls the user delegate's `setValue` with
/// `$$delegatedProperties[index]` as the property (derived from kotlinc output, probe `v`: `main$lambda$1(D, I)V`).
// Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/LocalDelegatedPropertiesLowering.kt
pub fn delegate_setter<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    line: u32,
    user: Option<&LocalAccessor<'a>>,
    map: Option<usize>,
    interface: Option<usize>,
) -> Result<MethodNode, String> {
    let mut body = Code::default();
    body.owner = code.owner.clone();
    let start = body.new_label();
    body.mark(start);
    let delegate = &function.params[0];
    let delegate_descriptor = code::descriptor(&delegate.ty)?;
    let value = &function.params[1];
    let value_descriptor = code::descriptor(&value.ty)?;
    body.anonymous_parameter(&delegate.name, &delegate_descriptor, start);
    let slot = body.anonymous_parameter(&value.name, &value_descriptor, start);
    body.line(line);
    if let Some(index) = interface {
        interface_delegate_write(&mut body, &code.owner, index, &value_descriptor, slot)?;
    } else {
        match (map, user) {
            // A `var` `Map` delegate (row 15u35a1aa): `Map.put` through the map, as the member setter
            // (`delegated_map_setter`), with the map and the property held in temporaries.
            (Some(index), _) => map_delegate_write(
                &mut body,
                line,
                index,
                &delegate_descriptor,
                &value_descriptor,
                slot,
            )?,
            (None, Some(user)) => {
                body.insn(Insn::Var(op::ALOAD, 0));
                user_delegate_load(&mut body, &code.owner, user);
                body.load(&value_descriptor, slot);
                // A `setValue` whose value parameter is `Any?` takes the boxed value (row 15r44a1a7).
                let parameter = user.accessor.params.get(2).ok_or_else(|| {
                    format!(
                        "{}: a local delegate without a setValue value",
                        function.name
                    )
                })?;
                let parameter = code::descriptor(&parameter.ty)?;
                adapt_accessor_value(
                    &mut body,
                    &value_descriptor,
                    &parameter,
                    &format!(
                        "{}: a local delegate whose setValue takes {parameter} for a {value_descriptor} property is not lowered yet (row 15r44a1a7)",
                        function.name
                    ),
                )?;
                user_delegate_invoke(&mut body, &delegate_descriptor, user)?;
            }
            (None, None) => {
                return Err(format!(
                    "{}: a local delegated `var` without a setter is not lowered yet (row 15u35a1aa)",
                    function.name
                ));
            }
        }
    }
    body.return_value("V");
    let end = body.new_label();
    body.mark(end);
    // A generic parameter (`MutableMap<String, Any?>`) gives a `Signature`, as the getter's does.
    let signature = if code::has_type_arguments(&delegate.ty) || code::has_type_arguments(&value.ty)
    {
        let delegate_signature = code::parameter_generic_descriptor(&delegate.ty, &[], facades)?;
        let value_signature = code::parameter_generic_descriptor(&value.ty, &[], facades)?;
        Some(format!("({delegate_signature}{value_signature})V"))
    } else {
        None
    };
    Ok(MethodNode {
        access: op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL,
        name: function.name.clone(),
        descriptor: format!("({delegate_descriptor}{value_descriptor})V"),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body.finish(end)),
    })
}

/// A lambda: its method is added to the code's lambdas, and the value is an `invokedynamic` that
/// makes the function object from that method. Returns the descriptor of the function interface.
pub fn lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
) -> Result<String, String> {
    lambda_with(code, facades, lambda, false, false)
}

/// `boxed_inputs`: the lambda is the function value of a wrapper (`sam_via_function`), whose primitive
/// parameters are their wrappers in its method (`Integer` for the `V = Int` of `HashMap<String, Int>`),
/// each use unboxing them (derived from kotlinc output, `mapint15s4i9`). `boxed_result`: the same
/// wrapper's SAM returns a type parameter, so the method returns the wrapper (`Integer` for
/// `computeIfAbsent(key) { it.length }`, `main$lambda$12(String)Integer`; derived from kotlinc output).
fn lambda_with<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    boxed_inputs: bool,
    boxed_result: bool,
) -> Result<String, String> {
    // A lambda that takes a value class over a primitive (`{ it.units * 2 }` for `(Qty) -> Int`) takes the box in its
    // method (`main$lambda$0(Qty)`), and unboxes it at each use (row 15u40e; derived from kotlinc output, probe `gp_qty`).
    // A function reference of one (row 15u39e10g) is the same method, through its class's bridge.
    // A suspend lambda (`sequence { yield(1) }`) is a state machine class, which only the shapes of its
    // rows build; the others are refused naming the row.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt
    let suspend = matches!(&lambda.ty, Type::Class { meta, .. } if meta.is_suspend());
    // A top-level property's initializer (`val top = sequence { .. }`, row 15u35f2a1): the lambda is named
    // after the property and enclosed by the facade alone (kotlinc writes `EnclosingMethod` with no method).
    let top_level_property = code
        .initializer_copy
        .as_ref()
        .is_some_and(|(kind, method)| kind == "special" && method == "<clinit>")
        && code.class_scope.is_some()
        && matches!(code.scope_enclosing, Some(None));
    let yields = crate::suspend::sequence_shape(lambda, &code.names).filter(|_| {
        code.frames.is_empty()
            && code.lambda_scope.is_empty()
            && !code.is_lambda
            && !code.anonymous_class
            && !code.public_inline
            // A lambda of a member property's initializer, or of an inlined copy, is not built yet (row 15u35f2a1).
            && (top_level_property
                || (code.class_scope.is_none() && code.initializer_copy.is_none()))
    });
    if suspend && yields.is_none() {
        let in_property = code.class_scope.is_some() || code.initializer_copy.is_some();
        let nested = !(code.frames.is_empty()
            && code.lambda_scope.is_empty()
            && !code.is_lambda
            && !code.anonymous_class
            && !code.public_inline);
        let row = crate::suspend::open_row(lambda, in_property, nested);
        return Err(format!("a suspend lambda is not lowered yet (row {row})"));
    }
    // A lambda is on the line of the call around it, or on its own line outside a call (and as a SAM
    // conversion), marked before its captured values are loaded.
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/PatchLambdaOffsetsLowering.kt:visitRichFunctionReference
    let anchor = match code.lambda_anchor {
        Some(line) if lambda.sam.is_none() => line,
        _ => lambda.line,
    };
    if anchor != 0 {
        code.line(anchor);
    }
    // A lambda given to a JDK member of a mapped collection class is a function value first, which
    // a wrapper method then adapts to the interface (derived from kotlinc output: `keys.removeIf { }`
    // has `remove$lambda$2` and `remove$lambda$3(Function1, Object)`).
    // A SAM conversion whose function type takes a value class of the module (`sortedWith { a, b -> .. }` over
    // `Cents`) is a function value too, adapted by a wrapper (derived from kotlinc output, probe a1: `main$lambda$0(Cents, Cents)`
    // and `main$lambda$1(Function2, Object, Object)`); an indy SAM would type its parameters as the underlying value.
    // A Kotlin `fun interface` over a type parameter instantiated to a value class is the indy of its method
    // taking the box (`main$lambda$0(LPrice;)Z`, indy `(LPrice;)Z`; derived from kotlinc output, probe
    // `target/probe-15u40e1b/min`). A value class over a reference (`Tag(String)`) is kotlinc's class
    // implementing the SAM (`MainKt$main$1`, `test-txdesME`), not lowered yet, so it keeps the wrapper.
    // A value class over a non-null reference (`Tag(String)`) is a `CONFLICT` too, so a Kotlin SAM takes the class
    // below (`MainKt$main$1`, `test-txdesME`), not the wrapper (row 15u40e1b1).
    let value_class_input = lambda.sam.as_ref().is_some_and(|(_, sam)| {
        function_types(&lambda.ty).is_ok_and(|(inputs, _)| {
            inputs.iter().any(|input| {
                let input = match input {
                    Type::Flexible(lower, _) => lower.as_ref(),
                    other => other,
                };
                // A Java SAM over a primitive value class is a wrapper only when its type has an `in` projection
                // (`sortedWith`'s `Comparator<in T>`); `sortDescending`'s `Comparator<T>` over `Rank(Int)` is the
                // indy of the lambda's body (derived from kotlinc output, probe `d16` / fixture `samvc15u35g2bca`).
                code::is_any_value_class(input)
                    && (lambda.sam_in_projection || !code::is_primitive_value_class(input))
                    // A reference value class is a class of its own (`value_sam_input`), not the wrapper below.
                    && code::is_primitive_value_class(input)
                    && sam.origin == kt_front::symbols::Origin::Java
            })
        })
    });
    if (lambda.sam_via_function || value_class_input)
        && let Some((owner, sam)) = &lambda.sam
    {
        let mut plain = lambda.clone();
        plain.sam = None;
        plain.sam_via_function = false;
        // The function value's parameter types are the front end's (`check/call.rs`, the SAM conversion of an argument).
        let function = lambda_with(
            code,
            facades,
            &plain,
            true,
            returns_type_parameter(&sam.return_type),
        )?;
        let result = if returns_type_parameter(&sam.return_type) {
            let (_, ret) = function_types(&lambda.ty)?;
            Some(boxed(&code::descriptor(&ret)?))
        } else {
            None
        };
        // The function value takes a value class over a reference as its underlying value (`Tag(String)` is a `String`),
        // so the wrapper unboxes such an input (`Some((class, nullable))`); other inputs are passed as before.
        let unboxed: Vec<Option<(String, bool)>> = function_types(&lambda.ty)
            .map(|(inputs, _)| {
                inputs
                    .iter()
                    .map(|ty| match ty {
                        // A Java SAM's parameter is a platform type (`Flexible`): its lower bound is the value class.
                        Type::Flexible(lower, _) => match lower.as_ref() {
                            Type::Class { id, nullable, .. }
                                if code::module_value_class_underlying(&id.internal_name())
                                    .is_some_and(|d| d.starts_with('L')) =>
                            {
                                Some((id.internal_name(), *nullable))
                            }
                            _ => None,
                        },
                        Type::Class { id, nullable, .. }
                            if code::module_value_class_underlying(&id.internal_name())
                                .is_some_and(|d| d.starts_with('L')) =>
                        {
                            Some((id.internal_name(), *nullable))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        return sam_wrapper(
            code,
            facades,
            owner,
            sam,
            &function,
            result.as_deref(),
            lambda.line,
            &unboxed,
        );
    }
    // Every lambda of a body takes the next ordinal of the body, as its class (if it is one) is named by it.
    let ordinal = std::mem::take(&mut code.reference_ordinal);
    code.reference_ordinal = ordinal + 1;
    let class_form = code.lambda_scope.is_empty()
        && lambda.sam.is_none()
        && lambda
            .captures
            .iter()
            .all(|capture| matches!(capture, Capture::Local { .. }));
    // A lambda of a public inline body may also capture the class's `this` or the extension receiver. A SAM
    // conversion is a class of the body too, which implements the functional interface (`MainKt$inlSam$1`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt
    let public_class_form = code.lambda_scope.is_empty()
        && lambda.captures.iter().all(|capture| {
            matches!(
                capture,
                Capture::Local { .. } | Capture::This | Capture::Receiver { .. }
            )
        });
    // A lambda of a public inline function's body, lowered in a call of it, is the class the function's owner
    // made (`SB$f$1`), which the call makes an instance of.
    if public_class_form
        && !code.frames.is_empty()
        && let Some(interface) =
            crate::reference::inline_lambda_instance(code, facades, lambda, ordinal)?
    {
        return Ok(interface);
    }
    let (params, ret) = function_types(&lambda.ty)?;
    let name = match code.lambda_scope.last_mut() {
        Some((base, count)) => {
            *count += 1;
            let name = format!("{base}${}", *count - 1);
            // The lambda takes a local class number of the inlined lambda it is in, which the
            // markers of the lambdas inlined after it count on from (`$match$1$2`).
            let marker_base = code.marker_base();
            *code.marker_counts.entry(marker_base).or_insert(0) += 1;
            name
        }
        None => {
            // A lambda in a local's initializer takes a number of the local's markers, which the inline calls
            // after it count on from (`val averages = xs.filter { }.groupBy { }` numbers `groupBy` as `$2`).
            // Derived from kotlinc output: fixture `lamnum15u38i`.
            if code.marker_local.is_some() && code.marker_scope.is_empty() {
                let marker_base = code.marker_base();
                *code.marker_counts.entry(marker_base).or_insert(0) += 1;
            }
            let ordinal = if !code.is_lambda
                && !code.anonymous_class
                && code.frames.is_empty()
                && let Some(pre) = lambda.lambda_ordinal
            {
                // A wrapper of a function value before this lambda took an ordinal too (`collectToMap$lambda$1`
                // is the wrapper, the lambda after it is `$lambda$2`; derived from kotlinc output, `gensam15s4i6b2`).
                let ordinal = pre + code.function_value_wrappers;
                facades.reserve_lambda(&code.owner, &code.function_name, ordinal);
                ordinal
            } else {
                code.next_lambda_index(facades)
            };
            if let Some(base) = &code.value_member_lambda_base {
                // A lambda of a member of a value class takes its method's JVM name, `-` as `_` (`scaled_impl$lambda$0`).
                // A lambda in a suspend lambda's body is named after `invokeSuspend` (`invokeSuspend$lambda$0`).
                format!("{base}$lambda${ordinal}")
            } else if code.is_lambda {
                format!("{}${ordinal}", code.function_name)
            } else {
                format!("{}$lambda${ordinal}", code.function_name)
            }
        }
    };
    // A lambda in a local's initializer (`val n = countBy(xs) { }`) is counted with the local's markers,
    // not with the method's unnamed ones (the inline call after it is `$main$2`, not `$main$3`).
    // Derived from kotlinc output: probe `q1` (`val lengths = countBy(raw) { it.length }`, then `sortedBy`).
    if code.marker_scope.is_empty() && code.marker_local.is_none() {
        code.method_markers += 1;
    }
    // A lambda takes a number of its method's class names too, as kotlinc numbers it before it is
    // known to be a class, so a reference after it is numbered after it.
    let invented = crate::reference::invented_name(code, lambda.local_number, &lambda.local_path);
    let number = if invented.is_some() {
        lambda.local_number
    } else if !code.is_lambda && code.frames.is_empty() && lambda.local_number != 0 {
        facades.reserve_reference(&code.owner, &code.function_name, lambda.local_number);
        lambda.local_number
    } else {
        facades.next_reference(&code.owner, &code.function_name)
    };
    // The state machine of a suspend lambda (`sequence { yield(..) }`, row 15u35f2a). Its class is named as kotlinc
    // names it: after the local whose initializer it is (`MainKt$main$gen$1`), else after the method and the number.
    if let Some(shape) = &yields {
        let name = match &invented {
            Some((name, _)) => name.clone(),
            None => format!("{}${}${number}", code.owner, code.function_name),
        };
        if let crate::suspend::Shape::General(general) = shape {
            return crate::suspend::general_lambda(code, facades, &name, general, lambda);
        }
        return crate::suspend::sequence_lambda(code, facades, &name, shape);
    }
    // A lambda of a public inline body is a class of its owner, as kotlinc makes it, when it captures
    // locals only (a SAM conversion is not lowered as a class yet).
    if code.public_inline && code.frames.is_empty() && public_class_form {
        return crate::reference::lambda_class(code, facades, lambda, number, ordinal);
    }
    // A lambda whose result is `Nothing` is a class too, as kotlinc makes it (its `invoke` returns `Void`).
    // So is a lambda that takes or returns a value class over a non-null reference, which
    // `LambdaMetafactory` cannot adapt (`TypeAdaptationConstraint.CONFLICT`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:getTypeAdaptationConstraint
    // A nullable one (`Email?` over `String`) is a class too (row 15u35g2bd; derived from kotlinc output, probes
    // `target/probe-15u35g2bd/v`: `(Order?) -> Email?`, `(Email?) -> String`, `(Order) -> Email?` are `$main$N$1`).
    let value_conflict = |ty: &kt_front::types::Type| {
        matches!(ty, kt_front::types::Type::Class { id, .. }
            if code::value_class_underlying(id).is_some_and(|u| u.starts_with('L') || u.starts_with('['))
                && code::value_class_underlying_non_null(id))
    };
    if class_form
        && (code::is_nothing(&ret)
            || params.iter().any(code::is_nothing)
            || params.iter().any(value_conflict)
            || value_conflict(&ret))
    {
        return crate::reference::nothing_lambda_class(code, facades, lambda, number, ordinal);
    }
    // A SAM conversion of a generic `fun interface` whose result is a value class over a reference is a class
    // too (row 15u40c5a; derived from kotlinc output, probes `samref15u40c5a`, capturing and nested in an inline
    // lambda: byte-identical). A primitive underlying (`Qty`) stays the indy with the box in its method (row 15u40c5).
    // A Kotlin SAM with a value class over a reference as its own result (`fun interface Mk { fun make(): Tag }`) is
    // one too: an inline class over a non-null reference is a `CONFLICT` as a return type (row 15u40e1b1).
    let value_sam_result = lambda.sam.as_ref().is_some_and(|(_, sam)| {
        returns_type_parameter(&sam.return_type) || sam.origin != kt_front::symbols::Origin::Java
    }) && code::is_module_value_class(&ret)
        && code::primitive_value_class_box(&ret).is_none()
        && code::is_value_class_type(&ret);
    // A Kotlin SAM whose parameter is a value class over a non-null reference is a class too: the mangled method
    // (`test-txdesME(String)Z`) and a bridge that unboxes the argument (`checkcast Tag; unbox-impl`). Derived from
    // kotlinc output, probes `target/probe-15u40e1b1/tag` and `tagpred`; upstream: `getTypeAdaptationConstraint`
    // (CONFLICT for an inline class over a non-null reference), so `LambdaMetafactory` cannot adapt it.
    let value_sam_input = params.iter().any(|ty| match ty {
        kt_front::types::Type::Flexible(lower, _) => value_conflict(lower),
        other => value_conflict(other),
    });
    // A Kotlin SAM whose result is `kotlin.Result` (`fun interface H { fun handle(x: Int): Result<String> }`) is a class
    // too: kotlinc writes `$main$h$1` with `INSTANCE` and the mangled method (`handle-IoAF18A`), not an `invokedynamic`
    // (derived from kotlinc output, probe `target/probe-15u35g2ba/p3.kt`; sweep `d40`, `s15u39e10a2b1`).
    if value_sam_result || value_sam_input || crate::reference::sam_result_is_kotlin_result(lambda)
    {
        return crate::reference::sam_value_class_instance(code, facades, lambda, number, ordinal);
    }
    let outer_this = outer_this_capture(code, lambda);
    let ctor_this = ctor_this_capture(code, lambda);
    let mut captured_descriptors = Vec::new();
    for capture in &lambda.captures {
        captured_descriptors.push(match capture {
            Capture::Local { id, .. } => code::local_descriptor(code, *id)?,
            Capture::This if outer_this.is_some() => outer_this
                .as_ref()
                .map(|(_, _, d)| d.clone())
                .unwrap_or_default(),
            Capture::This if ctor_this.is_some() => ctor_this
                .as_ref()
                .map(|(_, _, d)| d.clone())
                .unwrap_or_default(),
            // A lambda in a member of a value class captures the underlying value as `this`, not a box: the
            // member is a static method over it (derived from kotlinc output, probe `target/probe-15u39e7/p1`:
            // `scaled_impl$lambda$0(II)I`, the captured `$arg0` is `I`).
            Capture::This if code.value_this.is_some() => code
                .value_this
                .as_ref()
                .map(|(_, underlying)| underlying.clone())
                .unwrap_or_default(),
            Capture::This => match &code.this_class {
                Some(class) => format!("L{class};"),
                None => return Err("a lambda captures `this` in a static method".to_owned()),
            },
            Capture::Receiver { ty, .. } => code::descriptor(ty)?,
        });
    }
    let mut body = code.lambda_child(&name);
    body.invented = invented
        .as_ref()
        .and_then(|(class, _)| {
            class
                .strip_prefix(&format!("{}$", code.owner))
                .map(str::to_owned)
        })
        .or_else(|| {
            // A lambda of a method's body is named by its local class number, which is not its
            // ordinal plus one when a local function's lambdas share the ordinals
            // (`invoke$decorate$1` for `invoke$decorate$lambda$1`).
            // Kotlin: compiler/ir/backend.common/src/org/jetbrains/kotlin/backend/common/lower/InventNamesForLocalClasses.kt:visitFunctionExpression
            (!code.is_lambda
                && code.frames.is_empty()
                && code.lambda_scope.is_empty()
                && lambda.local_number != 0
                && lambda.local_path.is_empty())
            .then(|| format!("{}${}", code.function_name, lambda.local_number))
        });
    let start = body.new_label();
    body.mark(start);
    for (capture, descriptor) in lambda.captures.iter().zip(&captured_descriptors) {
        match capture {
            Capture::Local { id, .. } => {
                let captured = format!(
                    "${}",
                    code.names
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| "<local>".to_owned())
                );
                body.captured_parameter(*id, captured, descriptor, start);
            }
            Capture::This if code.value_this.is_some() => {
                // The underlying value is the lambda's first parameter, read by the body as the member's `this`.
                let slot = body.anonymous_parameter("$arg0", descriptor, start);
                body.value_this = Some((slot, descriptor.clone()));
            }
            Capture::This if ctor_this.is_some() => {
                let slot = body.anonymous_parameter("this$0", descriptor, start);
                body.this_slot = Some(slot);
                if let Some((_, outer, _)) = &ctor_this {
                    body.this_class = Some(outer.clone());
                    body.outer_field = None;
                    body.foreign_this = true;
                }
            }
            Capture::This => {
                let slot = body.anonymous_parameter("this$0", descriptor, start);
                body.this_slot = Some(slot);
                if let Some((outer, _, _)) = &outer_this {
                    body.this_class = Some(outer.clone());
                    body.outer_field = None;
                    body.foreign_this = true;
                }
            }
            Capture::Receiver { key, .. } => {
                let name = receiver_capture_name(code, *key)?;
                let slot = body.anonymous_parameter(&name, descriptor, start);
                body.receiver = Some(slot);
            }
        }
    }
    let mut parameter_descriptors = Vec::new();
    // A lambda with a receiver takes it first, as its function type's first parameter; `this` of
    // the lambda is that parameter.
    let declared = if let Some(receiver) = &lambda.receiver {
        let descriptor = code::descriptor(receiver)?;
        // A lambda that is an argument of a call names its receiver after the call (`$this$apply`, kotlinc's
        // inline `apply` and a user function alike); any other lambda's receiver is `<this>`.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:visitFunctionReference
        let receiver_name = lambda
            .receiver_name
            .as_ref()
            .map_or_else(|| "<this>".to_owned(), |name| format!("$this${name}"));
        let slot = body.anonymous_parameter(&receiver_name, &descriptor, start);
        body.receiver = Some(slot);
        // An array receiver (`Array<String>.() -> Int`, descriptor `[`) is a reference too (probe 15u48cabbabaa/rcv).
        if descriptor.starts_with(['L', '[']) && !code::is_nullable(receiver) {
            body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            body.insn(Insn::Ldc(Constant::String(receiver_name.clone())));
            body.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
        }
        parameter_descriptors.push(descriptor);
        &params[1..]
    } else {
        &params[..]
    };
    for (index, (id, ty)) in lambda.parameters.iter().zip(declared).enumerate() {
        let mut descriptor = code::descriptor(ty)?;
        // A value class over a primitive is the box in a lambda's method (`main$lambda$0(Qty)`), unboxed at each use.
        // A platform parameter of a SAM's function value (`Cents!`) is its lower bound here (derived from kotlinc output,
        // probe a1: `main$lambda$0(LCents;LCents;)I`).
        let ty = match ty {
            Type::Flexible(lower, _) => lower.as_ref(),
            other => other,
        };
        // A value class over a reference with a nullable underlying value (`kotlin.Result`, over `Any?`) is the box too:
        // `LambdaMetafactory` adapts it (no CONFLICT), so the method takes `Lkotlin/Result;` and unboxes at each use
        // (`main$lambda$0(Lkotlin/Result;)I`, `unbox-impl; astore_1`; derived from kotlinc output, probe
        // `target/probe-15h254b1/p3`). Upstream: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:computeParameterTypeAdaptationConstraint
        let reference_box = match ty {
            Type::Class {
                id,
                nullable: false,
                ..
            } if code::value_class_underlying(id).is_some_and(|u| u.starts_with('L'))
                && !code::value_class_underlying_non_null(id) =>
            {
                Some(format!("L{};", id.internal_name()))
            }
            _ => None,
        };
        if let Type::Class { id: class_id, .. } = ty
            && let Some(boxed_class) = code::primitive_value_class_box(ty).or(reference_box)
            && let Some(underlying) = code::value_class_underlying(class_id)
        {
            descriptor = boxed_class;
            body.value_class_locals.insert(*id, underlying);
        }
        // A SAM conversion's parameter that the SAM declares as a type parameter (`Comparator<Int>`'s
        // `compare(T, T)`) is the wrapper in the lambda's method (`main$lambda$0(Integer, Integer)`;
        // derived from kotlinc output, `z33`). A Kotlin `fun interface` over a type parameter instantiated to
        // a primitive keeps the primitive: `filterWith(nums) { it > 4 }` is `main$lambda$0(I)Z`, its indy
        // instantiated type `(Integer)Z` (probes `d21`, `s15u40e3`, `target/probe-15u40e1/p/a1`, `a4`); a Java
        // SAM keeps the wrapper (`java.util.function.Predicate<Int>` is `main$lambda$0(Integer)Z`, probe `a2`).
        let generic_input = lambda.sam.as_ref().is_some_and(|(_, sam)| {
            sam.origin == kt_front::symbols::Origin::Java
                && sam
                    .params
                    .get(index)
                    .is_some_and(|parameter| returns_type_parameter(&parameter.ty))
        });
        if (boxed_inputs || generic_input) && boxed(&descriptor) != descriptor {
            descriptor = boxed(&descriptor);
            body.boxed_locals.insert(*id);
        }
        if body.names.get(id).map(String::as_str) == Some("_") {
            body.unnamed_parameter(*id, &descriptor);
        } else {
            body.parameter(*id, &descriptor, start);
        }
        parameter_descriptors.push(descriptor);
    }
    // A platform parameter given to a non-null receiver is checked there (`it.isEmpty()`), as kotlinc
    // checks an `IMPLICIT_NOTNULL` value; derived from kotlinc output, `platit15s4i3`. The parameter is
    // a platform type when the lambda is a Java SAM's, or when its function type declares it so
    // (`HashSet.removeIf`, `check/call.rs`).
    // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/TypeOperatorLowering.kt:visitTypeOperator
    let platform_declared = sam_parameters_platform(lambda);
    for (id, ty) in lambda.parameters.iter().zip(declared) {
        if platform_declared || matches!(ty, Type::Flexible(..)) {
            body.platform_parameters.insert(*id);
        }
    }
    // A non-null reference parameter is checked on entry, as a parameter of a function is; so is
    // one of a type parameter whose bound is not nullable (`IN : Any`). A lambda converted to a Java
    // SAM method (`Predicate<Key> { it.name }`) has platform parameters, not checked.
    let platform_parameters = sam_parameters_platform(lambda);
    for (id, ty) in lambda.parameters.iter().zip(declared) {
        let Some((slot, descriptor)) = body.slots.get(id).cloned() else {
            continue;
        };
        // A value class over a primitive is never null, and kotlinc checks no entry for it (derived from kotlinc output, probe `gp_qty`).
        // An array parameter (`Array<String>`, descriptor `[`) is a reference too (probe 15u48cabbab).
        if descriptor.starts_with(['L', '['])
            && !platform_parameters
            && !body.value_class_locals.contains_key(id)
            && (matches!(
                ty,
                Type::Class {
                    nullable: false,
                    ..
                }
            ) || matches!(ty, Type::Param { .. }) && !code::is_nullable(ty))
        {
            let name = match body.names.get(id).map(String::as_str) {
                Some("_") => "<unused var>".to_owned(),
                Some(name) => name.to_owned(),
                None => String::new(),
            };
            body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
            body.insn(Insn::Ldc(Constant::String(name)));
            body.insn(Insn::Method(
                op::INVOKESTATIC,
                "kotlin/jvm/internal/Intrinsics".to_owned(),
                "checkNotNullParameter".to_owned(),
                "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
                false,
            ));
            body.entry_checked_parameters.insert(*id);
        }
    }
    let sam_void = lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| code::function_descriptor(sam).is_ok_and(|d| d.ends_with(")V")));
    // A SAM of a generic member (`Function<String, Int>.apply`) returns its type parameter, erased to `Object`,
    // so the lambda's primitive result is boxed in its method (`func$lambda$0(String)Integer`, `Integer.valueOf`).
    // Kotlin: compiler/ir/backend.jvm/src/org/jetbrains/kotlin/backend/jvm/lower/SamConversions? (erased SAM return)
    let generic_sam_result = lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| returns_type_parameter(&sam.return_type));
    // A Kotlin `fun interface` over a type parameter instantiated to a primitive returns the primitive
    // (`fold2(nums, 0) { acc, x -> acc + x }` is `main$lambda$7(II)I`; probes `d21`, `a9`); a Java SAM boxes it.
    let java_sam_result = lambda
        .sam
        .as_ref()
        .is_some_and(|(_, sam)| sam.origin == kt_front::symbols::Origin::Java);
    // A SAM method (not generic) that returns `kotlin.Result` is mangled (`h-IoAF18A`): its implementation
    // returns the underlying value, as kotlinc writes it (derived from kotlinc output, probe `p9`).
    let mangled_sam_result = !generic_sam_result
        && lambda.sam.as_ref().is_some_and(|(_, sam)| {
            matches!(&sam.return_type, Type::Class { id, nullable: false, .. } if id.internal_name() == "kotlin/Result")
        });
    let return_descriptor = if sam_void {
        "V".to_owned()
    } else if let Some(class_descriptor) = code::primitive_value_class_box(&ret) {
        // A value class over a primitive returned by a lambda, or as a SAM's type parameter, is the box (`main$lambda$0(I)LQty;`,
        // boxed by its `box-impl`; derived from kotlinc output, probes `gr_qty`, `gs_qty`).
        class_descriptor
    } else if mangled_sam_result {
        "Ljava/lang/Object;".to_owned()
    } else if let Some(class) = nullable_module_value_class(&ret) {
        // A nullable value class of the module over a reference (`{ it?.email }` of `Email?`) is returned as its box
        // (null or the box), so the implementation hands `Email` to the SAM's `Object` return; the underlying `String`
        // would reach the caller unboxed (`a`, not `Email(raw=a)`). Derived from kotlinc output, probe `p3`, row
        // 15u39e10i9b2. kotlinc returns `String` from `invoke-<hash>` and boxes it in its `invoke` bridge; rmt returns
        // the box from the implementation (same output, other bytes).
        format!("L{class};")
    } else if (generic_sam_result && java_sam_result) || boxed_result {
        boxed(&lambda_return(&ret)?)
    } else if !mangled_sam_result && crate::code::is_non_null_result(&ret) {
        // A lambda returning a non-null `kotlin.Result` returns its box (`intParser$lambda$0(String)Lkotlin/Result;`), as
        // kotlinc's lambda methods do; the `Function1` bridge erases it to `Object`. Derived from kotlinc output, probe
        // `target/probe-15u44e2/c06`.
        "Lkotlin/Result;".to_owned()
    } else {
        lambda_return(&ret)?
    };
    // kotlinc generates the lambda's method after the class's other methods: its inlined lines
    // are numbered when the class's methods are in order.
    let lines = facades.begin_lambda_lines(code.file);
    body.lambda_returns_non_null = matches!(
        ret,
        Type::Class {
            nullable: false,
            ..
        }
    );
    body.sam_mangled_result = mangled_sam_result;
    let in_lambda = facades.enter_lambda_method(true);
    let lowered = lower_body(
        &mut body,
        facades,
        &lambda.body,
        &return_descriptor,
        lambda.line,
    );
    facades.enter_lambda_method(in_lambda);
    let method_descriptor = format!(
        "({}{}){return_descriptor}",
        captured_descriptors.concat(),
        parameter_descriptors.concat()
    );
    facades.end_lambda_lines(code.file, lines, &name, &method_descriptor);
    lowered?;
    let end = body.new_label();
    body.mark(end);
    // The lambdas inside this one are methods of the class too, before this one, as kotlinc has them.
    // The getters of a lambda's local delegated properties come before every lambda of the facade, after the
    // earlier getters (derived from kotlinc output, fixture `nonlambdalazy15u35a2c`: `main$lambda$0$1`,
    // `main$lambda$1$1`, then `main$lambda$0$0`, ...).
    let mut nested = std::mem::take(&mut body.lambdas);
    let getters: Vec<MethodNode> = nested.drain(..body.delegate_getters).collect();
    let at = code.delegate_getters;
    code.lambdas.splice(at..at, getters);
    code.delegate_getters += body.delegate_getters;
    code.lambdas.extend(nested);
    let jvm_name = code::lambda_method_name(&code.owner, &name);
    code.lambdas.push(MethodNode {
        access: if facades.is_interface(&code.owner) {
            op::ACC_PRIVATE | op::ACC_STATIC
        } else {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        },
        name: jvm_name.clone(),
        descriptor: method_descriptor.clone(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body.finish(end)),
    });
    for capture in &lambda.captures {
        match capture {
            Capture::Local { id, .. } => {
                crate::code::load_capture(code, *id)?;
            }
            Capture::This if code.value_this.is_some() => {
                if let Some((slot, underlying)) = code.value_this.clone() {
                    code.load(&underlying, slot);
                }
            }
            Capture::This if ctor_this.is_some() => {
                if let Some((slot, _, descriptor)) = &ctor_this {
                    code.load(descriptor, *slot);
                }
            }
            Capture::This => {
                load_current_this(code)?;
                if let Some((_, field, descriptor)) = &outer_this
                    && let Some(class) = code.this_class.clone()
                {
                    code.insn(Insn::Field(
                        op::GETFIELD,
                        class,
                        field.clone(),
                        descriptor.clone(),
                    ));
                }
            }
            Capture::Receiver { key, ty } => {
                load_receiver(code, *key, ty)?;
            }
        }
    }
    // A lambda converted to a functional interface implements its abstract method, with its own
    // descriptor; a function type's lambda implements `invoke` of `FunctionN`, erased to `Object`.
    let (interface, method, erased) = (
        lambda_interface(lambda, &lambda.ty)?,
        lambda_method(lambda),
        lambda_erased(lambda, params.len())?,
    );
    let instantiated = if lambda.sam.is_some() {
        let erased_close = erased.rfind(')').unwrap_or(0);
        let erased_params = split_descriptor_params(&erased[1..erased_close]);
        let erased_ret = &erased[erased_close + 1..];
        let params_part: String = parameter_descriptors
            .iter()
            .enumerate()
            .map(|(i, desc)| match erased_params.get(i).map(String::as_str) {
                Some(ep) if !ep.starts_with('L') && !ep.starts_with('[') => desc.clone(),
                _ => boxed(desc),
            })
            .collect();
        let ret_part = if !erased_ret.starts_with('L') && !erased_ret.starts_with('[') {
            erased_ret.to_owned()
        } else {
            boxed(&return_descriptor)
        };
        format!("({params_part}){ret_part}")
    } else {
        format!(
            "({})",
            parameter_descriptors
                .iter()
                .map(|descriptor| boxed(descriptor))
                .collect::<String>()
        ) + &boxed(&return_descriptor)
    };
    // The method is in the class that holds the lambda's code (the state machine of a suspend lambda, else the facade).
    let holder = code
        .lambda_owner
        .clone()
        .unwrap_or_else(|| code.owner.clone());
    let implementation = Handle {
        tag: op::H_INVOKESTATIC,
        owner: holder.clone(),
        name: jvm_name,
        descriptor: method_descriptor,
        is_interface: facades.is_interface(&holder),
    };
    let bootstrap = Handle {
        tag: op::H_INVOKESTATIC,
        owner: "java/lang/invoke/LambdaMetafactory".to_owned(),
        name: "metafactory".to_owned(),
        descriptor: METAFACTORY.to_owned(),
        is_interface: false,
    };
    code.insn(Insn::InvokeDynamic(
        method,
        format!("({}){interface}", captured_descriptors.concat()),
        bootstrap,
        vec![
            Constant::MethodType(erased),
            Constant::Handle(implementation),
            Constant::MethodType(instantiated),
        ],
    ));
    Ok(interface)
}

/// The SAM conversion of a function value on the stack: a static method of the class takes the
/// function (`$tmp0`) and the interface method's parameters (`p0`, ..), calls `invoke`, and returns
/// its value as the interface method's result; an `invokedynamic` makes the interface value of it.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt
#[allow(clippy::too_many_arguments)]
pub(crate) fn sam_wrapper<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    owner: &kt_front::names::ClassId,
    sam: &kt_front::symbols::FunctionSymbol<'a>,
    function: &str,
    result: Option<&str>,
    line: u32,
    unboxed: &[Option<(String, bool)>],
) -> Result<String, String> {
    let ordinal = code.next_lambda_index(facades);
    code.function_value_wrappers += 1;
    let name = if code.is_lambda {
        format!("{}${ordinal}", code.function_name)
    } else {
        format!("{}$lambda${ordinal}", code.function_name)
    };
    let erased = code::function_descriptor(sam)?;
    let close = erased.rfind(')').unwrap_or(0);
    let erased_params = split_descriptor_params(&erased[1..close]);
    let erased_ret = erased[close + 1..].to_owned();
    // A generic method's wrapper returns the boxed type the lambda gives (`Integer` for `V = Int`), not
    // `Object`, and casts the call's result to it (derived from kotlinc output, `samcheck15s4i`).
    let erased_ret = match (erased_ret.as_str(), result) {
        (OBJECT, Some(boxed)) => boxed.to_owned(),
        _ => erased_ret,
    };
    let descriptor = format!("({function}{}){erased_ret}", erased_params.concat());
    let mut body = code.lambda_child(&name);
    let start = body.new_label();
    body.mark(start);
    let function_slot = body.anonymous_parameter("$tmp0", function, start);
    let mut slots = Vec::new();
    for (index, parameter) in erased_params.iter().enumerate() {
        slots.push((
            body.anonymous_parameter(&format!("p{index}"), parameter, start),
            parameter.clone(),
        ));
    }
    if line != 0 {
        body.line(line);
    }
    body.insn(Insn::Var(op::ALOAD, i32::from(function_slot)));
    for (index, (slot, parameter)) in slots.iter().enumerate() {
        body.load(parameter, *slot);
        // A value class over a reference is unboxed before the call: the function value's implementation takes the
        // underlying `String`, so the box would fail its `checkcast String`. A nullable one is unboxed null-safely
        // (`checkcast Tag; dup; ifnull; unbox-impl; goto; pop; aconst_null`), as the bridges of round 160 do (derived
        // from kotlinc output, probe `target/probe-15u35g2bcab`: `Tag.unbox-impl` in the bridge `compare(Object, Object)`).
        if let Some(Some((class, nullable))) = unboxed.get(index) {
            let underlying = code::module_value_class_underlying(class).unwrap_or_default();
            body.insn(Insn::Type(op::CHECKCAST, class.clone()));
            if *nullable {
                let null = body.new_label();
                let end = body.new_label();
                body.op(op::DUP);
                body.insn(Insn::Jump(op::IFNULL, null));
                body.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    class.clone(),
                    "unbox-impl".to_owned(),
                    format!("(){underlying}"),
                    false,
                ));
                body.insn(Insn::Jump(op::GOTO, end));
                body.mark(null);
                body.op(op::POP);
                body.op(op::ACONST_NULL);
                body.mark(end);
            } else {
                body.insn(Insn::Method(
                    op::INVOKEVIRTUAL,
                    class.clone(),
                    "unbox-impl".to_owned(),
                    format!("(){underlying}"),
                    false,
                ));
            }
            continue;
        }
        if !parameter.starts_with(['L', '[']) {
            box_value(&mut body, parameter);
        }
    }
    let arity = erased_params.len();
    body.insn(Insn::Method(
        op::INVOKEINTERFACE,
        function[1..function.len() - 1].to_owned(),
        "invoke".to_owned(),
        format!("({})Ljava/lang/Object;", OBJECT.repeat(arity)),
        true,
    ));
    match erased_ret.as_str() {
        "V" => {
            body.op(op::POP);
            body.op(op::RETURN);
        }
        ret if !ret.starts_with(['L', '[']) => {
            unbox_result(&mut body, ret)?;
            body.return_value(ret);
        }
        ret => {
            if ret != OBJECT {
                body.insn(Insn::Type(op::CHECKCAST, ret[1..ret.len() - 1].to_owned()));
            }
            body.return_value(ret);
        }
    }
    let end = body.new_label();
    body.mark(end);
    code.lambdas.push(MethodNode {
        access: if facades.is_interface(&code.owner) {
            op::ACC_PRIVATE | op::ACC_STATIC
        } else {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        },
        name: name.clone(),
        descriptor: descriptor.clone(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body.finish(end)),
    });
    let interface = format!("L{};", code::jvm_name(&owner.internal_name()));
    let implementation = Handle {
        tag: op::H_INVOKESTATIC,
        owner: code.owner.clone(),
        name,
        descriptor,
        is_interface: facades.is_interface(&code.owner),
    };
    let bootstrap = Handle {
        tag: op::H_INVOKESTATIC,
        owner: "java/lang/invoke/LambdaMetafactory".to_owned(),
        name: "metafactory".to_owned(),
        descriptor: METAFACTORY.to_owned(),
        is_interface: false,
    };
    code.insn(Insn::InvokeDynamic(
        code::method_name(sam),
        format!("({function}){interface}"),
        bootstrap,
        vec![
            Constant::MethodType(erased),
            Constant::Handle(implementation),
            // The instantiated type is the wrapper's own signature (`(Object)Integer`).
            Constant::MethodType(format!("({}){erased_ret}", erased_params.concat())),
        ],
    ));
    Ok(interface)
}

/// A callable reference to a Kotlin function given to a mapped JDK interface method (`Map.merge(k, 1, ::add)`)
/// or to a Java SAM with an `in` projection whose parameters are not `Any?`: the reference is its function
/// value (`FunctionN`, cast to it as kotlinc does), which `sam_wrapper` adapts to the interface. Derived from
/// kotlinc 2.4.21 output (`mergeAdd` of `samref15s4i16`, `mergeAdd$lambda$0(Function2, Object, Object)Integer`);
/// the function value is the reference's own class, lowered as a value.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:getLambdaMetafactoryArguments
pub(crate) fn reference_via_function<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    reference: &Expr<'a>,
    interface: &kt_front::names::ClassId,
    method: &FunctionSymbol<'a>,
    line: u32,
) -> Result<String, String> {
    // Only a Kotlin function's reference is a function value here: a Java member's (`Integer::sum`) is a class
    // of its own, not lowered yet.
    if !matches!(
        reference,
        Expr::CallableReference {
            target: kt_front::fir::CallableTarget::Function(function),
            ..
        } if matches!(function.origin, Origin::Source { .. })
            || crate::reference::is_library_reference(function)
            || crate::reference::is_builtin_member_reference(function)
    ) {
        return Err(format!(
            "a callable reference given to the Java interface method {} is a Java or library member, not lowered yet (row 15s4i16g2)",
            method.name
        ));
    }
    let mut plain = reference.clone();
    if let Expr::CallableReference {
        sam, via_function, ..
    } = &mut plain
    {
        *sam = None;
        *via_function = false;
    }
    // A reference's type is a `KFunctionN` (`kotlin.reflect`) of the same type arguments as its `FunctionN`.
    let Type::Class { args, .. } = reference.ty() else {
        return Err(
            "a callable reference of a Java functional interface is not lowered yet (row 15s4i16g3)"
                .to_owned(),
        );
    };
    let mut types = args
        .iter()
        .map(|argument| match argument {
            TypeArg::Type(_, argument) => Ok(argument.clone()),
            TypeArg::Star => Err("a star-projected function type is not lowered yet".to_owned()),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let result = types
        .pop()
        .ok_or_else(|| "a callable reference has no result type".to_owned())?;
    let inputs = types;
    let function = format!("Lkotlin/jvm/functions/Function{};", inputs.len());
    let pushed = expression(code, facades, &plain)?;
    if pushed != function {
        code.insn(Insn::Type(
            op::CHECKCAST,
            function[1..function.len() - 1].to_owned(),
        ));
    }
    let boxed_result = if returns_type_parameter(&method.return_type) {
        Some(boxed(&code::descriptor(&result)?))
    } else {
        None
    };
    sam_wrapper(
        code,
        facades,
        interface,
        method,
        &function,
        boxed_result.as_deref(),
        line,
        &[],
    )
}

/// A callable reference to a Kotlin function given to a Java functional interface (`Thread(::run2)`,
/// `Optional.filter("abc"::equals)`, `executor.submit(::task)`): no wrapper and no class. The value is an
/// `invokedynamic` of the interface method through `LambdaMetafactory`, whose implementation is a
/// private static bridge `<owner fn>$<name>` of the enclosing class: it takes the bound receiver (as
/// `<this>`, checked for `null`) and the function's parameters, calls the function and returns its value.
/// The bridge has the function's own JVM types; the instantiated method type is its parameters and result.
/// Derived from kotlinc output (fixtures `samref15s4i16b`, `samref15s4i16c`, `samref15s4i16bdup`,
/// `samref15s4i16bother`, `samref15s4i16bcall`, `samref15s4i16cmember`, `samref15s4i16cext`,
/// `samref15s4i16canyproj`). A reference is a direct indy for an invariant SAM type, and for an `in`
/// projection only when the reference's parameters are `Any?` (kotlinc: `removeIf(c::check2(Any?))`
/// and `filter(c::check3(Any?))` are indy, `filter(c::check(String))` is a class); upstream reads that
/// projection in `LambdaMetafactoryArguments.kt:getLambdaMetafactoryArguments`.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/FunctionReferenceLowering.kt:setIndyDataIfPossible
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/indy/LambdaMetafactoryArguments.kt:getLambdaMetafactoryArguments
#[allow(clippy::too_many_arguments)]
pub(crate) fn java_sam_reference<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    function: &FunctionSymbol<'a>,
    bound: Option<&Expr<'a>>,
    interface: &kt_front::names::ClassId,
    method: &FunctionSymbol<'a>,
    projected: bool,
    line: u32,
) -> Result<String, String> {
    let unsupported = |why: &str| {
        format!(
            "a callable reference to {} given to the Java interface of {} is not lowered yet ({why}) (row 15s4i16d)",
            function.name, method.name
        )
    };
    if code.is_lambda || matches!(code.function_name.as_str(), "<clinit>" | "<init>") {
        return Err(unsupported("in a lambda or an initializer"));
    }
    // A top-level function is a source one; a member may be a library class's (`String.equals`).
    let source_file = match function.origin {
        Origin::Source { file } => Some(file),
        _ => None,
    };
    let library_member = matches!(function.owner, Owner::Class(_))
        && matches!(function.origin, Origin::Builtin | Origin::Kotlin);
    if source_file.is_none() && !library_member {
        return Err(unsupported(
            "a Java function or a library top-level function",
        ));
    }
    if function.flags.inline
        || function.flags.suspend
        || function.flags.external
        || function.visibility == Visibility::Private
        || function
            .params
            .iter()
            .any(|p| p.has_default || p.vararg_element.is_some())
    {
        return Err(unsupported(
            "an inline, suspend, private member, default or vararg function",
        ));
    }
    let facade = match &function.owner {
        Owner::Package { .. } => {
            let file = source_file.ok_or_else(|| unsupported("a library top-level function"))?;
            facades
                .get(file)
                .ok_or_else(|| format!("{}: the file of the function is unknown", function.name))?
                .clone()
        }
        Owner::Class(class) if !facades.is_interface(&code::jvm_name(&class.internal_name())) => {
            code::jvm_name(&class.internal_name())
        }
        Owner::Class(_) => return Err(unsupported("a member of an interface")),
        Owner::Local(_) => return Err(unsupported("a local function")),
    };
    if function.visibility == Visibility::Private && facade != code.owner {
        return Err(unsupported("a private function of another file"));
    }
    // Which receiver the bridge takes: the bound value of a member or of an extension.
    let receiver = match (&function.owner, function.receiver.is_some(), bound) {
        (Owner::Package { .. }, true, Some(bound)) | (Owner::Class(_), false, Some(bound)) => {
            let ty = bound.ty();
            if code::is_nullable(&ty) || matches!(ty, Type::Flexible(..)) {
                return Err(unsupported("a nullable or platform receiver"));
            }
            let descriptor = code::descriptor(&ty)?;
            let expected = match (&function.owner, &function.receiver) {
                (_, Some(receiver)) => code::descriptor(receiver)?,
                _ => format!("L{facade};"),
            };
            if descriptor != expected {
                return Err(unsupported(
                    "a receiver of another class than the function's",
                ));
            }
            Some(descriptor)
        }
        (Owner::Package { .. }, false, None) if bound.is_none() => None,
        // An unbound member or extension is a class or a wrapper, not a bridge.
        _ => return Err(unsupported("an unbound member or extension")),
    };
    if projected
        && function
            .params
            .iter()
            .any(|p| code::parameter_descriptor(p).is_ok_and(|d| d != OBJECT))
    {
        return Err(format!(
            "a callable reference to {} given to the Java interface of {} with a projected type is a wrapper, not lowered yet (row 15s4i16a)",
            function.name, method.name
        ));
    }
    // The function's parameters: a reference type that is not nullable is checked by the function, which
    // the bridge does not repeat here (not derived), so it is refused.
    let mut value_params = Vec::new();
    for parameter in &function.params {
        let descriptor = code::parameter_descriptor(parameter)?;
        if descriptor.starts_with(['L', '[']) && !code::is_nullable(&parameter.ty) {
            return Err(unsupported("a non-null reference parameter"));
        }
        if code::is_value_class_type(&parameter.ty) {
            return Err(unsupported("a value class parameter"));
        }
        value_params.push(descriptor);
    }
    let target = code::function_descriptor(function)?;
    let target_close = target.rfind(')').unwrap_or(0);
    let target_return = target[target_close + 1..].to_owned();
    // The interface method's erased signature, and the bridge's result.
    let erased = code::function_descriptor(method)?;
    let erased_close = erased.rfind(')').unwrap_or(0);
    let erased_params = split_descriptor_params(&erased[1..erased_close]);
    let erased_return = erased[erased_close + 1..].to_owned();
    if erased_params.len() != value_params.len() {
        return Err(unsupported(
            "a parameter count that differs from the interface method's",
        ));
    }
    for (erased_param, value_param) in erased_params.iter().zip(&value_params) {
        let compatible = erased_param == value_param
            || (erased_param == OBJECT && value_param.starts_with(['L', '[']));
        if !compatible {
            return Err(unsupported("a parameter that needs boxing or a cast"));
        }
    }
    let instantiated_return = match (erased_return.as_str(), target_return.as_str()) {
        ("V", "V") => "V".to_owned(),
        ("V", _) | (_, "V") => {
            return Err(unsupported("a result that is not `Unit` on both sides"));
        }
        (erased, returned) if erased == returned => returned.to_owned(),
        (OBJECT, returned) if returned.starts_with(['L', '[']) => returned.to_owned(),
        _ => return Err(unsupported("a result that needs boxing or a cast")),
    };
    // The bridge is named after the enclosing function and the referenced one (`main$run2`); a second
    // reference to the same one is `main$run2$0`, as kotlinc numbers them.
    let base = format!("{}${}", code.function_name, function.name);
    let index = facades.next_lambda(&code.owner, &base);
    let name = if index == 0 {
        base
    } else {
        format!("{base}${}", index - 1)
    };
    let value_descriptors = value_params.concat();
    let bridge_descriptor = format!(
        "({}{value_descriptors}){instantiated_return}",
        receiver.clone().unwrap_or_default()
    );
    let instantiated = format!("({value_descriptors}){instantiated_return}");
    let mut body = code.lambda_child(&name);
    let start = body.new_label();
    body.mark(start);
    let receiver_slot = receiver
        .as_ref()
        .map(|descriptor| body.anonymous_parameter("<this>", descriptor, start));
    let mut slots = Vec::new();
    for (index, descriptor) in value_params.iter().enumerate() {
        slots.push((
            body.anonymous_parameter(&format!("p{index}"), descriptor, start),
            descriptor.clone(),
        ));
    }
    if let Some(slot) = receiver_slot {
        body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
        body.insn(Insn::Ldc(Constant::String("<this>".to_owned())));
        body.insn(Insn::Method(
            op::INVOKESTATIC,
            "kotlin/jvm/internal/Intrinsics".to_owned(),
            "checkNotNullParameter".to_owned(),
            "(Ljava/lang/Object;Ljava/lang/String;)V".to_owned(),
            false,
        ));
    }
    body.line(line);
    if let Some(slot) = receiver_slot {
        body.insn(Insn::Var(op::ALOAD, i32::from(slot)));
    }
    for (slot, descriptor) in &slots {
        body.load(descriptor, *slot);
    }
    match &function.owner {
        Owner::Class(_) => body.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            facade.clone(),
            code::method_name(function),
            target.clone(),
            false,
        )),
        _ => body.insn(Insn::Method(
            op::INVOKESTATIC,
            facade.clone(),
            code::method_name(function),
            target.clone(),
            false,
        )),
    }
    body.return_value(&instantiated_return);
    let end = body.new_label();
    body.mark(end);
    code.lambdas.push(MethodNode {
        access: if facades.is_interface(&code.owner) {
            op::ACC_PRIVATE | op::ACC_STATIC
        } else {
            op::ACC_PRIVATE | op::ACC_STATIC | op::ACC_FINAL
        },
        name: name.clone(),
        descriptor: bridge_descriptor.clone(),
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body.finish(end)),
    });
    if let Some(bound) = bound {
        expression(code, facades, bound)?;
    }
    let interface_descriptor = format!("L{};", code::jvm_name(&interface.internal_name()));
    let implementation = Handle {
        tag: op::H_INVOKESTATIC,
        owner: code.owner.clone(),
        name,
        descriptor: bridge_descriptor,
        is_interface: facades.is_interface(&code.owner),
    };
    let bootstrap = Handle {
        tag: op::H_INVOKESTATIC,
        owner: "java/lang/invoke/LambdaMetafactory".to_owned(),
        name: "metafactory".to_owned(),
        descriptor: METAFACTORY.to_owned(),
        is_interface: false,
    };
    code.insn(Insn::InvokeDynamic(
        code::method_name(method),
        format!("({}){interface_descriptor}", receiver.unwrap_or_default()),
        bootstrap,
        vec![
            Constant::MethodType(erased),
            Constant::Handle(implementation),
            Constant::MethodType(instantiated),
        ],
    ));
    Ok(interface_descriptor)
}

pub(crate) fn split_descriptor_params(mut rest: &str) -> Vec<String> {
    let mut params = Vec::new();
    while !rest.is_empty() {
        let mut len = 0;
        while rest.as_bytes().get(len) == Some(&b'[') {
            len += 1;
        }
        if rest.as_bytes().get(len) == Some(&b'L') {
            len = rest[len..].find(';').map_or(rest.len(), |i| len + i + 1);
        } else {
            len += 1;
        }
        params.push(rest[..len].to_owned());
        rest = &rest[len..];
    }
    params
}

/// A call of a function value, `f(a, b)`: the receiver, the arguments boxed, `FunctionN.invoke`, and
/// the result read back from its box.
#[allow(clippy::too_many_arguments)]
pub fn invoke<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    receiver: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    args: &[Argument<'a>],
    result: &Type,
    call_line: u32,
    erased: bool,
) -> Result<String, String> {
    let receiver_type = receiver.ty();
    if !is_function_type(&receiver_type) {
        // A class that implements a function type (`class Mode : (In) -> Out`) is called through
        // the `FunctionN` interface it implements, and its result is cast to the call's type.
        return invoke_implementor(code, facades, receiver, function, args, result, call_line);
    }
    let (params, ret) = function_types(&receiver_type)?;
    if params.len() != args.len() {
        return Err(format!(
            "{}: the arguments of a function value do not match its type",
            function.name
        ));
    }
    let interface = function_interface(&receiver_type)?;
    if call_line != 0 && receiver.line() != 0 && receiver.line() != call_line {
        code.line(receiver.line());
    }
    let mut receiver_descriptor = expression(code, facades, receiver)?;
    // The receiver stays on the stack while the arguments are lowered: an inline call among them spills it.
    let operands_before = code.operands.len();
    code.operands.push(receiver_descriptor.clone());
    // A property of a function type is cast to its interface before it is invoked, as kotlinc casts it. So is a call
    // whose generic result is erased to `Object` (`ops.getValue("+")(2, 2)`: `checkcast Function2` after
    // `MapsKt.getValue`; derived from kotlinc output, probe h1a).
    if (matches!(receiver, Expr::GetProperty { .. })
        || (receiver_descriptor == "Ljava/lang/Object;" && matches!(receiver, Expr::Call { .. })))
        && receiver_descriptor.starts_with('L')
        && receiver_descriptor != interface
    {
        code.insn(Insn::Type(
            op::CHECKCAST,
            interface[1..interface.len() - 1].to_owned(),
        ));
        receiver_descriptor = interface.clone();
    }
    if receiver_descriptor != interface {
        return Err("a function value of another representation is not lowered yet".to_owned());
    }
    if call_line != 0 && call_line != receiver.line() {
        code.line(call_line);
    }
    let mut moved = false;
    for (argument, parameter) in args.iter().zip(&params) {
        let Argument::Value(value) = argument else {
            return Err(format!(
                "{}: only plain arguments are lowered yet",
                function.name
            ));
        };
        if value.line() != 0 {
            code.line(value.line());
            if value.line() != call_line {
                moved = true;
            }
        }
        // An inline call whose value class result is boxed for the function value's argument (`f(Result.success(4))`)
        // writes no line entry at its expansion end: the box follows it, and the invoke takes the call's line again
        // (derived from kotlinc output, probe `target/probe-15h254b1/p3`: `line 3: 21`, the `invoke`, not `18`, the `box-impl`).
        let defer_box = call_line != 0
            && matches!(value, Expr::Call { function, .. } if function.flags.inline)
            && code::is_value_class_type(&value.ty())
            && !code::is_primitive_value_class(&value.ty());
        if defer_box {
            code.defer_call_line = true;
        }
        let pushed_result = expression(code, facades, value);
        code.defer_call_line = false;
        let mut pushed = match pushed_result {
            Ok(pushed) => pushed,
            Err(error) => {
                code.operands.truncate(operands_before);
                return Err(error);
            }
        };
        // The boxed result of another function value's call is passed in its box: kotlinc does not
        // unbox it to box it again (`b(a("12"))` with `a: (String) -> Int`; derived from kotlinc
        // output).
        let kept_boxed =
            code::is_function_invoke(value) && !pushed.starts_with(['L', '[']) && code.drop_unbox();
        if kept_boxed {
            pushed = OBJECT.to_owned();
        }
        // A reference is passed as it is: the function type's invoke takes an `Object`, so a generic result is not
        // cast to the parameter's type, as kotlinc does not.
        if kept_boxed {
            // Passed in its box.
        } else if pushed.starts_with('L') && code::descriptor(parameter)?.starts_with('L') {
            if code::is_function_invoke(value) {
                code.drop_checkcast();
            }
        } else if pushed != code::descriptor(parameter)?
            && !(code::descriptor(parameter)?.starts_with('L') && pushed.len() == 1)
        {
            // A primitive argument of an `Any?` parameter is boxed below, as its `Object` parameter takes it
            // (derived from kotlinc output, probe `g5` of row 15s4i16g5: `Integer.valueOf(1)` then `invoke`).
            return Err(format!(
                "{}: an argument of a function value has another type",
                function.name
            ));
        }
        // A value class of the module is boxed by its `box-impl` (`f(Sku("a"))`: `constructor-impl; box-impl;
        // invokeinterface Function1.invoke`; derived from kotlinc output, row 15u39e10h); before, the bare
        // `String` reached the lambda, which casts it to `Sku` (ClassCastException).
        let boxed = if kept_boxed {
            box_value(code, &pushed)
        } else {
            code::box_for(code, &pushed, &value.ty())
        };
        code.operands.push(boxed);
        if defer_box {
            code.line_again(call_line);
        }
    }
    code.operands.truncate(operands_before);
    if moved && call_line != 0 {
        code.line(call_line);
    } else if call_line != 0 && code.source_reset_at == Some(code.line_count()) {
        // An argument that is an inline call with a lambda (`m(pick(p) { it.first })`) resets the
        // line, so the invoke marks the call's line again.
        // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ExpressionCodegen.kt:markLineNumberAfterInlineIfNeeded
        let mapped = code.map_line(call_line);
        code.line_mark(mapped);
    }
    code.insn(Insn::Method(
        op::INVOKEINTERFACE,
        interface
            .trim_start_matches('L')
            .trim_end_matches(';')
            .to_owned(),
        "invoke".to_owned(),
        format!("({})Ljava/lang/Object;", OBJECT.repeat(params.len())),
        true,
    ));
    let call_result = result;
    // A `Unit` result is the object that is dropped: it is popped without a cast.
    let result = match &ret {
        Type::Class {
            id,
            nullable: false,
            ..
        } if id.internal_name() == "kotlin/Unit" => "V".to_owned(),
        other => code::descriptor(other)?,
    };
    // A primitive return read as the nullable `Int?` of a safe call (`ops["max"]?.invoke(3, 9)`) stays in its box:
    // `checkcast Integer`, with no `intValue` and no re-boxing (derived from kotlinc output, row 15u48db).
    if let Type::Class { nullable: true, .. } = call_result
        && let Type::Class {
            nullable: false, ..
        } = &ret
        && let Ok(primitive) = code::descriptor(&ret)
        && primitive.len() == 1
        && primitive != "V"
    {
        let wrapper = boxed(&primitive);
        code.insn(Insn::Type(
            op::CHECKCAST,
            wrapper[1..wrapper.len() - 1].to_owned(),
        ));
        return Ok(wrapper);
    }
    // A value class of the module comes back boxed: `checkcast Sku; unbox-impl` (derived from kotlinc output,
    // row 15u39e10h).
    if let Type::Class {
        id,
        nullable: false,
        ..
    } = &ret
        && code::is_module_value_class(&ret)
        && let Some(underlying) = code::value_class_underlying(id)
    {
        code.insn(Insn::Type(op::CHECKCAST, id.internal_name()));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            id.internal_name(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        return Ok(underlying);
    }
    // `println(f(null))` of `(Order?) -> Email?`: the `Object` of `invoke` is passed as it is, with no `checkcast`
    // and no unboxing (derived from kotlinc output, row 15u35g2bda).
    if erased {
        return Ok(OBJECT.to_owned());
    }
    // A nullable value class of the module over a reference comes back as its box or `null`: `checkcast Email; dup;
    // ifnull; unbox-impl; goto; pop; aconst_null`, the underlying value on both paths (derived from kotlinc output,
    // row 15u39e10i9b2: `f(o)` of `(Order?) -> Email?` is a `checkcast` of the `Object`, not of `String`).
    if let Some(class) = nullable_module_value_class(&ret)
        && let Some(underlying) = code::module_value_class_underlying(&class)
    {
        let null = code.new_label();
        let end = code.new_label();
        code.insn(Insn::Type(op::CHECKCAST, class.clone()));
        code.op(op::DUP);
        code.insn(Insn::Jump(op::IFNULL, null));
        code.insn(Insn::Method(
            op::INVOKEVIRTUAL,
            class.clone(),
            "unbox-impl".to_owned(),
            format!("(){underlying}"),
            false,
        ));
        code.insn(Insn::Jump(op::GOTO, end));
        code.mark(null);
        code.op(op::POP);
        code.op(op::ACONST_NULL);
        code.mark(end);
        return Ok(underlying);
    }
    unbox_result(code, &result)
}

/// In a constructor of an anonymous object (its property initializers and `init` blocks), a lambda that uses
/// only the enclosing class's `this` captures the constructor's `$receiver` parameter, not a field: the
/// constructor reads the outer instance from its parameter, as it does for a direct read (derived from kotlinc
/// output, probes `p1` and `p5`: `Host$make$1.<init>(LHost;)V` does `aload_0; aload_1; invokedynamic`, and the
/// lambda is `f$lambda$0(LHost;)I` with the `this$0` local; the field is stored only when a member reads it,
/// probe `p7`, which still captures the parameter). The parameter's slot, the enclosing class and its descriptor.
fn ctor_this_capture(code: &Code<'_>, lambda: &Lambda<'_>) -> Option<(u16, String, String)> {
    let (slot, descriptor) = code.inline_this.clone()?;
    let outer = descriptor.strip_prefix('L')?.strip_suffix(';')?.to_owned();
    let own = code.this_class.as_deref()?;
    (outer != own
        && !lambda.this_classes.is_empty()
        && lambda.this_classes.iter().all(|class| {
            class
                .as_ref()
                .is_some_and(|class| class.internal_name() == outer)
        }))
    .then_some((slot, outer, descriptor))
}

/// In a member of an anonymous object, a lambda that uses only the enclosing class's `this` captures
/// the value of the object's `this$0` field, not the object (derived from kotlinc output:
/// `LensSpec$multi$1.required$lambda$3` takes a `LensSpec`): the enclosing class, the field and
/// its descriptor.
fn outer_this_capture(code: &Code<'_>, lambda: &Lambda<'_>) -> Option<(String, String, String)> {
    let (outer, field, descriptor) = code.outer_field.clone()?;
    let own = code.this_class.as_deref()?;
    (!lambda.this_classes.is_empty()
        && lambda.this_classes.iter().all(|class| {
            class
                .as_ref()
                .is_some_and(|class| class.internal_name() == outer && class.internal_name() != own)
        }))
    .then_some((outer, field, descriptor))
}
