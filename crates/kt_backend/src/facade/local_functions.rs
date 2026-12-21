use super::*;
use kt_front::check::CheckedClass;
use kt_front::fir::{Body, Local, LocalKind};

/// Registers the local functions declared in the top-level functions and the class members of a file before the
/// file's classes are lowered. An anonymous object is lowered with the classes, before the file's facade, so a
/// member of it that calls a local function of its enclosing function needs the method's owner, name and captures
/// (`call_local`). The owner, name and captures are those `lower_function` registers when it lowers the body.
/// Derived from kotlinc output (probe `r44g3c`: `MainKt$make$o$1` calls `make$inc(Ref$IntRef)` with the object's
/// cell field).
pub fn register_file_local_functions<'a>(
    functions: &[CheckedFunction<'a>],
    classes: &[CheckedClass<'a>],
    facades: &Module<'a>,
) {
    for function in functions {
        register_body_locals(function, facades, None);
    }
    for class in classes {
        let name = class.symbol.id.internal_name();
        for function in &class.functions {
            register_body_locals(function, facades, Some(&name));
        }
    }
}

fn register_body_locals<'a>(
    function: &CheckedFunction<'a>,
    facades: &Module<'a>,
    instance: Option<&str>,
) {
    let symbol = &function.symbol;
    let Origin::Source { file } = &symbol.origin else {
        return;
    };
    register_statements(
        &function.body,
        &symbol.name,
        *file,
        facades,
        instance,
        &function.body.locals,
    );
}

/// The local functions of a body's statements, named after `enclosing`. A local of a local is lowered with no
/// instance (`lower_function` passes `None` for a local), so its owner comes from `instance` as the outer's did.
fn register_statements<'a>(
    body: &Body<'a>,
    enclosing: &str,
    file: usize,
    facades: &Module<'a>,
    instance: Option<&str>,
    locals: &[Local],
) {
    let Some(Expr::Block { statements, .. }) = &body.body else {
        return;
    };
    for statement in statements {
        let Statement::Function {
            function: local,
            body: inner,
            captures,
            ..
        } = statement
        else {
            continue;
        };
        let Owner::Local(key) = local.owner else {
            continue;
        };
        let owner = match instance {
            Some(class) => class.to_owned(),
            None => facades.get(file).cloned().unwrap_or_default(),
        };
        let name = format!("{enclosing}${}", local.name);
        facades.register_local(key, &owner, &name, captures.clone());
        facades.register_local_capture_names(key, capture_parameter_names(captures, locals));
        // A local of a local is owned by the enclosing local's owner, as `lower_function` names it (the class of
        // a member, or the file's facade).
        register_statements(inner, &name, file, facades, instance, locals);
    }
}

/// The parameter names of a local function's captured values, as `lower_function` names them: a shared local's
/// cell as the local, a captured parameter of the enclosing function as `$name`, another captured value as its
/// name, the enclosing `this` as `this$0`. `locals` is the enclosing function's table.
pub fn capture_parameter_names(captures: &[Capture], locals: &[Local]) -> Vec<String> {
    captures
        .iter()
        .filter_map(|capture| match capture {
            Capture::Local {
                id, name, shared, ..
            } => {
                let parameter = locals
                    .get(*id as usize)
                    .is_some_and(|local| local.kind == LocalKind::Parameter);
                Some(if *shared || !parameter {
                    name.clone()
                } else {
                    format!("${name}")
                })
            }
            Capture::This => Some("this$0".to_owned()),
            Capture::Receiver { .. } => None,
        })
        .collect()
}
