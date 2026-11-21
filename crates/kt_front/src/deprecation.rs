//! The `@Deprecated` annotation of a function declaration, read from its written arguments.

use kt_parse::ast::{Expr, Modifiers, StringPart, TypeRef};

/// A `@Deprecated` annotation: its message and the expression of its `replaceWith`, when it has one.
#[derive(Debug, Clone)]
pub struct Deprecated {
    pub message: String,
    /// The expression and the imports of the `replaceWith`, when it has one.
    pub replace_with: Option<(String, Vec<String>)>,
}

/// The `@Deprecated` annotation of a declaration, with its `message` and its `replaceWith` (whose
/// `imports` must be empty). A `level` is refused.
pub fn deprecated(modifiers: &Modifiers) -> Result<Option<Deprecated>, String> {
    let Some(annotation) = modifiers.annotations.iter().find(|annotation| {
        matches!(&annotation.ty, TypeRef::Named { parts, .. }
            if parts.last().is_some_and(|part| part.name == "Deprecated"))
    }) else {
        return Ok(None);
    };
    let mut message = None;
    let mut replace_with = None;
    for (index, argument) in annotation.arguments.iter().enumerate() {
        let name = match &argument.name {
            Some(name) => name.as_str(),
            None => ["message", "replaceWith", "level"]
                .get(index)
                .copied()
                .ok_or("@Deprecated: too many arguments")?,
        };
        match name {
            "message" => message = Some(literal_string(&argument.value)?),
            "replaceWith" => replace_with = Some(replace_with_arguments(&argument.value)?),
            _ => {
                return Err(format!(
                    "@Deprecated: the argument {name} is not supported yet"
                ));
            }
        }
    }
    let message = message.ok_or("@Deprecated: a message is needed")?;
    Ok(Some(Deprecated {
        message,
        replace_with,
    }))
}

/// The value of a constant string: a literal, or literals joined with `+`, as kotlinc folds them.
fn literal_string(expression: &Expr) -> Result<String, String> {
    match expression {
        Expr::String { parts, .. } => parts
            .iter()
            .map(|part| match part {
                StringPart::Text(text) => Ok(text.as_str()),
                StringPart::Expression(_) => {
                    Err("@Deprecated: a template is not supported yet".to_owned())
                }
            })
            .collect::<Result<String, String>>(),
        Expr::Binary {
            operator,
            left,
            right,
            ..
        } if operator == "+" => Ok(literal_string(left)? + &literal_string(right)?),
        _ => Err("@Deprecated: an argument must be a string constant".to_owned()),
    }
}

/// The expression and the imports of a `ReplaceWith("...", "imports"...)`.
fn replace_with_arguments(expression: &Expr) -> Result<(String, Vec<String>), String> {
    let Expr::Call {
        callee, arguments, ..
    } = expression
    else {
        return Err("@Deprecated: replaceWith must be a ReplaceWith call".to_owned());
    };
    if !matches!(callee.as_ref(), Expr::Name { name, .. } if name == "ReplaceWith") {
        return Err("@Deprecated: replaceWith must be a ReplaceWith call".to_owned());
    }
    let Some((first, imports)) = arguments.split_first() else {
        return Err("@Deprecated: ReplaceWith needs an expression".to_owned());
    };
    let imports = imports
        .iter()
        .map(|argument| literal_string(&argument.value))
        .collect::<Result<Vec<_>, String>>()?;
    Ok((literal_string(&first.value)?, imports))
}
