//! kotlinc's pop-backward propagation at the join of a statement `if` whose branches are values.
//! Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:transform
//! Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/optimization/boxing/PopBackwardPropagationTransformer.kt:combineWithPop

use super::*;

/// A one-word constant with no effect besides its value (`isPurePush`): `aconst_null`, `iconst`, `fconst`, `bipush`,
/// `sipush`, a `ldc` of an int, a float, a string or a class. Wide constants are not pure here: their pops are `pop2`,
/// which the transformer keeps.
pub(super) fn pure_constant(insn: &Insn) -> bool {
    match insn {
        Insn::Op(opcode) => matches!(
            *opcode,
            op::ACONST_NULL | op::ICONST_M1..=op::ICONST_5 | op::FCONST_0..=op::FCONST_2
        ),
        Insn::IntOp(opcode, _) => matches!(*opcode, op::BIPUSH | op::SIPUSH),
        Insn::Ldc(constant) => !matches!(constant, Constant::Long(_) | Constant::Double(_)),
        _ => false,
    }
}

/// A pure push of a one-word value: a constant, or a load of an `int`, `float` or reference local.
pub(super) fn pure_push(insn: &Insn) -> bool {
    pure_constant(insn) || matches!(insn, Insn::Var(op::ILOAD | op::FLOAD | op::ALOAD, _))
}

/// A push that the transformer fuses with its pop by changing it (`isPrimitiveBoxing`, `isPrimitiveTypeConversion`):
/// those cases are not written here, so the join keeps its pop.
fn boxing_or_conversion(insn: &Insn) -> bool {
    match insn {
        Insn::Method(op::INVOKESTATIC, owner, name, _, _) => {
            name == "valueOf"
                && matches!(
                    owner.as_str(),
                    "java/lang/Boolean"
                        | "java/lang/Byte"
                        | "java/lang/Character"
                        | "java/lang/Short"
                        | "java/lang/Integer"
                        | "java/lang/Long"
                        | "java/lang/Float"
                        | "java/lang/Double"
                )
        }
        Insn::Op(opcode) => (op::I2L..=op::I2S).contains(opcode),
        _ => false,
    }
}

/// A branch whose value is one instruction at its end, with no control flow of its own: a constant, a local or
/// property read, or a call that is not inlined. A block may have statements before its value.
fn simple_value(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Block { statements, .. } => {
            matches!(statements.last(), Some(Statement::Expr(last)) if simple_leaf(last))
        }
        other => simple_leaf(other),
    }
}

fn simple_leaf(expr: &Expr<'_>) -> bool {
    match expr {
        Expr::Const { .. } | Expr::GetLocal { .. } => true,
        Expr::Call { function, .. } => !function.flags.inline,
        _ => false,
    }
}

/// The condition jump with its negation: `ifne` for `ifeq`, and so on.
fn inverted_jump(opcode: i32) -> Option<i32> {
    Some(match opcode {
        op::IFEQ => op::IFNE,
        op::IFNE => op::IFEQ,
        op::IFLT => op::IFGE,
        op::IFGE => op::IFLT,
        op::IFGT => op::IFLE,
        op::IFLE => op::IFGT,
        op::IF_ICMPEQ => op::IF_ICMPNE,
        op::IF_ICMPNE => op::IF_ICMPEQ,
        op::IF_ICMPLT => op::IF_ICMPGE,
        op::IF_ICMPGE => op::IF_ICMPLT,
        op::IF_ICMPGT => op::IF_ICMPLE,
        op::IF_ICMPLE => op::IF_ICMPGT,
        op::IF_ACMPEQ => op::IF_ACMPNE,
        op::IF_ACMPNE => op::IF_ACMPEQ,
        op::IFNULL => op::IFNONNULL,
        op::IFNONNULL => op::IFNULL,
        _ => return None,
    })
}

