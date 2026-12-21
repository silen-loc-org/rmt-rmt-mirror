//! A suspend lambda: the class of `sequence { .. }` or `iterator { .. }`, a `RestrictedSuspendLambda` state
//! machine (rows 15u35f2a, 15u35f2a2, 15u35f2b, 15u35f2b1, 15u35f2d, 15u35f2e, 15u35f2f). Three bodies are built
//! (`Shape`): a straight list of `yield(..)` and `yieldAll(..)` calls and `val`s, whose body `Code` lowers and
//! `suspend/transform.rs` turns into the state machine (`Shape::General`, rows 15u35f2h1 and 15u35f2h2), a counter
//! loop `var i = c; while (true) { yield(i or i * c); i++ or i += c }` over `Int` with `i` spilled to `I$0`
//! (`Shape::Counter`), a `for (x in list) yield(x * c)` over a captured `List<Int>`, with the list in the field
//! `$list` (`Shape::Iterate`), and a loop whose `if` is an inlined `run` or `none` that reads a `var` boxed in a
//! `Ref$IntRef` cell (`Shape::Filter`, rows 15u35f2b3b and 15u35f2b3c). Every other suspend lambda is refused naming
//! its row (`lambda.rs:lambda_with`, `suspend.rs:open_row`).
//!
//! The class, its methods, the state labels and the line numbers are derived from kotlinc 2.4.21 output
//! (fixtures `seqyield15u35f2`, `seqconst15u35f2a`, `seqstr15u35f2a2`, `seqlong15u35f2a2`,
//! `seqexpr15u35f2a2`, `seqspill15u35f2b`, `seqcapture15u35f2d`, `seqyieldall15u35f2e`, `seqiter15u35f2f`).
//! Upstream, at 9180ce6a7a7d3627f88b424717583f28ddca052d,
//! compiler/backend/src/org/jetbrains/kotlin/codegen/coroutines/CoroutineTransformerMethodVisitor.kt:
//! `generateStateMachinesTableswitch` (the `tableswitch` on `label`), `generateSpillAndUnspill` (the
//! `L$0` spill and reload), `writeDebugMetadata` (the `DebugMetadata` annotation, version 2).

use kt_asm::annotation::AnnotationValue;
use kt_asm::opcodes as op;
use kt_asm::symbols::Constant;
use kt_asm::tree::{
    AnnotationNode, ClassNode, CodeNode, FieldNode, InnerClassNode, Insn, LocalVariableNode,
    MethodNode,
};
use kt_front::fir::{
    Argument, Capture, Constant as FirConstant, EqualityOperator, Expr, Lambda, LocalId, Statement,
};
use kt_front::symbols::Owner;
use kt_front::types::{Type, TypeArg};
use kt_metadata::METADATA_VERSION;
use std::collections::HashMap;

use crate::code::Code;
use crate::facade::JAVA_8_MAJOR_VERSION;
use crate::module::Module;

mod transform;

const SCOPE: &str = "kotlin/sequences/SequenceScope";
const CONTINUATION: &str = "kotlin/coroutines/Continuation";
const CONT_DESC: &str = "Lkotlin/coroutines/Continuation;";
const OBJECT_DESC: &str = "Ljava/lang/Object;";
const RESTRICTED: &str = "kotlin/coroutines/jvm/internal/RestrictedSuspendLambda";
const FUNCTION2: &str = "kotlin/jvm/functions/Function2";
const INT: &str = "kotlin/Int";
const LONG: &str = "kotlin/Long";
const STRING: &str = "kotlin/String";
const DOUBLE: &str = "kotlin/Double";
const CHAR: &str = "kotlin/Char";
const BOOLEAN: &str = "kotlin/Boolean";
const UNIT_DESC: &str = "Lkotlin/Unit;";
const LIST_DESC: &str = "Ljava/util/List;";
const YIELD_DESC: &str = "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;";
/// The extra flags of a synthetic class's `kotlin.Metadata` (`reference.rs:SYNTHETIC_EXTRA_FLAGS`).
const SUSPEND_EXTRA_FLAGS: i32 = 1328;
/// The message of the `IllegalStateException` of the state machine's default branch.
const RESUME_BEFORE_INVOKE: &str = "call to 'resume' before 'invoke' with coroutine";

/// The element type `T` of the `SequenceScope<T>` of a `sequence { }`: the built ones are `Int`, `Long`
/// and `String`.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Element {
    Int,
    Long,
    String,
    Double,
    Char,
    Boolean,
}

impl Element {
    /// The internal name of the element class (`kotlin/Int`), as the metadata names it.
    fn internal(self) -> &'static str {
        match self {
            Element::Int => INT,
            Element::Long => LONG,
            Element::String => STRING,
            Element::Double => DOUBLE,
            Element::Char => CHAR,
            Element::Boolean => BOOLEAN,
        }
    }

    /// The boxed class of the element (`java/lang/Integer`), as the signatures write the type argument.
    fn boxed(self) -> &'static str {
        match self {
            Element::Int => "java/lang/Integer",
            Element::Long => "java/lang/Long",
            Element::String => "java/lang/String",
            Element::Double => "java/lang/Double",
            Element::Char => "java/lang/Character",
            Element::Boolean => "java/lang/Boolean",
        }
    }
}

/// A suspend lambda that is the body of `sequence { .. }` or `iterator { .. }` whose statements are calls of the scope's
/// `yield` and `yieldAll` and `val` declarations, which `Code` lowers as the state machine's body (`general_lambda`,
/// row 15u35f2h1).
/// `captured` are the lambda's captured locals (not shared cells): the state machine keeps each in a field `$name`,
/// read as `aload_0; getfield` in place (row 15u35f2h2).
pub(crate) struct General {
    /// The element type of the `sequence { }`.
    pub element: Element,
    pub captured: Vec<(LocalId, String, Type)>,
}

