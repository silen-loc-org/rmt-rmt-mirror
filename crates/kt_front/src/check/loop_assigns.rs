//! The names a loop assigns: a loop's back edge merges a local's value at its head, so the flow facts of
//! a local the loop assigns (a smart cast, a `null` or a constant from before the loop) do not hold in the
//! loop (row 15u36b). kotlinc's `PreliminaryLoopVisitor` collects these locals before the loop is checked.
// Kotlin: compiler/fir/semantics/src/org/jetbrains/kotlin/fir/resolve/dfa/PreliminaryLoopVisitor.kt

use kt_parse::ast::{
    Argument, Block, Catch, Declaration, Expr, FunctionBody, Lambda, Statement, StringPart,
    WhenCondition, WhenEntry, WhenSubject,
};

/// The names that a loop's body or condition assigns: `x = v`, `x += v`, `x++`, `--x`, in any nested expression,
/// including the bodies of lambdas and local functions (a closure that assigns a local is a store as well).
pub fn assigned_names(expr: &Expr, names: &mut Vec<String>) {
    match expr {
        Expr::Integer { .. }
        | Expr::Real { .. }
        | Expr::Char { .. }
        | Expr::Boolean { .. }
        | Expr::Null { .. }
        | Expr::Name { .. }
        | Expr::This { .. }
        | Expr::Super { .. }
        | Expr::Break { .. }
        | Expr::Continue { .. }
        | Expr::Object { .. } => {}
        Expr::String { parts, .. } => {
            for part in parts {
                if let StringPart::Expression(expr) = part {
                    assigned_names(expr, names);
                }
            }
        }
        Expr::Parenthesized(inner) | Expr::Annotated { value: inner, .. } => {
            assigned_names(inner, names)
        }
        Expr::Call {
            callee,
            arguments,
            trailing_lambda,
            ..
        } => {
            assigned_names(callee, names);
            arguments_names(arguments, names);
            if let Some(lambda) = trailing_lambda {
                lambda_names(lambda, names);
            }
        }
        Expr::Index {
            receiver, indices, ..
        } => {
            assigned_names(receiver, names);
            for index in indices {
                assigned_names(index, names);
            }
        }
        Expr::Member { receiver, .. } => assigned_names(receiver, names),
        Expr::Prefix {
            operator, operand, ..
        }
        | Expr::Postfix {
            operator, operand, ..
        } => {
            if matches!(operator.as_str(), "++" | "--")
                && let Expr::Name { name, .. } = strip(operand)
            {
                names.push(name.clone());
            }
            assigned_names(operand, names);
        }
        Expr::Binary { left, right, .. } => {
            assigned_names(left, names);
            assigned_names(right, names);
        }
        Expr::Is { value, .. } | Expr::As { value, .. } => assigned_names(value, names),
        Expr::Lambda(lambda) => lambda_names(lambda, names),
        Expr::AnonymousFunction(function) => {
            if let Some(FunctionBody::Block(block)) = &function.body {
                block_names(block, names);
            } else if let Some(FunctionBody::Expression(body)) = &function.body {
                assigned_names(body, names);
            }
        }
        Expr::If {
            condition,
            then,
            otherwise,
            ..
        } => {
            assigned_names(condition, names);
            assigned_names(then, names);
            if let Some(otherwise) = otherwise {
                assigned_names(otherwise, names);
            }
        }
        Expr::When {
            subject, entries, ..
        } => {
            match subject.as_deref() {
                Some(WhenSubject::Expression(value)) => assigned_names(value, names),
                Some(WhenSubject::Variable { value, .. }) => assigned_names(value, names),
                None => {}
            }
            for entry in entries {
                when_entry_names(entry, names);
            }
        }
        Expr::Try {
            body,
            catches,
            finally,
            ..
        } => {
            block_names(body, names);
            for Catch { body, .. } in catches {
                block_names(body, names);
            }
            if let Some(finally) = finally {
                block_names(finally, names);
            }
        }
        Expr::Throw { value, .. } => assigned_names(value, names),
        Expr::Return { value, .. } => {
            if let Some(value) = value {
                assigned_names(value, names);
            }
        }
        Expr::CallableReference { receiver, .. } => {
            if let Some(receiver) = receiver {
                assigned_names(receiver, names);
            }
        }
        Expr::ClassLiteral { receiver, .. } => assigned_names(receiver, names),
        Expr::Labeled { value, .. } => assigned_names(value, names),
        Expr::Block(block) => block_names(block, names),
        Expr::Statement(statement) => statement_names(statement, names),
    }
}

fn strip(expr: &Expr) -> &Expr {
    match expr {
        Expr::Parenthesized(inner) => strip(inner),
        other => other,
    }
}

fn arguments_names(arguments: &[Argument], names: &mut Vec<String>) {
    for argument in arguments {
        assigned_names(&argument.value, names);
    }
}

fn lambda_names(lambda: &Lambda, names: &mut Vec<String>) {
    block_names(&lambda.body, names);
}

fn block_names(block: &Block, names: &mut Vec<String>) {
    for statement in &block.statements {
        statement_names(statement, names);
    }
}

fn when_entry_names(entry: &WhenEntry, names: &mut Vec<String>) {
    for condition in &entry.conditions {
        match condition {
            WhenCondition::Expression(value) | WhenCondition::In { range: value, .. } => {
                assigned_names(value, names)
            }
            WhenCondition::Is { .. } => {}
        }
    }
    assigned_names(&entry.body, names);
}

fn statement_names(statement: &Statement, names: &mut Vec<String>) {
    match statement {
        Statement::Declaration(Declaration::Property(property)) => {
            if let Some(initializer) = &property.initializer {
                assigned_names(initializer, names);
            }
        }
        Statement::Declaration(_) => {}
        Statement::Destructuring { value, .. } => assigned_names(value, names),
        Statement::Expression(expr) => assigned_names(expr, names),
        Statement::Assignment { target, value, .. } => {
            if let Expr::Name { name, .. } = strip(target) {
                names.push(name.clone());
            }
            assigned_names(target, names);
            assigned_names(value, names);
        }
        Statement::For { iterable, body, .. } => {
            assigned_names(iterable, names);
            assigned_names(body, names);
        }
        Statement::While {
            condition, body, ..
        }
        | Statement::DoWhile {
            condition, body, ..
        } => {
            assigned_names(condition, names);
            assigned_names(body, names);
        }
    }
}