/// The `if` with `else` that was just emitted from `start` as a statement, whose value of one word is `pushed` and
/// joins the values of its branches. When kotlinc's pop-backward propagation removes the join's pop, the branches'
/// pops are changed as the transformer changes them, and `true` is returned (the caller writes no pop):
/// - a pure source (a constant or a load) is removed;
/// - an impure source gets a `pop` right after its value;
/// - the join's pop goes when at most one source is impure (two impure sources keep it, as `longerWhenFusedWithPop`);
/// - the `goto` to the join goes when the `else` is left empty; when the `then` is left empty and the `else` is not,
///   the condition is inverted to the join and the `goto` goes (kotlinc's jump cleanup, `ifeq else; goto end` as
///   `ifne end`); otherwise the `goto` stays.
///
/// Other shapes return `false` and keep the join's pop.
///
/// Derived from kotlinc output (probes `q1`, `r1`, `r2`, `s1` of row 15u35d2ebaa): `if (c) x else y` is
/// `iload; ifeq; goto`, `if (c) f(x) else 7` is `f(x); pop`, `if (c) 7 else f(x)` is `ifne end; f(x); pop`,
/// `if (c) f(x) else g(x)` keeps its pop, and `if (c) { println(x); x } else f(x)` keeps the `goto`
/// (`println; goto; f(x); pop`).
pub(super) fn join_pop_backward(
    code: &mut Code<'_>,
    start: usize,
    pushed: &str,
    then: &Expr<'_>,
    otherwise: &Expr<'_>,
) -> bool {
    if matches!(pushed, "J" | "D" | "V") || !simple_value(then) || !simple_value(otherwise) {
        return false;
    }
    let insns = &code.insns;
    let n = insns.len();
    if start + 4 > n {
        return false;
    }
    let Insn::Label(end) = insns[n - 1] else {
        return false;
    };
    let gotos: Vec<usize> = (start..n)
        .filter(|&index| matches!(insns[index], Insn::Jump(op::GOTO, target) if target == end))
        .collect();
    let [goto] = gotos[..] else {
        return false;
    };
    // The `else` starts at the label right after the `goto`, and its value is the last real instruction before the end.
    if goto + 2 >= n {
        return false;
    }
    let Insn::Label(els) = insns[goto + 1] else {
        return false;
    };
    let real = |index: usize| !matches!(insns[index], Insn::Label(_));
    // The condition's jumps to the `else`: the `then` starts after the last of them.
    let to_else: Vec<usize> = (start..goto)
        .filter(|&index| matches!(insns[index], Insn::Jump(opcode, target) if opcode != op::GOTO && target == els))
        .collect();
    let Some(&cond_end) = to_else.last() else {
        return false;
    };
    let then_region = cond_end + 1..goto;
    let else_region = goto + 2..n - 1;
    let Some(then_at) = then_region.clone().rev().find(|&index| real(index)) else {
        return false;
    };
    let Some(else_at) = else_region.clone().rev().find(|&index| real(index)) else {
        return false;
    };
    let then_real = then_region.clone().filter(|&index| real(index)).count();
    let else_real = else_region.filter(|&index| real(index)).count();
    let then_pure = pure_push(&insns[then_at]);
    let else_pure = pure_push(&insns[else_at]);
    if (!then_pure && !else_pure)
        || [then_at, else_at]
            .iter()
            .any(|&at| !pure_push(&insns[at]) && boxing_or_conversion(&insns[at]))
    {
        return false;
    }
    let then_left = then_real - usize::from(then_pure);
    let else_left = else_real - usize::from(else_pure);
    // Invert the condition when the `then` is left empty and the `else` is not: only a single jump to the `else`,
    // directly before the `then` value, can be inverted to the end.
    let goto_goes = else_left == 0;
    let invert = if goto_goes || then_left > 0 {
        None
    } else {
        let Insn::Jump(opcode, _) = insns[cond_end] else {
            return false;
        };
        if to_else.len() != 1 || then_real != 1 {
            return false;
        }
        match inverted_jump(opcode) {
            Some(inverse) => Some((cond_end, inverse)),
            None => return false,
        }
    };
    let remove_goto = goto_goes || invert.is_some();
    let mut new = insns.clone();
    // Edits from the last index back, so that the earlier indices still hold.
    if else_pure {
        new.remove(else_at);
    } else {
        new.insert(else_at + 1, Insn::Op(op::POP));
    }
    if remove_goto {
        new.remove(goto);
    }
    if then_pure {
        new.remove(then_at);
    } else {
        new.insert(then_at + 1, Insn::Op(op::POP));
    }
    if let Some((jump, inverse)) = invert {
        new[jump] = Insn::Jump(inverse, end);
    }
    code.insns = new;
    true
}