/// The body of a `General` lambda (row 15u35f2h1): any body whose captures are locals of their value (not shared
/// cells). `Code` lowers its statements, and `suspend/transform.rs` makes each suspension point (a call of a suspend
/// member) a state; a body without one is refused there.
fn general_shape(lambda: &Lambda<'_>, element: Element) -> Option<General> {
    let captured = lambda
        .captures
        .iter()
        .map(|capture| match capture {
            Capture::Local {
                id,
                name,
                ty,
                shared: false,
            } => Some((*id, name.clone(), ty.clone())),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(General { element, captured })
}

/// The shape of a suspend lambda that is the body of `sequence { .. }`, which the state machine of its
/// row builds: a straight list of yields of constants (row 15u35f2a), or a counter loop (row 15u35f2b).
pub(crate) enum Shape {
    General(General),
    Counter(Counter),
    Iterate(Iterate),
    Filter(Filter),
}

impl Shape {
    /// The element type of the `sequence { }`.
    fn element(&self) -> Element {
        match self {
            Shape::General(general) => general.element,
            Shape::Counter(_) | Shape::Iterate(_) | Shape::Filter(_) => Element::Int,
        }
    }

    /// The captured value that the state machine's class keeps in a field (`$list`), if any.
    fn captured(&self) -> Option<&Iterate> {
        match self {
            Shape::Iterate(iterate) => Some(iterate),
            _ => None,
        }
    }
}

/// `for (x in list) yield(x * c)` over a captured `List<Int>` (`list` is a captured parameter, a `final` field
/// `$list`), the state machine's loop over an iterator (row 15u35f2d). Derived from kotlinc 2.4.21 output
/// (fixture `seqcapture15u35f2d`): the iterator is local 3, `x` local 4, the marker local 5; the spilled
/// variables at the point are the scope (`L$0`), the iterator (`L$1`) and `x` (`I$0`, live only in its
/// `LocalVariableTable` range), and the resume label reloads `I$0` and `L$1`.
pub(crate) struct Iterate {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of the lambda's end (`}`), where the loop's exit is.
    pub end_line: u32,
    /// The line of `for`, which the yield and the loop's back edge are on.
    pub for_line: u32,
    /// The name of the loop variable.
    pub name: String,
    /// The constant `c` of `x * c`.
    pub times: i32,
    /// The captured `List<Int>`: its name (`list`, the field `$list`) and local id.
    pub captured: String,
    pub captured_id: LocalId,
}

/// `var i = <Int constant>; while (true) { yield(i); i++ }`: a loop that suspends with the local `i` live
/// across the suspension point, so `i` is spilled to the field `I$0` (kotlinc 2.4.21 output, fixture
/// `seqspill15u35f2b`).
pub(crate) struct Counter {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of `var i = ..`, which the store of `init` is on.
    pub var_line: u32,
    /// The line of `while (true)`, which the loop head is on.
    pub loop_line: u32,
    /// The line of `yield(i)`, the suspension point.
    pub yield_line: u32,
    /// The line of `i++`, the statement after the suspension point.
    pub inc_line: u32,
    /// The name of `i`.
    pub name: String,
    /// The value `i` starts from.
    pub init: i32,
    /// `Some(c)` for `yield(i * c)`, `None` for `yield(i)` (row 15u35f2b1).
    pub times: Option<i32>,
    /// What `i` adds in each loop: `1` for `i++`, `c` for `i += c` (`iinc`, row 15u35f2b1).
    pub step: i32,
    /// `Some(k)` for `if (i % k == 0) yield(i)`: the suspension point is guarded by the remainder (row 15u35f2b3).
    /// `yield_line` is then the line of the `if`.
    pub guard: Option<i32>,
}

/// `var n = <Int constant>; while (true) { if (COND) yield(n); n++ }` where the inline lambda of COND reads `n`, a
/// `var` that kotlinc boxes in `Ref$IntRef` in a suspend body (row 15u35f2b3b, `Cond::Run`; row 15u35f2b3c, `Cond::None`).
/// `n` is an `Object` local (the cell) spilled to `L$1`. Derived from kotlinc 2.4.21 output (fixtures
/// `seqref15u35f2b3b` and `seqprimes15u35f2b3`).
pub(crate) struct Filter {
    /// The line of the lambda (`sequence {`).
    pub line: u32,
    /// The line of `var n = ..`.
    pub var_line: u32,
    /// The line of `while (true)`.
    pub loop_line: u32,
    /// The line of `if (COND) yield(n)`, which the inlined call and the suspension point are on.
    pub if_line: u32,
    /// The line of `n++`, the statement after the suspension point.
    pub inc_line: u32,
    /// The name of `n`.
    pub name: String,
    /// The value `n` starts from.
    pub init: i32,
    /// The inlined call of the condition.
    pub cond: Cond,
}

/// The inlined call of a `Filter`'s condition: `run { n % k == 0 }` (`T.run`, `fake.kt`) or
/// `(from until n).none { n % it == 0 }` (`Iterable.none`, `_Collections.kt`).
#[derive(Clone, Copy)]
pub(crate) enum Cond {
    Run(i32),
    None(i32),
}

/// The element type of `sequence { .. }` (its receiver is `SequenceScope<T>`, `T` non-null `Int`, `Long`
/// or `String`), when the lambda is a suspend lambda of that shape. `None` otherwise.
fn sequence_element(lambda: &Lambda<'_>) -> Option<Element> {
    // A suspend function type is `Function2<receiver, Continuation<R>, Any?>` in the metadata; its
    // continuation is the lambda's one parameter, which the body does not use.
    let suspend_arity = matches!(&lambda.ty, Type::Class { meta, args, .. } if meta.is_suspend() && args.len() == 3);
    if !suspend_arity
        || lambda.parameters.len() != 1
        || !matches!(
            lambda.receiver_name.as_deref(),
            Some("sequence" | "iterator")
        )
    {
        return None;
    }
    let Some(Type::Class { id, args, .. }) = &lambda.receiver else {
        return None;
    };
    if id.internal_name() != SCOPE {
        return None;
    }
    let [
        TypeArg::Type(
            _,
            Type::Class {
                id: argument,
                nullable: false,
                ..
            },
        ),
    ] = args.as_slice()
    else {
        return None;
    };
    let name = argument.internal_name();
    if name == INT {
        Some(Element::Int)
    } else if name == LONG {
        Some(Element::Long)
    } else if name == STRING {
        Some(Element::String)
    } else if name == DOUBLE {
        Some(Element::Double)
    } else if name == CHAR {
        Some(Element::Char)
    } else if name == BOOLEAN {
        Some(Element::Boolean)
    } else {
        None
    }
}

/// The state machine shape of a suspend lambda that is the body of `sequence { .. }`: a counter loop
/// (`counter_loop`) or a straight list of yields of constants (`straight_yields`). `None` for any
/// other suspend lambda.
pub(crate) fn sequence_shape(
    lambda: &Lambda<'_>,
    names: &HashMap<LocalId, String>,
) -> Option<Shape> {
    let element = sequence_element(lambda)?;
    let Expr::Block {
        statements,
        end_line,
        ..
    } = lambda.body.as_ref()
    else {
        return None;
    };
    // The loops name the scope `$this$sequence`, so they are built for `sequence` only (row 15u35f2f).
    let sequence = lambda.receiver_name.as_deref() == Some("sequence");
    if sequence && let Some(filter) = filter_loop(lambda, element, statements, names) {
        return Some(Shape::Filter(filter));
    }
    if sequence && let Some(counter) = counter_loop(lambda, element, statements, names) {
        return Some(Shape::Counter(counter));
    }
    if sequence && let Some(iterate) = iterate_loop(lambda, element, statements, *end_line, names) {
        return Some(Shape::Iterate(iterate));
    }
    general_shape(lambda, element).map(Shape::General)
}

/// `for (x in list) yield(x * c)` over a captured `List<Int>` (row 15u35f2d): the one captured value is
/// the `List` (`lambda.captures`), local, not a shared `var`.
fn iterate_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    end_line: u32,
    names: &HashMap<LocalId, String>,
) -> Option<Iterate> {
    if element != Element::Int {
        return None;
    }
    let [
        Capture::Local {
            id: captured_id,
            name: captured,
            ty,
            shared: false,
        },
    ] = lambda.captures.as_slice()
    else {
        return None;
    };
    // The captured `List<Int>`, non-null.
    let Type::Class {
        id,
        args,
        nullable: false,
        ..
    } = ty
    else {
        return None;
    };
    let [
        TypeArg::Type(
            _,
            Type::Class {
                id: argument,
                nullable: false,
                ..
            },
        ),
    ] = args.as_slice()
    else {
        return None;
    };
    if id.internal_name() != "kotlin/collections/List" || argument.internal_name() != INT {
        return None;
    }
    let [
        Statement::For {
            variable,
            destructured,
            discard: false,
            iterable: Expr::GetLocal { id: iterated, .. },
            body,
            line: for_line,
            ..
        },
    ] = statements
    else {
        return None;
    };
    if !destructured.is_empty() || iterated != captured_id {
        return None;
    }
    // The body is `yield(x * c)`, alone or as the only statement of a block.
    let call = match body {
        Expr::Block { statements, .. } => match statements.as_slice() {
            [Statement::Expr(call)] => call,
            _ => return None,
        },
        call => call,
    };
    let Expr::Call { function, args, .. } = call else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    if !is_yield {
        return None;
    }
    let [
        Argument::Value(Expr::Call {
            function: times,
            dispatch: Some(receiver),
            args: times_args,
            ..
        }),
    ] = args.as_slice()
    else {
        return None;
    };
    let [
        Argument::Value(Expr::Const {
            value: FirConstant::Int(factor),
            ..
        }),
    ] = times_args.as_slice()
    else {
        return None;
    };
    let is_times = times.name == "times"
        && matches!(&times.owner, Owner::Class(class) if class.internal_name() == INT);
    let Expr::GetLocal { id: read, .. } = receiver.as_ref() else {
        return None;
    };
    if !is_times || read != variable {
        return None;
    }
    Some(Iterate {
        line: lambda.line,
        end_line,
        for_line: *for_line,
        name: names.get(variable)?.clone(),
        times: *factor,
        captured: captured.clone(),
        captured_id: *captured_id,
    })
}

/// `var n = <Int constant>; while (true) { if (COND) yield(n); n++ }` (row 15u35f2b3b, 15u35f2b3c), where COND
/// is an inlined call whose lambda reads `n`: `Filter`. A `var` that such a lambda reads is a `Ref$IntRef` cell.
fn filter_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    names: &HashMap<LocalId, String>,
) -> Option<Filter> {
    if element != Element::Int || !lambda.captures.is_empty() {
        return None;
    }
    let [
        Statement::Local {
            id,
            value: Some(init),
            line: var_line,
        },
        Statement::While {
            condition,
            body,
            line: loop_line,
            ..
        },
    ] = statements
    else {
        return None;
    };
    if !matches!(
        condition,
        Expr::Const {
            value: FirConstant::Boolean(true),
            ..
        }
    ) {
        return None;
    }
    let init = match crate::code::const_property_value_in(init, &|_| None)? {
        kt_asm::symbols::Constant::Int(value) => value,
        _ => return None,
    };
    let Expr::Block {
        statements: body, ..
    } = body
    else {
        return None;
    };
    let [
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise: None,
            line: if_line,
            ..
        }),
        Statement::Expr(step),
    ] = body.as_slice()
    else {
        return None;
    };
    let cond = filter_cond(condition, id)?;
    let (step, inc_line) = counter_step(step, id)?;
    if step != 1 {
        return None;
    }
    let Expr::Call { function, args, .. } = then.as_ref() else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    let [Argument::Value(Expr::GetLocal { id: read, .. })] = args.as_slice() else {
        return None;
    };
    if !is_yield || read != id {
        return None;
    }
    Some(Filter {
        line: lambda.line,
        var_line: *var_line,
        loop_line: *loop_line,
        if_line: *if_line,
        inc_line,
        name: names.get(id)?.clone(),
        init,
        cond,
    })
}

