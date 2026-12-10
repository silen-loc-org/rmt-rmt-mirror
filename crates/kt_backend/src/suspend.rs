//! A suspend lambda: the class of `sequence { .. }` or `iterator { .. }`, a `RestrictedSuspendLambda` state
//! machine (rows 15u35f2a, 15u35f2a2, 15u35f2b, 15u35f2b1, 15u35f2d, 15u35f2e, 15u35f2f). Three bodies are built
//! (`Shape`): a straight list of `yield(<constant of Int, Long or String>)` and `yieldAll(<Int source>)` calls
//! (`Shape::Yields`), a counter loop `var i = c; while (true) { yield(i or i * c); i++ or i += c }` over `Int` with
//! `i` spilled to `I$0` (`Shape::Counter`), and a `for (x in list) yield(x * c)` over a captured `List<Int>`, with
//! the list in the field `$list` (`Shape::Iterate`). Every other suspend lambda is refused naming its row
//! (`lambda.rs:lambda_with`, `suspend.rs:open_row`).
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

/// The value of one `yield` call: a constant of the element type.
pub(crate) enum YieldValue {
    Int(i32),
    Long(i64),
    String(String),
    /// A `Double` constant (`ldc2_w`, `Boxing.boxDouble`), row 15u35f2a2a.
    Double(f64),
    /// A `Char` constant (pushed as an `int`, `Boxing.boxChar`), row 15u35f2a2a.
    Char(u16),
    /// A `Boolean` constant (`iconst_0` or `iconst_1`, `Boxing.boxBoolean`), row 15u35f2a2a.
    Boolean(bool),
    /// `yieldAll(..)` of a constant `Int` source (row 15u35f2e): the `Iterable` or `Sequence` overload.
    All(Source),
}

/// The source of a `yieldAll(..)`: `listOf(c, ..)` (an `Iterable`, from a vararg array), `c1..c2` (an
/// `IntRange`) or `sequenceOf(c, ..)` (a `Sequence`, from a vararg array). Derived from kotlinc 2.4.21 output
/// (probes `yall1` to `yall4`, fixture `seqyieldall15u35f2e`).
pub(crate) enum Source {
    List(Vec<i32>),
    Range(i32, i32),
    Sequence(Vec<i32>),
}

/// The yields of a suspend lambda: the line and the value of each, and the line of its end.
pub(crate) struct Yields {
    /// The line of the lambda (`sequence {`), which the state machine's own code is on.
    pub line: u32,
    /// The element type of the `sequence { }`.
    pub element: Element,
    pub lines: Vec<u32>,
    pub values: Vec<YieldValue>,
    pub end_line: u32,
    /// The name of the builder function (`sequence`, or `iterator` for row 15u35f2f): the scope's name is
    /// `$this$<builder>`.
    pub builder: String,
}

/// The shape of a suspend lambda that is the body of `sequence { .. }`, which the state machine of its
/// row builds: a straight list of yields of constants (row 15u35f2a), or a counter loop (row 15u35f2b).
pub(crate) enum Shape {
    Yields(Yields),
    Counter(Counter),
    Iterate(Iterate),
}

