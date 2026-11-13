//! Tree-shape tests for the rules that decide how Kotlin parses: precedence, newlines, trailing
//! lambdas, the `<` trial parse and `else` in `when` entries.

use crate::ast::*;
use crate::parse;

/// A compact rendering of an expression: `(op left right)`, `(call callee args... {lambda})`.
fn sx(expr: &Expr) -> String {
    match expr {
        Expr::Integer { text, .. } | Expr::Real { text, .. } => text.clone(),
        Expr::Char { value, .. } => format!("'{value}'"),
        Expr::Boolean { value, .. } => value.to_string(),
        Expr::Null { .. } => "null".to_owned(),
        Expr::String { parts, .. } => {
            let parts: Vec<String> = parts
                .iter()
                .map(|part| match part {
                    StringPart::Text(text) => format!("{text:?}"),
                    StringPart::Expression(expr) => format!("${}", sx(expr)),
                })
                .collect();
            format!("(str {})", parts.join(" "))
        }
        Expr::Name { name, .. } => name.clone(),
        Expr::This { label, .. } => match label {
            Some(label) => format!("this@{label}"),
            None => "this".to_owned(),
        },
        Expr::Super { .. } => "super".to_owned(),
        Expr::Parenthesized(inner) => format!("({})", sx(inner)),
        Expr::Call {
            callee,
            type_arguments,
            arguments,
            trailing_lambda,
            ..
        } => {
            let mut out = format!("(call {}", sx(callee));
            if !type_arguments.is_empty() {
                out.push_str(&format!(" <{}>", type_arguments.len()));
            }
            for argument in arguments {
                out.push(' ');
                if let Some(name) = &argument.name {
                    out.push_str(&format!("{name}="));
                }
                out.push_str(&sx(&argument.value));
            }
            if let Some(lambda) = trailing_lambda {
                out.push_str(&format!(" {}", sx(&Expr::Lambda(lambda.clone()))));
            }
            out.push(')');
            out
        }
        Expr::Index {
            receiver, indices, ..
        } => format!(
            "(index {} {})",
            sx(receiver),
            indices.iter().map(sx).collect::<Vec<_>>().join(" ")
        ),
        Expr::Member {
            receiver,
            name,
            safe,
            ..
        } => format!(
            "({} {} {name})",
            if *safe { "?." } else { "." },
            sx(receiver)
        ),
        Expr::Prefix {
            operator, operand, ..
        } => format!("({operator} {})", sx(operand)),
        Expr::Postfix {
            operator, operand, ..
        } => format!("(post{operator} {})", sx(operand)),
        Expr::Binary {
            operator,
            left,
            right,
            ..
        } => format!("({operator} {} {})", sx(left), sx(right)),
        Expr::Is {
            value, negated, ty, ..
        } => format!(
            "({} {} {})",
            if *negated { "!is" } else { "is" },
            sx(value),
            ty_name(ty)
        ),
        Expr::As {
            value, safe, ty, ..
        } => format!(
            "({} {} {})",
            if *safe { "as?" } else { "as" },
            sx(value),
            ty_name(ty)
        ),
        Expr::Lambda(lambda) => {
            let parameters: Vec<String> = lambda
                .parameters
                .iter()
                .map(|parameter| match parameter {
                    LambdaParameter::Name { name, .. } => name.clone(),
                    LambdaParameter::Destructuring(names) => format!(
                        "({})",
                        names
                            .iter()
                            .map(|name| name.clone().unwrap_or_else(|| "_".to_owned()))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                })
                .collect();
            let arrow = if lambda.has_arrow {
                format!("{} -> ", parameters.join(" "))
            } else {
                String::new()
            };
            format!("{{{arrow}{}}}", statements(&lambda.body.statements))
        }
        Expr::If {
            condition,
            then,
            otherwise,
            ..
        } => match otherwise {
            Some(otherwise) => format!("(if {} {} {})", sx(condition), sx(then), sx(otherwise)),
            None => format!("(if {} {})", sx(condition), sx(then)),
        },
        Expr::When { entries, .. } => format!("(when {})", entries.len()),
        Expr::Return { label, value, .. } => {
            let label = label.as_ref().map(|l| format!("@{l}")).unwrap_or_default();
            match value {
                Some(value) => format!("(return{label} {})", sx(value)),
                None => format!("(return{label})"),
            }
        }
        Expr::Block(block) => format!("[{}]", statements(&block.statements)),
        Expr::Statement(statement) => statement_sx(statement),
        Expr::CallableReference { receiver, name, .. } => match receiver {
            Some(receiver) => format!("({}::{name})", sx(receiver)),
            None => format!("(::{name})"),
        },
        Expr::ClassLiteral { receiver, .. } => format!("({}::class)", sx(receiver)),
        other => format!("<{other:?}>"),
    }
}

fn ty_name(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Named {
            parts, nullable, ..
        } => {
            let name: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
            format!("{}{}", name.join("."), if *nullable { "?" } else { "" })
        }
        TypeRef::Function { .. } => "fn".to_owned(),
    }
}