/// The inlined call of a `Filter`'s condition, whose lambda reads `n` (`id`): `run { n % k == 0 }` or
/// `(from until n).none { n % it == 0 }`. Derived from kotlinc 2.4.21 output (fixtures `seqref15u35f2b3b`, `seqprimes15u35f2b3`).
fn filter_cond(condition: &Expr<'_>, id: &LocalId) -> Option<Cond> {
    let Expr::Call {
        function,
        dispatch,
        extension,
        args,
        ..
    } = condition
    else {
        return None;
    };
    let [Argument::Value(Expr::Lambda(lambda))] = args.as_slice() else {
        return None;
    };
    let receiver = extension.as_deref().or(dispatch.as_deref());
    match function.name.as_str() {
        "run" if lambda.parameters.is_empty() && receiver.is_some() => {
            match remainder_of(&lambda.body, id)? {
                Divisor::Const(divisor) => Some(Cond::Run(divisor)),
                Divisor::Param(_) => None,
            }
        }
        "none" => {
            // The receiver is `from until n`: `from` is an `Int` constant, `n` the cell's read.
            let Expr::Call {
                function: until,
                dispatch: until_dispatch,
                extension: until_extension,
                args: until_args,
                ..
            } = receiver?
            else {
                return None;
            };
            let from = until_dispatch.as_deref().or(until_extension.as_deref());
            let Some(Expr::Const {
                value: FirConstant::Int(from),
                ..
            }) = from
            else {
                return None;
            };
            let [Argument::Value(Expr::GetLocal { id: to, .. })] = until_args.as_slice() else {
                return None;
            };
            let [parameter] = lambda.parameters.as_slice() else {
                return None;
            };
            if until.name != "until" || to != id {
                return None;
            }
            match remainder_of(&lambda.body, id)? {
                Divisor::Param(it) if it == *parameter => Some(Cond::None(*from)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The divisor of `n % d == 0` (`d` a constant, or the lambda's parameter `it`).
enum Divisor {
    Const(i32),
    Param(LocalId),
}

/// `n % d == 0` of the cell `n` (`id`), the body of a `run` or `none` lambda.
fn remainder_of(body: &Expr<'_>, id: &LocalId) -> Option<Divisor> {
    let Expr::Equality {
        operator: EqualityOperator::Equals,
        left,
        right,
        ..
    } = single_expr(body)?
    else {
        return None;
    };
    if !matches!(
        right.as_ref(),
        Expr::Const {
            value: FirConstant::Int(0),
            ..
        }
    ) {
        return None;
    }
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = left.as_ref()
    else {
        return None;
    };
    let is_rem = function.name == "rem"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
    let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
    if !is_rem || !reads {
        return None;
    }
    match args.as_slice() {
        [
            Argument::Value(Expr::Const {
                value: FirConstant::Int(divisor),
                ..
            }),
        ] => Some(Divisor::Const(*divisor)),
        [Argument::Value(Expr::GetLocal { id: parameter, .. })] => Some(Divisor::Param(*parameter)),
        _ => None,
    }
}

/// The expression of a lambda body that is one expression (a block of one statement, or the expression itself).
fn single_expr<'e, 'a>(expr: &'e Expr<'a>) -> Option<&'e Expr<'a>> {
    match expr {
        Expr::Block { statements, .. } => match statements.as_slice() {
            [Statement::Expr(expr)] => Some(expr),
            _ => None,
        },
        expr => Some(expr),
    }
}

/// `var i = <Int constant>; while (true) { yield(i); i++ }` over `Int` (row 15u35f2b). Row 15u35f2b1 adds the
/// value `yield(i * c)` and the step `i += c` (`iinc`), measured with probes `expr` and `plus` (kotlinc 2.4.21:
/// the value is computed after the scope is loaded, `iload; iconst; imul; boxInt`; the spill of `i` is the same).
fn counter_loop(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    names: &HashMap<LocalId, String>,
) -> Option<Counter> {
    if element != Element::Int || !lambda.captures.is_empty() {
        return None;
    }
    let [
        Statement::Local {
            id,
            value: Some(init),
            line: var_line,
        },
        Statement::While {
            condition,
            body,
            line: loop_line,
            ..
        },
    ] = statements
    else {
        return None;
    };
    if !matches!(
        condition,
        Expr::Const {
            value: FirConstant::Boolean(true),
            ..
        }
    ) {
        return None;
    }
    let init = match crate::code::const_property_value_in(init, &|_| None)? {
        kt_asm::symbols::Constant::Int(value) => value,
        _ => return None,
    };
    let Expr::Block {
        statements: body, ..
    } = body
    else {
        return None;
    };
    let [first, Statement::Expr(step)] = body.as_slice() else {
        return None;
    };
    // `yield(..)` as the statement, or `if (i % k == 0) yield(..)` (row 15u35f2b3): the guard's line is the
    // suspension point's line.
    let (call, guard, yield_line) = match first {
        Statement::Expr(Expr::If {
            condition,
            then,
            otherwise: None,
            line,
            ..
        }) => (then.as_ref(), Some(divisible_guard(condition, id)?), *line),
        Statement::Expr(call @ Expr::Call { line, .. }) => (call, None, *line),
        _ => return None,
    };
    let Expr::Call { function, args, .. } = call else {
        return None;
    };
    let is_yield = function.name == "yield"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == SCOPE);
    let reads_local =
        |expr: &Expr<'_>| matches!(expr, Expr::GetLocal { id: read, .. } if read == id);
    let [Argument::Value(yielded)] = args.as_slice() else {
        return None;
    };
    if !is_yield {
        return None;
    }
    let times = if reads_local(yielded) {
        None
    } else {
        Some(local_times(yielded, id)?)
    };
    let (step, inc_line) = counter_step(step, id)?;
    Some(Counter {
        line: lambda.line,
        var_line: *var_line,
        loop_line: *loop_line,
        yield_line,
        inc_line,
        name: names.get(id)?.clone(),
        init,
        times,
        step,
        guard,
    })
}

/// `i % k == 0` of a local `i` (`id`) and an `Int` constant `k`, the condition of `if (i % k == 0) yield(i)`
/// (row 15u35f2b3). Derived from kotlinc 2.4.21 output (fixture `seqcond15u35f2b3`): `iload; iconst k; irem;
/// ifne` jumps past the suspension point.
fn divisible_guard(condition: &Expr<'_>, id: &LocalId) -> Option<i32> {
    let Expr::Equality {
        operator: EqualityOperator::Equals,
        left,
        right,
        ..
    } = condition
    else {
        return None;
    };
    if !matches!(
        right.as_ref(),
        Expr::Const {
            value: FirConstant::Int(0),
            ..
        }
    ) {
        return None;
    }
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = left.as_ref()
    else {
        return None;
    };
    let [
        Argument::Value(Expr::Const {
            value: FirConstant::Int(divisor),
            ..
        }),
    ] = args.as_slice()
    else {
        return None;
    };
    let is_rem = function.name == "rem"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
    let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
    (is_rem && reads).then_some(*divisor)
}

/// `i * c` of a local `i` (`id`) and an `Int` constant `c`, as `yield(i * c)` (row 15u35f2b1).
fn local_times(expr: &Expr<'_>, id: &LocalId) -> Option<i32> {
    let Expr::Call {
        function,
        dispatch: Some(receiver),
        args,
        ..
    } = expr
    else {
        return None;
    };
    let [
        Argument::Value(Expr::Const {
            value: FirConstant::Int(factor),
            ..
        }),
    ] = args.as_slice()
    else {
        return None;
    };
    let is_times = function.name == "times"
        && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
    let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
    (is_times && reads).then_some(*factor)
}

/// The step and the line of the statement after the suspension point of `counter_loop`: `i++` (postfix
/// `inc` of `Int`, step 1) or `i += c` (`i = i + c` of a local, `c` in `-128..=127`, an `iinc`).
fn counter_step(statement: &Expr<'_>, id: &LocalId) -> Option<(i32, u32)> {
    match statement {
        Expr::IncDec {
            target,
            function,
            prefix: false,
            ty,
            line,
            ..
        } => {
            let is_int = matches!(ty, Type::Class { id, .. } if id.internal_name() == INT);
            let reads = matches!(target.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
            (is_int && reads && function.name == "inc").then_some((1, *line))
        }
        Expr::SetLocal {
            id: set,
            value,
            line,
        } => {
            let Expr::Call {
                function,
                dispatch: Some(receiver),
                args,
                ..
            } = value.as_ref()
            else {
                return None;
            };
            let [
                Argument::Value(Expr::Const {
                    value: FirConstant::Int(delta),
                    ..
                }),
            ] = args.as_slice()
            else {
                return None;
            };
            let is_plus = function.name == "plus"
                && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT);
            let reads = matches!(receiver.as_ref(), Expr::GetLocal { id: read, .. } if read == id);
            (is_plus && reads && set == id && (-128..=127).contains(delta))
                .then_some((*delta, *line))
        }
        _ => None,
    }
}

/// The labels, instructions and line numbers of one method's code.
#[derive(Default)]
struct Body {
    label_count: usize,
    insns: Vec<Insn>,
    lines: Vec<(usize, u32)>,
    locals: Vec<LocalVariableNode>,
}

impl Body {
    fn label(&mut self) -> usize {
        self.label_count += 1;
        self.label_count - 1
    }

    fn mark(&mut self, label: usize) {
        self.insns.push(Insn::Label(label));
    }

    /// The line number that starts at `label`.
    fn line(&mut self, label: usize, line: u32) {
        self.lines.push((label, line));
    }

    fn op(&mut self, opcode: i32) {
        self.insns.push(Insn::Op(opcode));
    }

    fn var(&mut self, opcode: i32, slot: i32) {
        self.insns.push(Insn::Var(opcode, slot));
    }

    fn type_insn(&mut self, opcode: i32, class: &str) {
        self.insns.push(Insn::Type(opcode, class.to_owned()));
    }

    fn field(&mut self, opcode: i32, owner: &str, name: &str, descriptor: &str) {
        self.insns.push(Insn::Field(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
        ));
    }

    fn method(&mut self, opcode: i32, owner: &str, name: &str, descriptor: &str) {
        // `invokeinterface` names an `InterfaceMethodref` (row 15u35f2b3b, `Iterator.hasNext`).
        self.insns.push(Insn::Method(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
            opcode == op::INVOKEINTERFACE,
        ));
    }

    fn jump(&mut self, opcode: i32, label: usize) {
        self.insns.push(Insn::Jump(opcode, label));
    }

    /// An `int` constant, as kotlinc pushes it: `iconst`, `bipush`, `sipush`, then `ldc`.
    fn int(&mut self, value: i32) {
        match value {
            -1..=5 => self.op(op::ICONST_0 + value),
            -128..=127 => self.insns.push(Insn::IntOp(op::BIPUSH, value)),
            -32768..=32767 => self.insns.push(Insn::IntOp(op::SIPUSH, value)),
            _ => self.insns.push(Insn::Ldc(Constant::Int(value))),
        }
    }

    fn local(&mut self, name: &str, descriptor: &str, slot: i32, start: usize, end: usize) {
        self.locals.push(LocalVariableNode {
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            signature: None,
            start,
            end,
            index: slot,
        });
    }

    fn finish(self) -> CodeNode {
        CodeNode {
            label_count: self.label_count,
            insns: self.insns,
            handlers: Vec::new(),
            lines: self.lines,
            locals: self.locals,
            inline_refs: Vec::new(),
            slot_overflow: false,
        }
    }
}

fn method_node(
    access: i32,
    name: &str,
    descriptor: &str,
    signature: Option<String>,
    code: CodeNode,
) -> MethodNode {
    MethodNode {
        access,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        invisible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        code: Some(code),
    }
}

/// `invokeSuspend(Object)` of a counter loop (`Shape::Counter`): `i` is the field `I$0` across the suspension
/// point, and the scope is `L$0` (never nulled, the loop uses it again). Derived from kotlinc 2.4.21 output
/// (fixture `seqspill15u35f2b`): the scope is local 2, `i` local 3 (declared before the marker), the marker
/// `COROUTINE_SUSPENDED` local 4; the loop head is a `nop` on the `while` line, which the back edge jumps to;
/// the resume label restores `i` (`getfield I$0`, `istore 3`) before `throwOnFailure`, and `i`'s
/// `LocalVariableTable` entry is split at the resume label.
/// Upstream: `CoroutineTransformerMethodVisitor.kt` (`generateSpillAndUnspill`, the spill of `I$0` and the
/// reload at the resume label; `fieldNameForVar`, the name `<descriptor letter>$<index>`) at
/// 9180ce6a7a7d3627f88b424717583f28ddca052d.
fn invoke_suspend_counter(class: &str, counter: &Counter) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$0", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ASTORE, 2);
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/intrinsics/IntrinsicsKt",
        "getCOROUTINE_SUSPENDED",
        "()Ljava/lang/Object;",
    );
    let body = b.label();
    b.mark(body);
    b.line(body, counter.line);
    b.var(op::ASTORE, 4);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let first = b.label();
    let resume = b.label();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: 1,
        default,
        labels: vec![first, resume],
    });
    // State 0: `var i = init`, then the loop.
    b.mark(first);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    let var_label = b.label();
    b.mark(var_label);
    b.line(var_label, counter.var_line);
    b.int(counter.init);
    b.var(op::ISTORE, 3);
    let head = b.label();
    b.mark(head);
    b.line(head, counter.loop_line);
    b.op(op::NOP);
    let point = b.label();
    b.mark(point);
    b.line(point, counter.yield_line);
    // `if (i % k == 0)`: the remainder is tested first, and a non-zero one jumps past the suspension point.
    let skip = b.label();
    if let Some(divisor) = counter.guard {
        b.var(op::ILOAD, 3);
        b.int(divisor);
        b.op(op::IREM);
        b.jump(op::IFNE, skip);
    }
    // The suspension point: the scope and the value (`i`, or `i * c`, boxed) are the arguments; `i` and the
    // scope are spilled first.
    b.var(op::ALOAD, 2);
    b.var(op::ILOAD, 3);
    if let Some(times) = counter.times {
        b.int(times);
        b.op(op::IMUL);
    }
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/jvm/internal/Boxing",
        "boxInt",
        "(I)Ljava/lang/Integer;",
    );
    b.var(op::ALOAD, 0);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 2);
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ILOAD, 3);
    b.field(op::PUTFIELD, class, "I$0", "I");
    b.var(op::ALOAD, 0);
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, 4);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, counter.line);
    b.var(op::ALOAD, 4);
    b.op(op::ARETURN);
    // State 1: `i` is reloaded from `I$0`, then the result is checked and popped at the resume label.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "I$0", "I");
    b.var(op::ISTORE, 3);
    let restored = b.label();
    b.mark(restored);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    b.var(op::ALOAD, 1);
    b.mark(pop);
    b.line(pop, counter.inc_line);
    b.op(op::POP);
    b.mark(skip);
    b.insns.push(Insn::Iinc(3, counter.step));
    b.jump(op::GOTO, head);
    b.mark(default);
    b.line(default, counter.line);
    b.type_insn(op::NEW, "java/lang/IllegalStateException");
    b.op(op::DUP);
    b.insns
        .push(Insn::Ldc(Constant::String(RESUME_BEFORE_INVOKE.to_owned())));
    b.method(
        op::INVOKESPECIAL,
        "java/lang/IllegalStateException",
        "<init>",
        "(Ljava/lang/String;)V",
    );
    b.op(op::ATHROW);
    let end = b.label();
    b.mark(end);
    b.local(&counter.name, "I", 3, head, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    // `i`'s range after the reload ends where the state machine's default branch starts.
    b.local(&counter.name, "I", 3, restored, default);
    b.local(
        "$this$sequence",
        "Lkotlin/sequences/SequenceScope;",
        2,
        body,
        end,
    );
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

/// `invokeSuspend(Object)` of the shape `shape`.
fn invoke_suspend(class: &str, shape: &Shape, inline: &[u32]) -> MethodNode {
    match shape {
        Shape::General(_) => {
            unreachable!("a general lambda's state machine is built by `general_lambda`")
        }
        Shape::Counter(counter) => invoke_suspend_counter(class, counter),
        Shape::Iterate(iterate) => invoke_suspend_iterate(class, iterate),
        Shape::Filter(filter) => invoke_suspend_filter(class, filter, inline),
    }
}

/// The virtual lines of a `Filter`'s inlined body, mapped into the class's own source map
/// (`Module::map_inline_line`): `_Collections.kt`'s lines 3076 to 3078 for `none` (inlined at the `if`'s line),
/// `fake.kt`'s line 1 for `run`, which has no call site.
fn inline_lines(facades: &Module<'_>, file: usize, filter: &Filter) -> Vec<u32> {
    match filter.cond {
        Cond::None(_) => {
            let source = facades.source_id(
                file,
                "_Collections.kt",
                "kotlin/collections/CollectionsKt___CollectionsKt",
            );
            [3076, 3077, 3078]
                .into_iter()
                .map(|input| facades.map_inline_line(file, source, input, filter.if_line, 0))
                .collect()
        }
        Cond::Run(_) => {
            let source = facades.source_id(file, "fake.kt", "kotlin/jvm/internal/FakeKt");
            vec![facades.map_inline_line(file, source, 1, 0, 0)]
        }
    }
}

/// `invokeSuspend(Object)` of a `Filter` (row 15u35f2b3b, 15u35f2b3c): `n` is the cell in local 3 (`Ref$IntRef`),
/// the inlined call's temporaries follow it (`run`: receiver 5 and marker 6; `none`: 4 to 9), the suspension
/// marker is the first free slot after them (7 or 10), and `n++` reuses local 4. `lines` are the virtual lines of
/// the inlined body (`inline_lines`). Derived from kotlinc 2.4.21 output (fixtures `seqref15u35f2b3b` and
/// `seqprimes15u35f2b3`); the spill and the resume are those of row 15u35f2b2.
fn invoke_suspend_filter(class: &str, filter: &Filter, lines: &[u32]) -> MethodNode {
    const CELL: &str = "kotlin/jvm/internal/Ref$IntRef";
    let cell_desc = format!("L{CELL};");
    let marker = match filter.cond {
        Cond::None(_) => 10,
        Cond::Run(_) => 7,
    };
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$0", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ASTORE, 2);
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/intrinsics/IntrinsicsKt",
        "getCOROUTINE_SUSPENDED",
        "()Ljava/lang/Object;",
    );
    let body = b.label();
    b.mark(body);
    b.line(body, filter.line);
    b.var(op::ASTORE, marker);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let first = b.label();
    let resume = b.label();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: 1,
        default,
        labels: vec![first, resume],
    });
    // State 0: `var n = init` in a new cell, then the loop's head.
    b.mark(first);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    let var_label = b.label();
    b.mark(var_label);
    b.line(var_label, filter.var_line);
    b.type_insn(op::NEW, CELL);
    b.op(op::DUP);
    b.method(op::INVOKESPECIAL, CELL, "<init>", "()V");
    b.var(op::ASTORE, 3);
    let init_end = b.label();
    b.mark(init_end);
    b.var(op::ALOAD, 3);
    b.int(filter.init);
    b.field(op::PUTFIELD, CELL, "element", "I");
    let head = b.label();
    b.mark(head);
    b.line(head, filter.loop_line);
    b.op(op::NOP);
    let cond_start = b.label();
    b.mark(cond_start);
    b.line(cond_start, filter.if_line);
    let if_label = b.label();
    // The inlined call's temporaries, in the order of their `LocalVariableTable` entries (inner first).
    let mut inlined: Vec<(String, String, i32, usize, usize)> = Vec::new();
    match filter.cond {
        Cond::None(from) => {
            // `(from until n).none { n % it == 0 }`: `Iterable.none` over an `IntRange`, with the `isEmpty` check
            // (`_Collections.kt` 3076), the loop (3077) and `return true` (3078).
            b.int(from);
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.method(
                op::INVOKESTATIC,
                "kotlin/ranges/RangesKt",
                "until",
                "(II)Lkotlin/ranges/IntRange;",
            );
            b.type_insn(op::CHECKCAST, "java/lang/Iterable");
            b.var(op::ASTORE, 4);
            let this_start = b.label();
            b.mark(this_start);
            b.int(0);
            b.var(op::ISTORE, 5);
            let check = b.label();
            b.mark(check);
            b.line(check, lines[0]);
            let not_empty = b.label();
            let loop_start = b.label();
            let loop_exit = b.label();
            b.var(op::ALOAD, 4);
            b.type_insn(op::INSTANCEOF, "java/util/Collection");
            b.jump(op::IFEQ, not_empty);
            b.var(op::ALOAD, 4);
            b.type_insn(op::CHECKCAST, "java/util/Collection");
            b.method(
                op::INVOKEINTERFACE,
                "java/util/Collection",
                "isEmpty",
                "()Z",
            );
            b.jump(op::IFEQ, not_empty);
            b.op(op::ICONST_1);
            b.jump(op::GOTO, if_label);
            b.mark(not_empty);
            b.line(not_empty, lines[1]);
            b.var(op::ALOAD, 4);
            b.method(
                op::INVOKEINTERFACE,
                "java/lang/Iterable",
                "iterator",
                "()Ljava/util/Iterator;",
            );
            b.var(op::ASTORE, 6);
            b.mark(loop_start);
            b.var(op::ALOAD, 6);
            b.method(op::INVOKEINTERFACE, "java/util/Iterator", "hasNext", "()Z");
            b.jump(op::IFEQ, loop_exit);
            b.var(op::ALOAD, 6);
            b.type_insn(op::CHECKCAST, "kotlin/collections/IntIterator");
            b.method(
                op::INVOKEVIRTUAL,
                "kotlin/collections/IntIterator",
                "nextInt",
                "()I",
            );
            b.var(op::ISTORE, 7);
            let element_start = b.label();
            b.mark(element_start);
            b.var(op::ILOAD, 7);
            b.var(op::ISTORE, 8);
            let it_start = b.label();
            b.mark(it_start);
            b.int(0);
            b.var(op::ISTORE, 9);
            let body_start = b.label();
            b.mark(body_start);
            b.line(body_start, filter.if_line);
            // `n % it == 0`: the remainder is not zero when the predicate is false.
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.var(op::ILOAD, 8);
            b.op(op::IREM);
            let nonzero = b.label();
            b.jump(op::IFNE, nonzero);
            b.op(op::ICONST_1);
            let predicate_end = b.label();
            b.jump(op::GOTO, predicate_end);
            b.mark(nonzero);
            b.op(op::ICONST_0);
            b.mark(predicate_end);
            b.line(predicate_end, lines[1]);
            b.jump(op::IFEQ, loop_start);
            b.op(op::ICONST_0);
            b.jump(op::GOTO, if_label);
            b.mark(loop_exit);
            b.line(loop_exit, lines[2]);
            b.op(op::ICONST_1);
            // The ranges of the temporaries end where the `if` starts (`if_label`).
            let ends = if_label;
            inlined.push((
                format!("$i$a$-none-{class}$1"),
                "I".to_owned(),
                9,
                body_start,
                predicate_end,
            ));
            inlined.push(("it".to_owned(), "I".to_owned(), 8, it_start, predicate_end));
            inlined.push((
                "element$iv".to_owned(),
                "I".to_owned(),
                7,
                element_start,
                loop_exit,
            ));
            inlined.push(("$i$f$none".to_owned(), "I".to_owned(), 5, check, ends));
            inlined.push((
                "$this$none$iv".to_owned(),
                "Ljava/lang/Iterable;".to_owned(),
                4,
                this_start,
                ends,
            ));
        }
        Cond::Run(divisor) => {
            // `run { n % k == 0 }`: `T.run` with the scope as its receiver (local 5), `fake.kt`'s line 1 (13).
            b.var(op::ALOAD, 2);
            b.var(op::ASTORE, 5);
            let receiver_start = b.label();
            b.mark(receiver_start);
            b.line(receiver_start, lines[0]);
            b.int(0);
            b.var(op::ISTORE, 6);
            let marker_start = b.label();
            b.mark(marker_start);
            b.line(marker_start, filter.if_line);
            b.var(op::ALOAD, 3);
            b.field(op::GETFIELD, CELL, "element", "I");
            b.int(divisor);
            b.op(op::IREM);
            let nonzero = b.label();
            b.jump(op::IFNE, nonzero);
            b.op(op::ICONST_1);
            let result_end = b.label();
            b.jump(op::GOTO, result_end);
            b.mark(nonzero);
            b.op(op::ICONST_0);
            b.mark(result_end);
            b.line(result_end, filter.if_line);
            b.op(op::NOP);
            inlined.push((
                format!("$i$a$-run-{class}$1"),
                "I".to_owned(),
                6,
                marker_start,
                result_end,
            ));
            inlined.push((
                "$this$invokeSuspend_u24lambda_u240".to_owned(),
                "Lkotlin/sequences/SequenceScope;".to_owned(),
                5,
                receiver_start,
                result_end,
            ));
        }
    }
    // The condition's value is tested; false skips the suspension point to `n++`.
    b.mark(if_label);
    b.line(if_label, filter.if_line);
    let inc = b.label();
    b.jump(op::IFEQ, inc);
    b.var(op::ALOAD, 2);
    b.var(op::ALOAD, 3);
    b.field(op::GETFIELD, CELL, "element", "I");
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/jvm/internal/Boxing",
        "boxInt",
        "(I)Ljava/lang/Integer;",
    );
    b.var(op::ALOAD, 0);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 2);
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 3);
    b.field(op::PUTFIELD, class, "L$1", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, marker);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, filter.line);
    b.var(op::ALOAD, marker);
    b.op(op::ARETURN);
    // State 1: the cell is reloaded from `L$1`, then the result is checked and popped.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$1", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, CELL);
    b.var(op::ASTORE, 3);
    let restored = b.label();
    b.mark(restored);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    b.var(op::ALOAD, 1);
    b.mark(pop);
    b.line(pop, filter.inc_line);
    b.op(op::POP);
    // `n++` on the cell, through local 4.
    b.mark(inc);
    b.var(op::ALOAD, 3);
    b.field(op::GETFIELD, CELL, "element", "I");
    b.var(op::ISTORE, 4);
    b.var(op::ALOAD, 3);
    b.var(op::ILOAD, 4);
    b.int(1);
    b.op(op::IADD);
    b.field(op::PUTFIELD, CELL, "element", "I");
    b.jump(op::GOTO, head);
    b.mark(default);
    b.line(default, filter.line);
    b.type_insn(op::NEW, "java/lang/IllegalStateException");
    b.op(op::DUP);
    b.insns
        .push(Insn::Ldc(Constant::String(RESUME_BEFORE_INVOKE.to_owned())));
    b.method(
        op::INVOKESPECIAL,
        "java/lang/IllegalStateException",
        "<init>",
        "(Ljava/lang/String;)V",
    );
    b.op(op::ATHROW);
    let end = b.label();
    b.mark(end);
    for (name, descriptor, slot, from, to) in &inlined {
        b.local(name, descriptor, *slot, *from, *to);
    }
    b.local(&filter.name, &cell_desc, 3, init_end, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(&filter.name, &cell_desc, 3, restored, default);
    b.local(
        "$this$sequence",
        "Lkotlin/sequences/SequenceScope;",
        2,
        body,
        end,
    );
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

/// `invokeSuspend(Object)` of a `for` loop over a captured list (`Shape::Iterate`), see `Iterate`.
/// Upstream: `CoroutineTransformerMethodVisitor.kt` (`spillVariables`, `calculateVariablesToSpill`: a
/// variable is spilled when it is alive or visible to the debugger at the point, and the `DebugMetadata`
/// names only the visible ones) at 9180ce6a7a7d3627f88b424717583f28ddca052d.
fn invoke_suspend_iterate(class: &str, loop_: &Iterate) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$0", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ASTORE, 2);
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/intrinsics/IntrinsicsKt",
        "getCOROUTINE_SUSPENDED",
        "()Ljava/lang/Object;",
    );
    let body = b.label();
    b.mark(body);
    b.line(body, loop_.line);
    b.var(op::ASTORE, 5);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let first = b.label();
    let resume = b.label();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: 1,
        default,
        labels: vec![first, resume],
    });
    // State 0: the iterator of the captured list, then the loop.
    b.mark(first);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    let for_label = b.label();
    b.mark(for_label);
    b.line(for_label, loop_.for_line);
    b.var(op::ALOAD, 0);
    b.field(
        op::GETFIELD,
        class,
        format!("${}", loop_.captured).as_str(),
        "Ljava/util/List;",
    );
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/List".to_owned(),
        "iterator".to_owned(),
        "()Ljava/util/Iterator;".to_owned(),
        true,
    ));
    b.var(op::ASTORE, 3);
    let head = b.label();
    b.mark(head);
    b.var(op::ALOAD, 3);
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "hasNext".to_owned(),
        "()Z".to_owned(),
        true,
    ));
    let exit = b.label();
    b.jump(op::IFEQ, exit);
    b.var(op::ALOAD, 3);
    b.insns.push(Insn::Method(
        op::INVOKEINTERFACE,
        "java/util/Iterator".to_owned(),
        "next".to_owned(),
        "()Ljava/lang/Object;".to_owned(),
        true,
    ));
    b.type_insn(op::CHECKCAST, "java/lang/Number");
    b.method(op::INVOKEVIRTUAL, "java/lang/Number", "intValue", "()I");
    b.var(op::ISTORE, 4);
    let x_stored = b.label();
    b.mark(x_stored);
    // The suspension point: the scope, then `x * c` (boxed), then the spills: the scope and the iterator
    // (references), `x` (primitive), and the label.
    b.var(op::ALOAD, 2);
    b.var(op::ILOAD, 4);
    b.int(loop_.times);
    b.op(op::IMUL);
    b.method(
        op::INVOKESTATIC,
        "kotlin/coroutines/jvm/internal/Boxing",
        "boxInt",
        "(I)Ljava/lang/Integer;",
    );
    b.var(op::ALOAD, 0);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 2);
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 3);
    b.field(op::PUTFIELD, class, "L$1", OBJECT_DESC);
    b.var(op::ALOAD, 0);
    b.var(op::ILOAD, 4);
    b.field(op::PUTFIELD, class, "I$0", "I");
    b.var(op::ALOAD, 0);
    b.int(1);
    b.field(op::PUTFIELD, class, "label", "I");
    b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC);
    b.op(op::DUP);
    b.var(op::ALOAD, 5);
    let pop = b.label();
    b.jump(op::IF_ACMPNE, pop);
    let ret = b.label();
    b.mark(ret);
    b.line(ret, loop_.line);
    b.var(op::ALOAD, 5);
    b.op(op::ARETURN);
    // State 1: `x` and the iterator are reloaded (`I$0` first), then the result is popped and the loop goes on.
    b.mark(resume);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "I$0", "I");
    b.var(op::ISTORE, 4);
    let restored = b.label();
    b.mark(restored);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "L$1", OBJECT_DESC);
    b.type_insn(op::CHECKCAST, "java/util/Iterator");
    b.var(op::ASTORE, 3);
    b.var(op::ALOAD, 1);
    b.method(
        op::INVOKESTATIC,
        "kotlin/ResultKt",
        "throwOnFailure",
        "(Ljava/lang/Object;)V",
    );
    b.var(op::ALOAD, 1);
    b.mark(pop);
    b.line(pop, loop_.for_line);
    b.op(op::POP);
    // `x`'s second range ends where the back edge starts.
    let back = b.label();
    b.mark(back);
    b.jump(op::GOTO, head);
    b.mark(exit);
    b.line(exit, loop_.end_line);
    b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
    b.op(op::ARETURN);
    b.mark(default);
    b.line(default, loop_.line);
    b.type_insn(op::NEW, "java/lang/IllegalStateException");
    b.op(op::DUP);
    b.insns
        .push(Insn::Ldc(Constant::String(RESUME_BEFORE_INVOKE.to_owned())));
    b.method(
        op::INVOKESPECIAL,
        "java/lang/IllegalStateException",
        "<init>",
        "(Ljava/lang/String;)V",
    );
    b.op(op::ATHROW);
    let end = b.label();
    b.mark(end);
    b.local(&loop_.name, "I", 4, x_stored, resume);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(&loop_.name, "I", 4, restored, back);
    b.local(
        "$this$sequence",
        "Lkotlin/sequences/SequenceScope;",
        2,
        body,
        end,
    );
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

