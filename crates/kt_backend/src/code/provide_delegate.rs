use super::*;
use kt_front::fir::ProvideThis;

/// The `provideDelegate` of a delegate (row 15h254d3): the delegate's value, then `thisRef` (`null`, `this`, the object's
/// `INSTANCE`, or the outer class's `Companion`), then `$$delegatedProperties[index]` (`getstatic`, `iconst`, `aaload`),
/// then the operator's call: `invokevirtual` on the delegate's class for a member, `invokestatic` on the function's facade
/// for an extension, whose receiver is the delegate. The result is the delegate of `getValue`, `checkcast` when the erased
/// return type is wider. Derived from kotlinc output (probe `p1`, fixture `providedeleg15h254d3`): the field is
/// `aload_0; new Tracker; ...; aload_0; getstatic $$delegatedProperties; iconst_0; aaload; invokevirtual provideDelegate;
/// putfield`. Upstream rule not fetched; derived from kotlinc output.
pub(super) fn emit_provide_delegate<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    delegate: &Expr<'a>,
    function: &FunctionSymbol<'a>,
    index: usize,
    this_ref: &ProvideThis,
    ty: &Type,
) -> Result<String, String> {
    let pushed = expression(code, facades, delegate)?;
    let owner = code.owner.clone();
    match this_ref {
        ProvideThis::Null => code.op(op::ACONST_NULL),
        ProvideThis::This => code.insn(Insn::Var(op::ALOAD, 0)),
        ProvideThis::Object => code.insn(Insn::Field(
            op::GETSTATIC,
            owner.clone(),
            "INSTANCE".to_owned(),
            format!("L{owner};"),
        )),
        ProvideThis::Companion(companion) => code.insn(Insn::Field(
            op::GETSTATIC,
            owner.clone(),
            "Companion".to_owned(),
            format!("L{companion};"),
        )),
    }
    // A companion's property reads its own class's array; any other property reads the code's class's (`code.owner`).
    let array = match this_ref {
        ProvideThis::Companion(companion) => companion.clone(),
        _ => owner.clone(),
    };
    code.insn(Insn::Field(
        op::GETSTATIC,
        array,
        "$$delegatedProperties".to_owned(),
        "[Lkotlin/reflect/KProperty;".to_owned(),
    ));
    code.push_int(index as i32);
    code.op(op::AALOAD);
    let parameters = function
        .params
        .iter()
        .map(|parameter| descriptor(&parameter.ty))
        .collect::<Result<Vec<_>, _>>()?
        .concat();
    let returned = descriptor(&function.return_type)?;
    let result = descriptor(ty)?;
    match &function.owner {
        Owner::Class(declaring) => {
            code.insn(Insn::Method(
                op::INVOKEVIRTUAL,
                jvm_name(&declaring.internal_name()),
                "provideDelegate".to_owned(),
                format!("({parameters}){returned}"),
                false,
            ));
        }
        _ => {
            let facade = match (&function.origin, &function.owner) {
                (Origin::Source { file }, _) => facades.facade_of(*file).to_owned(),
                (
                    _,
                    Owner::Package {
                        facade: Some(facade),
                        ..
                    },
                ) => facade.clone(),
                _ => {
                    return Err(format!(
                        "{}: a `provideDelegate` extension of a library file is not lowered yet (row 15h254d4)",
                        function.name
                    ));
                }
            };
            let receiver = match &function.receiver {
                Some(receiver) => descriptor(receiver)?,
                None => {
                    return Err(format!(
                        "{}: a `provideDelegate` without a receiver",
                        function.name
                    ));
                }
            };
            if receiver != pushed {
                return Err(format!(
                    "{}: a `provideDelegate` extension whose receiver is {receiver} for a delegate of {pushed} is not lowered yet (row 15h254d4)",
                    function.name
                ));
            }
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                facade,
                "provideDelegate".to_owned(),
                format!("({receiver}{parameters}){returned}"),
                false,
            ));
        }
    }
    if returned != result && returned.starts_with('L') && result.starts_with('L') {
        code.insn(Insn::Type(
            op::CHECKCAST,
            result[1..result.len() - 1].to_owned(),
        ));
    }
    Ok(result)
}