impl Shape {
    /// The element type of the `sequence { }`.
    fn element(&self) -> Element {
        match self {
            Shape::Yields(yields) => yields.element,
            Shape::Counter(_) | Shape::Iterate(_) => Element::Int,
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
    if sequence && let Some(counter) = counter_loop(lambda, element, statements, names) {
        return Some(Shape::Counter(counter));
    }
    if sequence && let Some(iterate) = iterate_loop(lambda, element, statements, *end_line, names) {
        return Some(Shape::Iterate(iterate));
    }
    straight_yields(lambda, element, statements, *end_line).map(Shape::Yields)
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

/// The element of a `yieldAll` argument's source, which is an `Int` constant or a list of them.
fn int_constant_of(expr: &Expr<'_>) -> Option<i32> {
    match crate::code::const_property_value_in(expr, &|_| None)? {
        kt_asm::symbols::Constant::Int(value) => Some(value),
        _ => None,
    }
}

/// The vararg elements of a call to a stdlib `vararg` function of `facade` (`CollectionsKt.listOf`), two or
/// more `Int` constants (the one-element overloads are not measured yet).
fn vararg_ints(args: &[Argument<'_>]) -> Option<Vec<i32>> {
    let [Argument::Vararg(elements, _)] = args else {
        return None;
    };
    if elements.len() < 2 {
        return None;
    }
    let mut values = Vec::with_capacity(elements.len());
    for (spread, element) in elements {
        if *spread {
            return None;
        }
        values.push(int_constant_of(element)?);
    }
    Some(values)
}

/// The source of `yieldAll(..)` (row 15u35f2e): `listOf(c, c, ..)`, `c1..c2`, or `sequenceOf(c, c, ..)`.
fn yield_all_source(value: &Expr<'_>) -> Option<Source> {
    match value {
        Expr::Call { function, args, .. }
            if function.name == "listOf"
                && matches!(&function.owner, Owner::Package { facade: Some(facade), .. } if facade == "kotlin/collections/CollectionsKt") =>
        {
            vararg_ints(args).map(Source::List)
        }
        Expr::Call { function, args, .. }
            if function.name == "sequenceOf"
                && matches!(&function.owner, Owner::Package { facade: Some(facade), .. } if facade == "kotlin/sequences/SequencesKt") =>
        {
            vararg_ints(args).map(Source::Sequence)
        }
        Expr::Call {
            function,
            dispatch: Some(start),
            args,
            ..
        } if function.name == "rangeTo"
            && matches!(&function.owner, Owner::Class(class) if class.internal_name() == INT) =>
        {
            let [Argument::Value(end)] = args.as_slice() else {
                return None;
            };
            Some(Source::Range(
                int_constant_of(start)?,
                int_constant_of(end)?,
            ))
        }
        _ => None,
    }
}

/// The yields of a suspend lambda whose body is a straight list of `yield(<constant of the element type>)`
/// calls (row 15u35f2a, 15u35f2a2), and of `yieldAll(<source>)` calls over `Int` (row 15u35f2e).
fn straight_yields(
    lambda: &Lambda<'_>,
    element: Element,
    statements: &[Statement<'_>],
    end_line: u32,
) -> Option<Yields> {
    if !lambda.captures.is_empty() {
        return None;
    }
    let mut yields = Yields {
        line: lambda.line,
        element,
        lines: Vec::new(),
        values: Vec::new(),
        end_line,
        builder: lambda.receiver_name.clone()?,
    };
    for statement in statements {
        let Statement::Expr(Expr::Call {
            function,
            args,
            line,
            ..
        }) = statement
        else {
            return None;
        };
        let is_scope = matches!(&function.owner, Owner::Class(id) if id.internal_name() == SCOPE);
        let [Argument::Value(value)] = args.as_slice() else {
            return None;
        };
        if !is_scope {
            return None;
        }
        let value = match function.name.as_str() {
            "yield" => {
                // A constant of the element type, folded as kotlinc folds it (`yield(1 + 2)` is `3`,
                // `yield("y" + "z")` is `"yz"`).
                match element {
                    Element::String => {
                        YieldValue::String(crate::code::constant_string_text(value, &|_| None)?)
                    }
                    // `Double`, `Char` and `Boolean` literals (row 15u35f2a2a). `0.0` and `1.0` are `dconst`
                    // (not built), so they are refused.
                    Element::Double => {
                        match crate::code::const_property_value_in(value, &|_| None)? {
                            kt_asm::symbols::Constant::Double(value)
                                if value.to_bits() != 0.0f64.to_bits() && value != 1.0 =>
                            {
                                YieldValue::Double(value)
                            }
                            _ => return None,
                        }
                    }
                    Element::Char => match value {
                        Expr::Const {
                            value: FirConstant::Char(value),
                            ..
                        } => YieldValue::Char(*value),
                        _ => return None,
                    },
                    Element::Boolean => match value {
                        Expr::Const {
                            value: FirConstant::Boolean(value),
                            ..
                        } => YieldValue::Boolean(*value),
                        _ => return None,
                    },
                    _ => match (
                        element,
                        crate::code::const_property_value_in(value, &|_| None)?,
                    ) {
                        (Element::Int, kt_asm::symbols::Constant::Int(value)) => {
                            YieldValue::Int(value)
                        }
                        (Element::Long, kt_asm::symbols::Constant::Long(value)) => {
                            YieldValue::Long(value)
                        }
                        _ => return None,
                    },
                }
            }
            "yieldAll" if element == Element::Int => YieldValue::All(yield_all_source(value)?),
            _ => return None,
        };
        yields.lines.push(*line);
        yields.values.push(value);
    }
    (!yields.values.is_empty()).then_some(yields)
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
        self.insns.push(Insn::Method(
            opcode,
            owner.to_owned(),
            name.to_owned(),
            descriptor.to_owned(),
            false,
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

    /// A `long` constant: `lconst_0`, `lconst_1`, else `ldc2_w`.
    fn long(&mut self, value: i64) {
        match value {
            0 => self.op(op::LCONST_0),
            1 => self.op(op::LCONST_1),
            _ => self.insns.push(Insn::Ldc(Constant::Long(value))),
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

/// The constructor `<init>(Continuation)`: `super(2, completion)`. A state machine with a captured `List`
/// (`Shape::Iterate`) takes it first, and stores it in `$list` before the super call.
fn constructor(class: &str, captured: Option<&Iterate>) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    if let Some(iterate) = captured {
        b.var(op::ALOAD, 0);
        b.var(op::ALOAD, 1);
        b.field(
            op::PUTFIELD,
            class,
            &format!("${}", iterate.captured),
            LIST_DESC,
        );
    }
    b.var(op::ALOAD, 0);
    b.int(2);
    let completion = if captured.is_some() { 2 } else { 1 };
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
    match captured {
        Some(iterate) => {
            b.local(&format!("${}", iterate.captured), LIST_DESC, 1, start, end);
            b.local("$completion", CONT_DESC, 2, start, end);
            method_node(
                0,
                "<init>",
                "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V",
                Some(format!(
                    "(Ljava/util/List<Ljava/lang/Integer;>;Lkotlin/coroutines/Continuation<-L{class};>;)V"
                )),
                b.finish(),
            )
        }
        None => {
            b.local("$completion", CONT_DESC, 1, start, end);
            method_node(
                0,
                "<init>",
                "(Lkotlin/coroutines/Continuation;)V",
                Some(format!("(Lkotlin/coroutines/Continuation<-L{class};>;)V")),
                b.finish(),
            )
        }
    }
}

/// `invokeSuspend(Object)`: the state machine. Its state `k` (`label == k`) resumes after the `k`-th
/// suspension point; the state after the last one returns `Unit`.
///
/// Layout, as kotlinc emits it: the scope is read from `L$0` into local 2, `COROUTINE_SUSPENDED` into
/// local 3, then the `tableswitch` on `label`. Each state starts with `throwOnFailure(result)`; a state
/// after a suspension point loads `result` again and pops it at the point's resume label. A suspension
/// point stores the scope in `L$0` (nulled when the scope is not used after it), sets `label`, calls
/// `yield`, and returns `COROUTINE_SUSPENDED` when the call suspends.
fn invoke_suspend_yields(class: &str, yields: &Yields) -> MethodNode {
    let count = yields.values.len();
    // The vararg array of a `listOf`/`sequenceOf` source is local 3, so the marker is local 4 (probes `yall1`, `yall4`).
    let arrays = yields.values.iter().any(|value| {
        matches!(
            value,
            YieldValue::All(Source::List(_) | Source::Sequence(_))
        )
    });
    let marker = if arrays { 4 } else { 3 };
    let scope_name = format!("$this${}", yields.builder);
    let stmt_line = |index: usize| {
        if index < count {
            yields.lines[index]
        } else {
            yields.end_line
        }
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
    // The state machine's own lines are the lambda's line (`line 1`).
    b.line(body, yields.line);
    b.var(op::ASTORE, marker);
    b.var(op::ALOAD, 0);
    b.field(op::GETFIELD, class, "label", "I");
    let states: Vec<usize> = (0..=count).map(|_| b.label()).collect();
    let default = b.label();
    b.insns.push(Insn::TableSwitch {
        min: 0,
        max: count as i32,
        default,
        labels: states.clone(),
    });
    let pops: Vec<usize> = (0..count).map(|_| b.label()).collect();
    for index in 0..=count {
        b.mark(states[index]);
        b.var(op::ALOAD, 1);
        b.method(
            op::INVOKESTATIC,
            "kotlin/ResultKt",
            "throwOnFailure",
            "(Ljava/lang/Object;)V",
        );
        if index == 0 {
            let first = b.label();
            b.mark(first);
            b.line(first, stmt_line(0));
        } else {
            b.var(op::ALOAD, 1);
            b.mark(pops[index - 1]);
            b.line(pops[index - 1], stmt_line(index));
            b.op(op::POP);
        }
        if index == count {
            b.field(op::GETSTATIC, "kotlin/Unit", "INSTANCE", UNIT_DESC);
            b.op(op::ARETURN);
            continue;
        }
        // The suspension point `index`: the scope is the receiver, then the value, then the continuation.
        b.var(op::ALOAD, 2);
        // The value is pushed as its element type, and boxed as `Boxing` boxes it (`boxInt`, `boxLong`);
        // a `String` is already a reference.
        match &yields.values[index] {
            YieldValue::All(source) => yield_all_value(&mut b, source),
            YieldValue::Int(value) => {
                b.int(*value);
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxInt",
                    "(I)Ljava/lang/Integer;",
                );
            }
            YieldValue::Long(value) => {
                b.long(*value);
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxLong",
                    "(J)Ljava/lang/Long;",
                );
            }
            YieldValue::String(value) => b.insns.push(Insn::Ldc(Constant::String(value.clone()))),
            YieldValue::Double(value) => {
                b.insns.push(Insn::Ldc(Constant::Double(*value)));
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxDouble",
                    "(D)Ljava/lang/Double;",
                );
            }
            YieldValue::Char(value) => {
                b.int(i32::from(*value));
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxChar",
                    "(C)Ljava/lang/Character;",
                );
            }
            YieldValue::Boolean(value) => {
                b.int(i32::from(*value));
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxBoolean",
                    "(Z)Ljava/lang/Boolean;",
                );
            }
        }
        b.var(op::ALOAD, 0);
        b.type_insn(op::CHECKCAST, CONTINUATION);
        // A point on the same line as the point before it gets a line entry of its own, where the spill starts
        // (derived from kotlinc output, probes `ll`, `ld`, `iter`, `yall2`: `yield(1); yield(2)` on one line).
        if index >= 1 && yields.lines[index] == yields.lines[index - 1] {
            let spill = b.label();
            b.mark(spill);
            b.line(spill, yields.lines[index]);
        }
        b.var(op::ALOAD, 0);
        b.var(op::ALOAD, 2);
        // The scope is not used after the last suspension point, so its spilled copy is nulled.
        if index + 1 == count {
            b.method(
                op::INVOKESTATIC,
                "kotlin/coroutines/jvm/internal/SpillingKt",
                "nullOutSpilledVariable",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
            );
        }
        b.field(op::PUTFIELD, class, "L$0", OBJECT_DESC);
        b.var(op::ALOAD, 0);
        b.int(index as i32 + 1);
        b.field(op::PUTFIELD, class, "label", "I");
        match &yields.values[index] {
            YieldValue::All(Source::Sequence(_)) => b.method(
                op::INVOKEVIRTUAL,
                SCOPE,
                "yieldAll",
                "(Lkotlin/sequences/Sequence;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
            ),
            YieldValue::All(_) => b.method(
                op::INVOKEVIRTUAL,
                SCOPE,
                "yieldAll",
                "(Ljava/lang/Iterable;Lkotlin/coroutines/Continuation;)Ljava/lang/Object;",
            ),
            _ => b.method(op::INVOKEVIRTUAL, SCOPE, "yield", YIELD_DESC),
        }
        b.op(op::DUP);
        b.var(op::ALOAD, marker);
        b.jump(op::IF_ACMPNE, pops[index]);
        let ret = b.label();
        b.mark(ret);
        b.line(ret, yields.line);
        b.var(op::ALOAD, marker);
        b.op(op::ARETURN);
    }
    b.mark(default);
    b.line(default, yields.line);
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
    b.local("this", &format!("L{class};"), 0, start, end);
    b.local("$result", OBJECT_DESC, 1, start, end);
    b.local(
        &scope_name,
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

/// The value of a `yieldAll` point, pushed after the scope (`Source`): a vararg array in local 3 (`listOf`,
/// `sequenceOf`), or an `IntRange`; an `Iterable` is cast to `Iterable` (kotlinc's cast of the argument).
/// Derived from kotlinc 2.4.21 output (probes `yall1` to `yall3`).
fn yield_all_value(b: &mut Body, source: &Source) {
    match source {
        Source::List(values) | Source::Sequence(values) => {
            b.int(values.len() as i32);
            b.type_insn(op::ANEWARRAY, "java/lang/Integer");
            b.var(op::ASTORE, 3);
            for (index, value) in values.iter().enumerate() {
                b.var(op::ALOAD, 3);
                b.int(index as i32);
                b.int(*value);
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/coroutines/jvm/internal/Boxing",
                    "boxInt",
                    "(I)Ljava/lang/Integer;",
                );
                b.op(op::AASTORE);
            }
            b.var(op::ALOAD, 3);
            if let Source::Sequence(_) = source {
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/sequences/SequencesKt",
                    "sequenceOf",
                    "([Ljava/lang/Object;)Lkotlin/sequences/Sequence;",
                );
            } else {
                b.method(
                    op::INVOKESTATIC,
                    "kotlin/collections/CollectionsKt",
                    "listOf",
                    "([Ljava/lang/Object;)Ljava/util/List;",
                );
                b.type_insn(op::CHECKCAST, "java/lang/Iterable");
            }
        }
        Source::Range(start, end) => {
            b.type_insn(op::NEW, "kotlin/ranges/IntRange");
            b.op(op::DUP);
            b.int(*start);
            b.int(*end);
            b.method(
                op::INVOKESPECIAL,
                "kotlin/ranges/IntRange",
                "<init>",
                "(II)V",
            );
            b.type_insn(op::CHECKCAST, "java/lang/Iterable");
        }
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
fn invoke_suspend(class: &str, shape: &Shape) -> MethodNode {
    match shape {
        Shape::Yields(yields) => invoke_suspend_yields(class, yields),
        Shape::Counter(counter) => invoke_suspend_counter(class, counter),
        Shape::Iterate(iterate) => invoke_suspend_iterate(class, iterate),
    }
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

/// `create(Object, Continuation)`: a new instance whose `L$0` is the receiver `value`; a captured list is
/// read from the field of this instance (`$list`).
fn create(class: &str, captured: Option<&Iterate>) -> MethodNode {
    let mut b = Body::default();
    let start = b.label();
    b.mark(start);
    b.type_insn(op::NEW, class);
    b.op(op::DUP);
    if let Some(iterate) = captured {
        b.var(op::ALOAD, 0);
        b.field(
            op::GETFIELD,
            class,
            &format!("${}", iterate.captured),
            LIST_DESC,
        );
    }
    b.var(op::ALOAD, 2);
    b.method(
        op::INVOKESPECIAL,
        class,
        "<init>",
        if captured.is_some() {
            "(Ljava/util/List;Lkotlin/coroutines/Continuation;)V"
        } else {
            "(Lkotlin/coroutines/Continuation;)V"
        },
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
        Shape::Yields(yields) => {
            let count = yields.values.len();
            // The point's next line is the next statement's; the last one's is the lambda's end, or `-1` when the end
            // is on the last statement's line (derived from kotlinc output, probes `la`, `le`, `ll`, `ld`, `lb`).
            let next_lines: Vec<i64> = (0..count)
                .map(|index| match yields.lines.get(index + 1) {
                    Some(line) => i64::from(*line),
                    None if yields.end_line == yields.lines[count - 1] => -1,
                    None => i64::from(yields.end_line),
                })
                .collect();
            (
                yields.lines.iter().map(|line| i64::from(*line)).collect(),
                next_lines,
                (0..count as i64).collect(),
                vec!["L$0".to_owned(); count],
                vec![format!("$this${}", yields.builder); count],
            )
        }
        Shape::Counter(counter) => (
            vec![i64::from(counter.yield_line)],
            vec![i64::from(counter.inc_line)],
            vec![0, 0],
            vec!["L$0".to_owned(), "I$0".to_owned()],
            vec!["$this$sequence".to_owned(), counter.name.clone()],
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
fn state_machine_class(name: &str, code: &Code<'_>, source_file: &str, shape: &Shape) -> ClassNode {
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
        inner_classes: vec![InnerClassNode {
            name: name.to_owned(),
            outer: None,
            inner: None,
            access: op::ACC_STATIC | op::ACC_FINAL,
        }],
        visible_annotations: vec![
            debug_metadata(name, source_file, shape),
            metadata(shape.element()),
        ],
        invisible_annotations: Vec::new(),
        fields: {
            // The spilled `int` field comes first, then `label`, then the `Object` fields (fixture `seqspill15u35f2b`).
            let mut fields = Vec::new();
            // The iterator (`L$1`) and `x` (`I$0`) of a `for` loop; `I$0` alone for a counter loop.
            if matches!(shape, Shape::Iterate(_)) {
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
            constructor(name, shape.captured()),
            invoke_suspend(name, shape),
            create(name, shape.captured()),
            invoke(name, shape.element()),
            bridge(name),
        ],
    }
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
    let class = state_machine_class(&name, code, &source_file, shape);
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
    // A `while` whose `if` takes a lambda (`if ((2 until n).none { n % it == 0 }) yield(n)`, row 15u35f2b3c): the
    // inlined call's locals, and the `var` the lambda reads, which is boxed (`Ref$IntRef`).
    let inline_in_loop = statements.iter().any(|statement| match statement {
        Statement::While {
            body: Expr::Block { statements, .. },
            ..
        } => statements.iter().any(|statement| {
            matches!(
                statement,
                Statement::Expr(Expr::If { condition, .. }) if takes_lambda(condition)
            )
        }),
        _ => false,
    });
    if inline_in_loop {
        return "15u35f2b3c";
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