/// `invoke(SequenceScope, Continuation)`: `create(p1, p2).invokeSuspend(Unit)`.
fn invoke(class: &str, element: Element) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 1);
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "create",
        "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Lkotlin/coroutines/Continuation;",
    );
    b.type_insn(op::CHECKCAST, class);
    b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "invokeSuspend",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
    );
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("p1", "Lkotlin/sequences/SequenceScope;", 1, start, end);
    b.local("p2", CONT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "invoke",
        "(Lkotlin/sequences/SequenceScope;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
        Some(format!(
            "(Lkotlin/sequences/SequenceScope<-L{};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;)Ljava/lang/Object;",
            element.boxed()
        )),
        b.finish(),
    )
}

/// The bridge `invoke(Object, Object)` of `FunctionN`, which casts its parameters to `invoke`'s.
fn bridge(class: &str) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.var(op::ALOAD, 0);
    b.var(op::ALOAD, 1);
    b.type_insn(op::CHECKCAST, SCOPE);
    b.var(op::ALOAD, 2);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.method(
        op::INVOKEVIRTUAL,
        class,
        "invoke",
        "(Lkotlin/sequences/SequenceScope;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
    );
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("p1", OBJECT_DESC, 1, start, end);
    b.local("p2", OBJECT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_BRIDGE | op::ACC_SYNTHETIC,
        "invoke",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        None,
        b.finish(),
    )
}