fn statement_sx(statement: &Statement) -> String {
    match statement {
        Statement::Expression(expr) => sx(expr),
        Statement::Assignment {
            operator,
            target,
            value,
            ..
        } => format!("({operator} {} {})", sx(target), sx(value)),
        Statement::Declaration(Declaration::Property(property)) => format!(
            "(val {} {})",
            property.name,
            property.initializer.as_ref().map(sx).unwrap_or_default()
        ),
        other => format!("<{other:?}>"),
    }
}

fn statements(statements: &[Statement]) -> String {
    statements
        .iter()
        .map(statement_sx)
        .collect::<Vec<_>>()
        .join("; ")
}

/// The statements of `fun f() { <body> }`, rendered.
fn body(source: &str) -> String {
    let file = parse(&format!("fun f() {{\n{source}\n}}")).expect("parses");
    let Declaration::Function(function) = &file.declarations[0] else {
        panic!("a function")
    };
    let Some(FunctionBody::Block(block)) = &function.body else {
        panic!("a block body")
    };
    statements(&block.statements)
}

#[test]
fn precedence_follows_upstream() {
    assert_eq!(body("a + b * c"), "(+ a (* b c))");
    assert_eq!(body("a ?: b ?: c"), "(?: (?: a b) c)");
    assert_eq!(body("x is Foo && y"), "(&& (is x Foo) y)");
    assert_eq!(body("a to b"), "(to a b)");
    assert_eq!(body("1..n - 1"), "(.. 1 (- n 1))");
    assert_eq!(body("x as? T ?: d"), "(?: (as? x T) d)");
    assert_eq!(body("!a.b"), "(! (. a b))");
    assert_eq!(body("-a.b()"), "(- (call (. a b)))");
    assert_eq!(body("x in xs || y !in ys"), "(|| (in x xs) (!in y ys))");
    assert_eq!(body("a == b && c != d"), "(&& (== a b) (!= c d))");
    assert_eq!(body("a = b + 1"), "(= a (+ b 1))");
    assert_eq!(body("a += 1"), "(+= a 1)");
    assert_eq!(body("a?.b?.c()"), "(call (?. (?. a b) c))");
    assert_eq!(body("a!!.b"), "(. (post!! a) b)");
}

#[test]
fn newlines_end_expressions_except_after_allowed_operators() {
    assert_eq!(body("a\n+b"), "a; (+ b)");
    assert_eq!(body("a\n.b()"), "(call (. a b))");
    assert_eq!(body("a\n?.b"), "(?. a b)");
    assert_eq!(body("a\n?: b"), "(?: a b)");
    assert_eq!(body("a\n&& b"), "(&& a b)");
    assert_eq!(body("(a\n+ b)"), "((+ a b))");
    assert_eq!(body("foo(1) { it }"), "(call foo 1 {it})");
    assert_eq!(body("foo\n{ it }"), "foo; {it}");
    assert_eq!(body("return\nx"), "(return); x");
}

#[test]
fn angle_brackets_are_type_arguments_only_when_they_close() {
    assert_eq!(body("listOf<String>()"), "(call listOf <1>)");
    assert_eq!(body("a < b && c > d"), "(&& (< a b) (> c d))");
    assert_eq!(body("i < n"), "(< i n)");
    assert_eq!(body("List<String>::class"), "((call List <1>)::class)");
}