fn string_array(values: Vec<String>) -> AnnotationValue {
    AnnotationValue::Array(values.into_iter().map(AnnotationValue::String).collect())
}

fn int_array(values: &[i64]) -> AnnotationValue {
    AnnotationValue::Array(
        values
            .iter()
            .map(|value| AnnotationValue::Int(*value as i32))
            .collect(),
    )
}

/// `@DebugMetadata` of the state machine (`kotlin/coroutines/jvm/internal/DebugMetadata`, version 2;
/// `CoroutineTransformerMethodVisitor.kt:writeDebugMetadata`, `coroutineCodegenUtil.kt` for the type): the suspension points' lines, the lines
/// after them, and for each spilled variable at each point its point index, field and name. The
/// straight yields spill `$this$sequence` (`L$0`) at every point; the counter loop spills the scope and
/// `i` (`I$0`) at its one point (fixture `seqspill15u35f2b`: `s=["L$0","I$0"]`, `n=["$this$sequence","i"]`).
fn debug_metadata(class: &str, source_file: &str, shape: &Shape) -> AnnotationNode {
    let (lines, next_lines, points, fields, names) = match shape {
        Shape::General(_) => unreachable!("a general lambda's tables are `general_debug`'s"),
        Shape::Counter(counter) => (
            vec![i64::from(counter.yield_line)],
            vec![i64::from(counter.inc_line)],
            vec![0, 0],
            vec!["L$0".to_owned(), "I$0".to_owned()],
            vec!["$this$sequence".to_owned(), counter.name.clone()],
        ),
        // The cell `n` is spilled to `L$1` at the point (row 15u35f2b3b): the point's line is the `if`'s.
        Shape::Filter(filter) => (
            vec![i64::from(filter.if_line)],
            vec![i64::from(filter.inc_line)],
            vec![0, 0],
            vec!["L$0".to_owned(), "L$1".to_owned()],
            vec!["$this$sequence".to_owned(), filter.name.clone()],
        ),
        // The point's next line is the lambda's end: the loop goes back to `for` (fixture `seqcapture15u35f2d`).
        Shape::Iterate(iterate) => (
            vec![i64::from(iterate.for_line)],
            vec![i64::from(iterate.end_line)],
            vec![0, 0],
            vec!["L$0".to_owned(), "I$0".to_owned()],
            vec!["$this$sequence".to_owned(), iterate.name.clone()],
        ),
    };
    AnnotationNode {
        descriptor: "Lkotlin/coroutines/jvm/internal/DebugMetadata;".to_owned(),
        values: vec![
            (
                "f".to_owned(),
                AnnotationValue::String(source_file.to_owned()),
            ),
            ("l".to_owned(), int_array(&lines)),
            ("nl".to_owned(), int_array(&next_lines)),
            ("i".to_owned(), int_array(&points)),
            ("s".to_owned(), string_array(fields)),
            ("n".to_owned(), string_array(names)),
            (
                "m".to_owned(),
                AnnotationValue::String("invokeSuspend".to_owned()),
            ),
            ("c".to_owned(), AnnotationValue::String(class.to_owned())),
            ("v".to_owned(), AnnotationValue::Int(2)),
        ],
    }
}

/// The `kotlin.Metadata` of the synthetic class: kind 3, with the data of its `Function` message.
fn metadata(element: Element) -> AnnotationNode {
    let (d1, d2) = kt_metadata::encode_suspend_lambda(element.internal());
    AnnotationNode {
        descriptor: "Lkotlin/Metadata;".to_owned(),
        values: vec![
            (
                "mv".to_owned(),
                AnnotationValue::Array(
                    METADATA_VERSION
                        .iter()
                        .map(|version| AnnotationValue::Int(*version))
                        .collect(),
                ),
            ),
            ("k".to_owned(), AnnotationValue::Int(3)),
            ("xi".to_owned(), AnnotationValue::Int(SUSPEND_EXTRA_FLAGS)),
            ("d1".to_owned(), string_array(d1)),
            ("d2".to_owned(), string_array(d2)),
        ],
    }
}

/// The class of the suspend lambda `name` (`MainKt$gen$1`), whose enclosing method is the function
/// `code` is in, and whose yields are `yields`.
fn state_machine_class(
    name: &str,
    code: &Code<'_>,
    source_file: &str,
    shape: &Shape,
    inline: &[u32],
) -> ClassNode {
    let boxed = shape.element().boxed();
    let class_signature = format!(
        "L{RESTRICTED};L{FUNCTION2}<Lkotlin/sequences/SequenceScope<-L{boxed};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;Ljava/lang/Object;>;"
    );
    ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_FINAL | op::ACC_SUPER,
        name: name.to_owned(),
        signature: Some(class_signature),
        super_name: Some(RESTRICTED.to_owned()),
        interfaces: vec![FUNCTION2.to_owned()],
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        // A top-level property's initializer encloses the class by the facade alone (row 15u35f2a1).
        outer: Some((
            code.owner.clone(),
            match code.scope_enclosing {
                Some(None) => None,
                _ => Some((code.function_name.clone(), code.function_descriptor.clone())),
            },
        )),
        header_outer: None,
        copy_order: false,
        inner_classes: {
            let mut inner = vec![InnerClassNode {
                name: name.to_owned(),
                outer: None,
                inner: None,
                access: op::ACC_STATIC | op::ACC_FINAL,
            }];
            // The `Ref$IntRef` cell of a `var` a suspend body's lambda reads (row 15u35f2b3b).
            if matches!(shape, Shape::Filter(_)) {
                inner.push(InnerClassNode {
                    name: "kotlin/jvm/internal/Ref$IntRef".to_owned(),
                    outer: Some("kotlin/jvm/internal/Ref".to_owned()),
                    inner: Some("IntRef".to_owned()),
                    access: op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL,
                });
            }
            inner
        },
        visible_annotations: vec![
            debug_metadata(name, source_file, shape),
            metadata(shape.element()),
        ],
        invisible_annotations: Vec::new(),
        fields: {
            // The spilled `int` field comes first, then `label`, then the `Object` fields (fixture `seqspill15u35f2b`).
            let mut fields = Vec::new();
            // The iterator (`L$1`) and `x` (`I$0`) of a `for` loop; `I$0` alone for a counter loop. The `String`
            // local (row 15u35f2b2) and the `Ref$IntRef` cell (row 15u35f2b3b) are `L$1`.
            let object_local = matches!(shape, Shape::Filter(_));
            if matches!(shape, Shape::Iterate(_)) || object_local {
                fields.push(FieldNode {
                    access: 0,
                    name: "L$1".to_owned(),
                    descriptor: OBJECT_DESC.to_owned(),
                    signature: None,
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            if matches!(shape, Shape::Counter(_) | Shape::Iterate(_)) {
                fields.push(FieldNode {
                    access: 0,
                    name: "I$0".to_owned(),
                    descriptor: "I".to_owned(),
                    signature: None,
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            fields.push(FieldNode {
                access: 0,
                name: "label".to_owned(),
                descriptor: "I".to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            fields.push(FieldNode {
                access: op::ACC_PRIVATE | op::ACC_SYNTHETIC,
                name: "L$0".to_owned(),
                descriptor: OBJECT_DESC.to_owned(),
                signature: None,
                constant: None,
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
            });
            // The captured `List` of a `for` loop is `final` and synthetic, with its generic signature.
            if let Some(iterate) = shape.captured() {
                fields.push(FieldNode {
                    access: op::ACC_FINAL | op::ACC_SYNTHETIC,
                    name: format!("${}", iterate.captured),
                    descriptor: LIST_DESC.to_owned(),
                    signature: Some("Ljava/util/List<Ljava/lang/Integer;>;".to_owned()),
                    constant: None,
                    visible_annotations: Vec::new(),
                    invisible_annotations: Vec::new(),
                });
            }
            fields
        },
        methods: vec![
            constructor(name, &captured_fields(shape)),
            invoke_suspend(name, shape, inline),
            create(name, &captured_fields(shape)),
            invoke(name, shape.element()),
            bridge(name),
        ],
    }
}

/// Whether `expr` is a call with a lambda literal as an argument (`(2 until n).none { .. }`, row 15u35f2b3c).
fn takes_lambda(expr: &Expr<'_>) -> bool {
    matches!(
        expr,
        Expr::Call { args, .. }
            if args
                .iter()
                .any(|argument| matches!(argument, Argument::Value(Expr::Lambda(_))))
    )
}

/// The open row that a suspend lambda is refused under (row 15u35f2g): the most specific row of the shape
/// that is not built, `15u35f2` when none is. `in_property` is a lambda of a property's initializer; `nested`
/// is a lambda inside another lambda or an inline function's body.
pub(crate) fn open_row(lambda: &Lambda<'_>, in_property: bool, nested: bool) -> &'static str {
    if in_property {
        // A property that is not top-level (a member `val`, a delegate, a `sequence` nested in an inline call of
        // a property's initializer), not measured (row 15u35f2a1a).
        return "15u35f2a1a";
    }
    if nested {
        return "15u35f2a3";
    }
    let builder = lambda.receiver_name.as_deref();
    let element = sequence_element(lambda);
    if matches!(builder, Some("sequence" | "iterator")) && element.is_none() {
        // An element type other than `Int`, `Long`, `String`, `Double`, `Char` and `Boolean` (row 15u35f2a2c).
        return "15u35f2a2c";
    }
    if !lambda.captures.is_empty() {
        return "15u35f2d1";
    }
    let Expr::Block { statements, .. } = lambda.body.as_ref() else {
        return "15u35f2";
    };
    // The locals of the body, its loops, and its `yieldAll` calls (`locals` counts the loop bodies' locals too).
    let mut locals = 0;
    let mut has_for = false;
    let mut has_while = false;
    let mut yield_all = false;
    for statement in statements {
        match statement {
            Statement::Local { .. } => locals += 1,
            Statement::For { .. } => has_for = true,
            Statement::While { body, .. } | Statement::DoWhile { body, .. } => {
                has_while = true;
                if let Expr::Block { statements, .. } = body {
                    locals += statements
                        .iter()
                        .filter(|statement| matches!(statement, Statement::Local { .. }))
                        .count();
                }
            }
            Statement::Expr(Expr::Call { function, .. }) if function.name == "yieldAll" => {
                yield_all = true;
            }
            _ => {}
        }
    }
    let loops = has_for || has_while;
    if builder == Some("iterator") && (loops || locals > 0) {
        // The state machine of `iterator { }` with a loop or a local is not built (the scope is `$this$iterator`).
        return "15u35f2f1";
    }
    if yield_all {
        // A `yieldAll` of an element type other than `Int` (row 15u35f2e1), or of a source that is not built
        // (row 15u35f2e2: a variable, a one-element `listOf`, `until`, an `Iterator`).
        return if element == Some(Element::Int) {
            "15u35f2e2"
        } else {
            "15u35f2e1"
        };
    }
    // A `while` whose `if` takes a lambda (`if ((2 until n).none { n % it == 0 }) yield(n)`, row 15u35f2b3c; `if (run
    // { .. })`, row 15u35f2b3b): the inlined call's locals, and the `var` the lambda reads, which is boxed (`Ref$IntRef`).
    let inline_row = statements.iter().find_map(|statement| match statement {
        Statement::While {
            body: Expr::Block { statements, .. },
            ..
        } => statements.iter().find_map(|statement| match statement {
            Statement::Expr(Expr::If { condition, .. }) if takes_lambda(condition) => {
                Some(match condition.as_ref() {
                    Expr::Call { function, .. } if function.name == "run" => "15u35f2b3b1",
                    _ => "15u35f2b3c1",
                })
            }
            _ => None,
        }),
        _ => None,
    });
    if let Some(row) = inline_row {
        return row;
    }
    // A `val s = "<text>"` String local (row 15u35f2b2): in a loop, or with yields other than `Int` constants and
    // `s.length` (rows 15u35f2b2a, 15u35f2b2b).
    let string_local = statements.iter().any(|statement| {
        matches!(
            statement,
            Statement::Local { value: Some(value), .. }
                if crate::code::constant_string_text(value, &|_| None).is_some()
        )
    });
    if string_local && (has_for || has_while) {
        return "15u35f2b2b";
    }
    if string_local && locals == 1 {
        return "15u35f2b2a";
    }
    if locals >= 2 && !(has_for || has_while) {
        // Two or more locals live across a suspension point, without a loop (row 15u35f2b2c).
        return "15u35f2b2c";
    }
    if has_for {
        return "15u35f2b3";
    }
    if has_while {
        return match locals {
            0 => "15u35f2b3",
            1 => "15u35f2b1",
            _ => "15u35f2b2",
        };
    }
    // A local live across a suspension point without a loop (`var i = 1; yield(i * 2); i++`), not measured yet.
    if locals > 0 {
        return "15u35f2b";
    }
    // A `Double`, `Char` or `Boolean` value that is not a built constant (`0.0`, `1.0`, an expression), not measured.
    if matches!(
        element,
        Some(Element::Double | Element::Char | Element::Boolean)
    ) {
        return "15u35f2a2b";
    }
    "15u35f2"
}

/// The `invokeSuspend` body of a suspend lambda, lowered by `Code` as a lambda body (row 15u35f2h1): slot 0 is
/// `this`, slot 1 the `$result`, slot 2 the scope (`this@sequence`), which the transform loads from `L$0`.
pub(crate) fn general_body<'a>(
    code: &Code<'a>,
    facades: &Module<'a>,
    lambda: &Lambda<'a>,
    general: &General,
    name: &str,
) -> Result<kt_asm::tree::CodeNode, String> {
    let mut body = code.lambda_child(name);
    body.suspend_state = true;
    // A captured local is a field of the state machine (`this` is slot 0), read in place (`aload_0; getfield`).
    body.this_class = Some(name.to_owned());
    body.this_slot = Some(0);
    for (id, captured, ty) in &general.captured {
        let descriptor = crate::code::descriptor(ty)?;
        body.captured_fields
            .insert(*id, (format!("${captured}"), descriptor));
    }
    let start = body.new_label();
    body.mark(start);
    body.anonymous_parameter("this", OBJECT_DESC, start);
    body.anonymous_parameter("$result", OBJECT_DESC, start);
    // The scope is named after its builder (`$this$sequence`, `$this$iterator`, row 15u35f2f).
    let builder = lambda.receiver_name.as_deref().unwrap_or("sequence");
    let scope = body.anonymous_parameter(
        &format!("$this${builder}"),
        "Lkotlin/sequences/SequenceScope;",
        start,
    );
    body.receiver = Some(scope);
    crate::lambda::lower_body(&mut body, facades, &lambda.body, "V", lambda.line)?;
    let end = body.new_label();
    body.mark(end);
    Ok(body.finish(end))
}

/// The `DebugMetadata` of a general state machine (`transform::StateMachine`): the same tables as `debug_metadata`.
fn general_debug(
    class: &str,
    source_file: &str,
    machine: &transform::StateMachine,
) -> AnnotationNode {
    let fields: Vec<String> = machine
        .spills
        .iter()
        .map(|spill| spill.field.clone())
        .collect();
    let names: Vec<String> = machine
        .spills
        .iter()
        .map(|spill| spill.name.clone())
        .collect();
    let points: Vec<i64> = machine.spills.iter().map(|spill| spill.point).collect();
    AnnotationNode {
        descriptor: "Lkotlin/coroutines/jvm/internal/DebugMetadata;".to_owned(),
        values: vec![
            (
                "f".to_owned(),
                AnnotationValue::String(source_file.to_owned()),
            ),
            ("l".to_owned(), int_array(&machine.lines)),
            ("nl".to_owned(), int_array(&machine.next_lines)),
            ("i".to_owned(), int_array(&points)),
            ("s".to_owned(), string_array(fields)),
            ("n".to_owned(), string_array(names)),
            (
                "m".to_owned(),
                AnnotationValue::String("invokeSuspend".to_owned()),
            ),
            ("c".to_owned(), AnnotationValue::String(class.to_owned())),
            ("v".to_owned(), AnnotationValue::Int(2)),
        ],
    }
}

/// The captured fields of a state machine, `(field, descriptor)` in the order of its constructor's parameters: the
/// captured `List` of a `for` loop (`$list`, `Shape::Iterate`).
fn captured_fields(shape: &Shape) -> Vec<(String, String)> {
    match shape.captured() {
        Some(iterate) => vec![(format!("${}", iterate.captured), LIST_DESC.to_owned())],
        None => Vec::new(),
    }
}

/// The class of a general state machine: the spilled fields (`L$n` objects other than the scope, then `I$n` ints,
/// then `label`, then the scope's `L$0`), the captured fields last, and the methods around `invokeSuspend`.
fn general_class(
    name: &str,
    code: &Code<'_>,
    source_file: &str,
    element: Element,
    machine: transform::StateMachine,
    captured: &[(String, String)],
) -> ClassNode {
    let boxed = element.boxed();
    let class_signature = format!(
        "L{RESTRICTED};L{FUNCTION2}<Lkotlin/sequences/SequenceScope<-L{boxed};>;Lkotlin/coroutines/Continuation<-Lkotlin/Unit;>;Ljava/lang/Object;>;"
    );
    let field = |access: i32, name: &str, descriptor: &str| FieldNode {
        access,
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
        signature: None,
        constant: None,
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
    };
    // The objects (`L$n`, n >= 1) first, then the primitives, each in its letter's order.
    let mut fields: Vec<FieldNode> = machine
        .fields
        .iter()
        .filter(|(_, descriptor)| descriptor == OBJECT_DESC)
        .map(|(name, descriptor)| field(0, name, descriptor))
        .collect();
    fields.extend(
        machine
            .fields
            .iter()
            .filter(|(_, descriptor)| descriptor != OBJECT_DESC)
            .map(|(name, descriptor)| field(0, name, descriptor)),
    );
    fields.push(field(0, "label", "I"));
    fields.push(field(
        op::ACC_PRIVATE | op::ACC_SYNTHETIC,
        "L$0",
        OBJECT_DESC,
    ));
    for (captured_name, descriptor) in captured {
        fields.push(FieldNode {
            access: op::ACC_FINAL | op::ACC_SYNTHETIC,
            name: captured_name.clone(),
            descriptor: descriptor.clone(),
            signature: None,
            constant: None,
            visible_annotations: Vec::new(),
            invisible_annotations: Vec::new(),
        });
    }
    let debug = general_debug(name, source_file, &machine);
    ClassNode {
        version: JAVA_8_MAJOR_VERSION,
        access: op::ACC_FINAL | op::ACC_SUPER,
        name: name.to_owned(),
        signature: Some(class_signature),
        super_name: Some(RESTRICTED.to_owned()),
        interfaces: vec![FUNCTION2.to_owned()],
        source_file: Some(source_file.to_owned()),
        source_debug: None,
        outer: Some((
            code.owner.clone(),
            match code.scope_enclosing {
                Some(None) => None,
                _ => Some((code.function_name.clone(), code.function_descriptor.clone())),
            },
        )),
        header_outer: None,
        copy_order: false,
        inner_classes: vec![InnerClassNode {
            name: name.to_owned(),
            outer: None,
            inner: None,
            access: op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![debug, metadata(element)],
        invisible_annotations: Vec::new(),
        fields,
        methods: vec![
            constructor(name, captured),
            method_node(
                op::ACC_PUBLIC | op::ACC_FINAL,
                "invokeSuspend",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                None,
                machine.code,
            ),
            create(name, captured),
            invoke(name, element),
            bridge(name),
        ],
    }
}

/// Lowers the suspend lambda `sequence { .. }` of `element` as a general state machine (row 15u35f2h1): its body is
/// lowered by `Code` and transformed (`transform::transform`); the class is registered with the module and its value
/// is emitted as `sequence_lambda` does.
pub(crate) fn general_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    number: u32,
    general: &General,
    lambda: &Lambda<'a>,
) -> Result<String, String> {
    let name = format!("{}${}${number}", code.owner, code.function_name);
    let source_file = facades.file_name(code.file);
    let body = general_body(code, facades, lambda, general, &name)?;
    let machine = transform::transform(&name, lambda.line, body)?;
    let element = general.element;
    // The captured fields, as the constructor takes them: `$name` with the descriptor of the local's type.
    let captured: Vec<(String, String)> = general
        .captured
        .iter()
        .map(|(_, captured, ty)| Ok((format!("${captured}"), crate::code::descriptor(ty)?)))
        .collect::<Result<_, String>>()?;
    let class = general_class(&name, code, &source_file, element, machine, &captured);
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    for (id, _, _) in &general.captured {
        crate::code::load_capture(code, *id)?;
    }
    code.op(op::ACONST_NULL);
    let parameters: String = captured
        .iter()
        .map(|(_, descriptor)| descriptor.as_str())
        .collect();
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        format!("({parameters}Lkotlin/coroutines/Continuation;)V"),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, FUNCTION2.to_owned()));
    Ok(format!("L{FUNCTION2};"))
}

/// Lowers the suspend lambda of `sequence { yield(..) }` (`yields`, from `sequence_yields`) to its state
/// machine class, registered with the module, and emits its value: `new C(null)`, cast to `Function2`
/// (`MainKt$gen$1`, `gen`, derived from kotlinc output).
pub(crate) fn sequence_lambda<'a>(
    code: &mut Code<'a>,
    facades: &Module<'a>,
    number: u32,
    shape: &Shape,
) -> Result<String, String> {
    let name = format!("{}${}${number}", code.owner, code.function_name);
    let source_file = facades.file_name(code.file);
    // A `Filter`'s inlined lines are numbered in the class's own source map, as a lambda class's are: the file's
    // virtual lines start afresh for it (`begin_body`), and its source map is attached to it (row 15u35f2b3c).
    let stash = matches!(shape, Shape::Filter(_)).then(|| facades.begin_body(code.file));
    let inline = match shape {
        Shape::Filter(filter) => inline_lines(facades, code.file, filter),
        _ => Vec::new(),
    };
    let mut class = state_machine_class(&name, code, &source_file, shape, &inline);
    if let Some(stash) = stash {
        let smap = crate::source_map(
            facades,
            code.file,
            &name,
            &source_file,
            facades.line_count(code.file),
        );
        crate::attach_source_map(&mut class, smap);
        facades.end_body(code.file, stash);
    }
    facades.add_synthetic(class);
    code.insn(Insn::Type(op::NEW, name.clone()));
    code.op(op::DUP);
    // The captured `List` is the first constructor argument (`$list`), loaded as any captured value.
    let descriptor = match shape.captured() {
        Some(iterate) => {
            crate::code::load_capture(code, iterate.captured_id)?;
            "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V"
        }
        None => "(Lkotlin/coroutines/Continuation;)V",
    };
    code.op(op::ACONST_NULL);
    code.insn(Insn::Method(
        op::INVOKESPECIAL,
        name.clone(),
        "<init>".to_owned(),
        descriptor.to_owned(),
        false,
    ));
    code.insn(Insn::Type(op::CHECKCAST, FUNCTION2.to_owned()));
    Ok(format!("L{FUNCTION2};"))
}

/// The constructor `<init>(captured.., Continuation)`: `super(2, completion)`. Each captured value is stored in its field
/// before the super call (a state machine with a captured `List`, `Shape::Iterate`, or a captured local, row 15u35f2h1).
fn constructor(class: &str, captured: &[(String, String)]) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    let mut slot = 1;
    let mut params = String::new();
    let mut signature = String::new();
    for (name, descriptor) in captured {
        b.var(op::ALOAD, 0);
        b.var(load_opcode(descriptor), slot);
        b.field(op::PUTFIELD, class, name, descriptor);
        slot += width(descriptor);
        params.push_str(descriptor);
        signature.push_str(&generic_descriptor(descriptor));
    }
    let completion = slot;
    b.var(op::ALOAD, 0);
    b.int(2);
    b.var(op::ALOAD, completion);
    b.method(
        op::INVOKESPECIAL,
        RESTRICTED,
        "<init>",
        "(ILkotlin/coroutines/Continuation;)V",
    );
    b.op(op::RETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    let mut slot = 1;
    for (name, descriptor) in captured {
        b.local(name, descriptor, slot, start, end);
        slot += width(descriptor);
    }
    b.local("$completion", CONT_DESC, completion, start, end);
    method_node(
        0,
        "<init>",
        &format!("({params}{CONT_DESC})V"),
        Some(format!(
            "({signature}Lkotlin/coroutines/Continuation<-L{class};>;)V"
        )),
        b.finish(),
    )
}

/// `create(Object, Continuation)`: a new instance whose `L$0` is the receiver `value`; each captured value is read
/// from the field of this instance (`$list`, a captured local).
fn create(class: &str, captured: &[(String, String)]) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.type_insn(op::NEW, class);
    b.op(op::DUP);
    let mut params = String::new();
    for (name, descriptor) in captured {
        b.var(op::ALOAD, 0);
        b.field(op::GETFIELD, class, name, descriptor);
        params.push_str(descriptor);
    }
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKESPECIAL,
        class,
        "<init>",
        &format!("({params}{CONT_DESC})V"),
    );
    b.var(op::ASTORE, 3);
    b.var(op::ALOAD, 3);
    b.var(op::ALOAD, 1);
    b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
    b.var(op::ALOAD, 3);
    b.type_insn(op::CHECKCAST, CONTINUATION);
    b.op(op::ARETURN);
    let end = b.label();
    b.mark(end);
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("value", OBJECT_DESC, 1, start, end);
    b.local("$completion", CONT_DESC, 2, start, end);
    method_node(
        op::ACC_PUBLIC | op::ACC_FINAL,
        "create",
        "(Ljava/lang/Object;Lkotlin/coroutines/Continuation;)Lkotlin/coroutines/Continuation;",
        Some("(Ljava/lang/Object;Lkotlin/coroutines/Continuation<*>;)Lkotlin/coroutines/Continuation<Lkotlin/Unit;>;".to_owned()),
        b.finish(),
    )
}

/// The load opcode of a value of `descriptor`.
fn load_opcode(descriptor: &str) -> i32 {
    match descriptor {
        "I" | "Z" | "C" | "B" | "S" => op::ILOAD,
        "J" => op::LLOAD,
        "F" => op::FLOAD,
        "D" => op::DLOAD,
        _ => op::ALOAD,
    }
}

/// The slots a value of `descriptor` takes (`J` and `D` are wide).
fn width(descriptor: &str) -> i32 {
    if matches!(descriptor, "J" | "D") {
        2
    } else {
        1
    }
}

/// A descriptor as a generic signature writes it: `List<Integer>` for `java/util/List`, the descriptor otherwise.
fn generic_descriptor(descriptor: &str) -> String {
    if descriptor == LIST_DESC {
        "Ljava/util/List<Ljava/lang/Integer;>;".to_owned()
    } else {
        descriptor.to_owned()
    }
}