#[test]
fn if_else_and_when_entries() {
    assert_eq!(body("if (a) b\nelse c"), "(if a b c)");
    let file = parse("fun f() = when {\n  x -> if (y) z\n  else -> w\n}").expect("parses");
    let Declaration::Function(function) = &file.declarations[0] else {
        panic!("a function")
    };
    let Some(FunctionBody::Expression(Expr::When { entries, .. })) = &function.body else {
        panic!("a when body")
    };
    assert_eq!(entries.len(), 2);
    assert_eq!(sx(&entries[0].body), "(if y z)");
    assert_eq!(body("when (x) { 1 -> { a: Int -> a } }"), "(when 1)");
}

#[test]
fn lambdas_labels_and_templates() {
    assert_eq!(
        body("xs.map { (a, b) -> a }"),
        "(call (. xs map) {(a b) -> a})"
    );
    assert_eq!(
        body("xs.forEach { return@forEach }"),
        "(call (. xs forEach) {(return@forEach)})"
    );
    assert_eq!(body("\"a${b + 1}c$d\""), "(str \"a\" $(+ b 1) \"c\" $d)");
    assert_eq!(body("\"$this\""), "(str $this)");
    assert_eq!(body("this@Outer.x"), "(. this@Outer x)");
    assert_eq!(body("::foo"), "(::foo)");
    assert_eq!(body("String::length"), "(String::length)");
}

#[test]
fn receivers_of_extensions() {
    let file = parse(
        "fun String?.a() = 1\nfun ((Int) -> Int).b() = 2\nfun <T> List<T>.c() = 3\nval Foo.d get() = 4",
    )
    .expect("parses");
    let mut seen = Vec::new();
    for declaration in &file.declarations {
        match declaration {
            Declaration::Function(function) => seen.push(format!(
                "{} {}",
                function.receiver.as_ref().map(ty_name).unwrap_or_default(),
                function.name.clone().unwrap_or_default()
            )),
            Declaration::Property(property) => {
                seen.push(format!(
                    "{} {} getter={}",
                    property.receiver.as_ref().map(ty_name).unwrap_or_default(),
                    property.name,
                    property.getter.is_some()
                ));
            }
            _ => {}
        }
    }
    assert_eq!(seen, ["String? a", "fn b", "List c", "Foo d getter=true"]);
}

#[test]
fn class_headers_and_bodies() {
    let source = "enum class E(val x: Int) { A(1), B(2);\n  private fun f() = x }\n\
        class D : Map<String, String> by m {\n  val y = 1\n}\n\
        class P\n    internal constructor(val a: Int)\n\
        object O : Base(1) { init { } }";
    let file = parse(source).expect("parses");
    let Declaration::Class(e) = &file.declarations[0] else {
        panic!("a class")
    };
    let e_body = e.body.as_ref().expect("a body");
    assert_eq!(e_body.enum_entries.len(), 2);
    assert_eq!(e_body.members.len(), 1);
    let Declaration::Class(d) = &file.declarations[1] else {
        panic!("a class")
    };
    assert!(d.supertypes[0].delegate.is_some());
    assert_eq!(d.body.as_ref().expect("a body").members.len(), 1);
    let Declaration::Class(p) = &file.declarations[2] else {
        panic!("a class")
    };
    assert!(p.primary_constructor.is_some());
    let Declaration::Class(o) = &file.declarations[3] else {
        panic!("a class")
    };
    assert!(o.supertypes[0].arguments.is_some());
}

#[test]
fn surrogate_escapes() {
    assert_eq!(body("'\\uD800'"), "'55296'");
    assert_eq!(body("\"\\uD83D\\uDE00\""), "(str \"😀\")");
}

/// Every `.kt` file under `dir`, recursively.
fn kotlin_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("readable directory")
        .map(|entry| entry.expect("readable entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            kotlin_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "kt") {
            out.push(path);
        }
    }
}

#[test]
fn every_project_and_fixture_source_parses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let mut files = Vec::new();
    for dir in ["projects", "fixtures", "gradle"] {
        kotlin_files(&root.join(dir), &mut files);
    }
    assert!(files.len() >= 194, "found {} sources", files.len());
    let failures: Vec<String> = files
        .iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(path).expect("readable source");
            parse(&text)
                .err()
                .map(|error| format!("{}: {error}", path.display()))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
