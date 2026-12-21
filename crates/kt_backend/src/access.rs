//! The synthetic members that a class holds for another class's use of one of its private members,
//! as kotlinc's `SyntheticAccessorLowering` writes them: `access$name` for a private method,
//! `access$getX$p` for a private field, and a public constructor with a `DefaultConstructorMarker`
//! for a private constructor. A class that uses the member requests it from the owner, and the owner
//! gets the members after its own, in the order of the requests.

use kt_asm::opcodes as op;
use kt_asm::tree::{ClassNode, Insn, LocalVariableNode, MethodNode};

use crate::code::{Code, getter_name};

const MARKER: &str = "Lkotlin/jvm/internal/DefaultConstructorMarker;";
const STATIC_ACCESS: i32 = op::ACC_PUBLIC | op::ACC_STATIC | op::ACC_FINAL | op::ACC_SYNTHETIC;

/// A member that an owner class holds for another class: the private member it reaches.
#[derive(Clone, Debug, PartialEq)]
pub enum Synthetic {
    /// The private method `name` with `descriptor` and its parameter names (`$receiver` first for an
    /// extension), without the dispatch receiver.
    Call {
        name: String,
        descriptor: String,
        names: Vec<String>,
    },
    /// A private top-level function on a file facade (`StyleKt.access$pseudo`).
    StaticCall {
        name: String,
        descriptor: String,
        names: Vec<String>,
    },
    /// The private field `field` of type `descriptor`.
    Field { field: String, descriptor: String },
    /// The private field `field` of type `descriptor`, written by the static setter `access$setX$p`
    /// (`(LOuter;D)V`), as an inner class's `calls++` writes it (row 15u35l).
    FieldSet { field: String, descriptor: String },
    /// A private top-level property's static field on its file facade (`access$getRFC822$p`).
    StaticField { field: String, descriptor: String },
    /// A private top-level property's static setter on its file facade (`access$setHidden$p`), with
    /// the parameter named `<set-?>` as kotlinc names it (fixture `lateinit15r19q_d`).
    StaticFieldSet { field: String, descriptor: String },
    /// A private companion property's static field on its outer class (`access$getSeparator$cp`).
    CompanionField { field: String, descriptor: String },
    /// A private companion `var`'s static field, written by the outer class's static setter
    /// `access$setCount$cp` (`(I)V`), as the companion's `count++` writes it.
    CompanionFieldSet { field: String, descriptor: String },
    /// The private constructor with `descriptor`, and the names of its parameters.
    Constructor {
        descriptor: String,
        names: Vec<String>,
    },
    /// The place of a companion's marker constructor (`Companion(DefaultConstructorMarker)`), which
    /// the companion has already: the outer class's static initializer asks for it when it makes the
    /// companion, and the accessors asked for later follow it.
    CompanionMarker,
}

/// The name of the static accessor of a private method: `access$name`.
pub fn call_accessor(name: &str) -> String {
    format!("access${name}")
}

/// The name of the static accessor of a private field: `access$getX$p`.
pub fn field_accessor(field: &str) -> String {
    format!("access${}$p", getter_name(field))
}

/// The name of the static setter accessor of a private top-level field: `access$setX$p`.
pub fn field_setter_accessor(field: &str) -> String {
    format!("access${}$p", crate::code::setter_name(field))
}

/// The name of the static accessor of a private companion field: `access$getX$cp`.
pub fn companion_field_accessor(field: &str) -> String {
    format!("access${}$cp", getter_name(field))
}

/// The name of the static setter accessor of a private companion field: `access$setX$cp`.
pub fn companion_field_setter_accessor(field: &str) -> String {
    format!("access${}$cp", crate::code::setter_name(field))
}

/// The descriptor of the constructor that takes the `DefaultConstructorMarker` after its parameters.
pub fn marked_constructor(descriptor: &str) -> String {
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    format!("{}{MARKER})V", &descriptor[..close])
}

/// The parameter descriptors and the result of a method descriptor.
pub(crate) fn split(descriptor: &str) -> (Vec<String>, String) {
    let close = descriptor
        .rfind(')')
        .expect("a descriptor has a closing parenthesis");
    let mut params = Vec::new();
    let mut rest = &descriptor[1..close];
    while !rest.is_empty() {
        let length = parameter_length(rest);
        params.push(rest[..length].to_owned());
        rest = &rest[length..];
    }
    (params, descriptor[close + 1..].to_owned())
}

/// The length of the first type descriptor of `text`.
fn parameter_length(text: &str) -> usize {
    match text.as_bytes()[0] {
        b'[' => 1 + parameter_length(&text[1..]),
        b'L' => {
            text.find(';')
                .expect("a class descriptor ends with a semicolon")
                + 1
        }
        _ => 1,
    }
}

fn width(descriptor: &str) -> u16 {
    if descriptor == "J" || descriptor == "D" {
        2
    } else {
        1
    }
}

/// Loads the receiver (slot 0) and the parameters of `params` after it, for a call.
fn load_arguments(code: &mut Code<'_>, receiver: &str, params: &[String]) {
    code.load(receiver, 0);
    let mut slot = 1;
    for param in params {
        code.load(param, slot);
        slot += width(param);
    }
}

/// The member of `owner` that a request asks for. Its line is the owner's declaration line, which
/// kotlinc gives the call; the receiver is named `$this` in the table.
pub fn member(owner: &str, synthetic: &Synthetic, line: u32) -> MethodNode {
    let receiver = format!("L{owner};");
    let mut code = Code::default();
    let start = code.new_label();
    code.mark(start);
    let mut call_param_locals: Vec<(String, String)> = Vec::new();
    let (name, access, descriptor, this_name) = match synthetic {
        Synthetic::CompanionMarker => {
            // Not reached from user input: the companion marker is made from the module's own accessor list, never from a request.
            unreachable!("a companion's marker constructor is not made from a request")
        }
        Synthetic::Call {
            name,
            descriptor,
            names,
        } => {
            let (params, result) = split(descriptor);
            for (param_name, param_desc) in names.iter().zip(&params) {
                call_param_locals.push((param_name.clone(), param_desc.clone()));
            }
            load_arguments(&mut code, &receiver, &params);
            code.line(line);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                owner.to_owned(),
                name.clone(),
                descriptor.clone(),
                false,
            ));
            code.return_value(&result);
            (
                call_accessor(name),
                STATIC_ACCESS,
                format!("({receiver}{}", &descriptor[1..]),
                "$this",
            )
        }
        Synthetic::StaticCall {
            name,
            descriptor,
            names,
        } => {
            let (params, result) = split(descriptor);
            let mut slot = 0u16;
            for param in &params {
                code.load(param, slot);
                slot += width(param);
            }
            code.line(line);
            code.insn(Insn::Method(
                op::INVOKESTATIC,
                owner.to_owned(),
                name.clone(),
                descriptor.clone(),
                false,
            ));
            code.return_value(&result);
            let end = code.new_label();
            code.mark(end);
            let mut body = code.finish(end);
            let mut slot = 0u16;
            for (param_name, param_desc) in names.iter().zip(&params) {
                body.locals.push(LocalVariableNode {
                    name: param_name.clone(),
                    descriptor: param_desc.clone(),
                    signature: None,
                    start,
                    end,
                    index: i32::from(slot),
                });
                slot += width(param_desc);
            }
            return MethodNode {
                access: STATIC_ACCESS,
                name: call_accessor(name),
                descriptor: descriptor.clone(),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(body),
            };
        }
        Synthetic::CompanionFieldSet { field, descriptor } => {
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:SyntheticAccessorLowering
            code.line(line);
            code.load(descriptor, 0);
            code.insn(Insn::Field(
                op::PUTSTATIC,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.op(op::RETURN);
            let end = code.new_label();
            code.mark(end);
            let mut body = code.finish(end);
            body.locals.push(LocalVariableNode {
                name: "<set-?>".to_owned(),
                descriptor: descriptor.clone(),
                signature: None,
                start,
                end,
                index: 0,
            });
            return MethodNode {
                access: STATIC_ACCESS,
                name: companion_field_setter_accessor(field),
                descriptor: format!("({descriptor})V"),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(body),
            };
        }
        Synthetic::CompanionField { field, descriptor } => {
            code.line(line);
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.return_value(descriptor);
            let end = code.new_label();
            code.mark(end);
            return MethodNode {
                access: STATIC_ACCESS,
                name: companion_field_accessor(field),
                descriptor: format!("(){descriptor}"),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(code.finish(end)),
            };
        }
        Synthetic::StaticField { field, descriptor } => {
            code.line(line);
            code.insn(Insn::Field(
                op::GETSTATIC,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.return_value(descriptor);
            let end = code.new_label();
            code.mark(end);
            return MethodNode {
                access: STATIC_ACCESS,
                name: field_accessor(field),
                descriptor: format!("(){descriptor}"),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(code.finish(end)),
            };
        }
        Synthetic::StaticFieldSet { field, descriptor } => {
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:SyntheticAccessorLowering
            code.line(line);
            code.load(descriptor, 0);
            code.insn(Insn::Field(
                op::PUTSTATIC,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.op(op::RETURN);
            let end = code.new_label();
            code.mark(end);
            let mut body = code.finish(end);
            body.locals.push(LocalVariableNode {
                name: "<set-?>".to_owned(),
                descriptor: descriptor.clone(),
                signature: None,
                start,
                end,
                index: 0,
            });
            return MethodNode {
                access: STATIC_ACCESS,
                name: field_setter_accessor(field),
                descriptor: format!("({descriptor})V"),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(body),
            };
        }
        Synthetic::FieldSet { field, descriptor } => {
            // Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:SyntheticAccessorLowering
            // (derived from kotlinc output: `access$setCalls$p(Outer, int)` is `aload_0; iload_1; putfield`, with
            // the parameter named `<set-?>`).
            code.line(line);
            code.load(&receiver, 0);
            code.load(descriptor, 1);
            code.insn(Insn::Field(
                op::PUTFIELD,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.op(op::RETURN);
            call_param_locals.push(("<set-?>".to_owned(), descriptor.clone()));
            (
                field_setter_accessor(field),
                STATIC_ACCESS,
                format!("({receiver}{descriptor})V"),
                "$this",
            )
        }
        Synthetic::Field { field, descriptor } => {
            code.line(line);
            code.load(&receiver, 0);
            code.insn(Insn::Field(
                op::GETFIELD,
                owner.to_owned(),
                field.clone(),
                descriptor.clone(),
            ));
            code.return_value(descriptor);
            (
                field_accessor(field),
                STATIC_ACCESS,
                format!("({receiver}){descriptor}"),
                "$this",
            )
        }
        Synthetic::Constructor { descriptor, names } => {
            let (params, _) = split(descriptor);
            load_arguments(&mut code, &receiver, &params);
            code.insn(Insn::Method(
                op::INVOKESPECIAL,
                owner.to_owned(),
                "<init>".to_owned(),
                descriptor.clone(),
                false,
            ));
            code.return_value("V");
            let end = code.new_label();
            code.mark(end);
            let mut body = code.finish(end);
            body.locals.push(LocalVariableNode {
                name: "this".to_owned(),
                descriptor: receiver,
                signature: None,
                start,
                end,
                index: 0,
            });
            let mut slot = 1;
            for (name, param) in names.iter().zip(&params) {
                body.locals.push(LocalVariableNode {
                    name: name.clone(),
                    descriptor: param.clone(),
                    signature: None,
                    start,
                    end,
                    index: i32::from(slot),
                });
                slot += width(param);
            }
            body.locals.push(LocalVariableNode {
                name: "$constructor_marker".to_owned(),
                descriptor: MARKER.to_owned(),
                signature: None,
                start,
                end,
                index: i32::from(slot),
            });
            return MethodNode {
                access: op::ACC_PUBLIC | op::ACC_SYNTHETIC,
                name: "<init>".to_owned(),
                descriptor: marked_constructor(descriptor),
                signature: None,
                exceptions: Vec::new(),
                visible_annotations: Vec::new(),
                invisible_annotations: Vec::new(),
                visible_parameter_annotations: Vec::new(),
                annotable_parameters: None,
                invisible_parameter_annotations: Vec::new(),
                code: Some(body),
            };
        }
    };
    let end = code.new_label();
    code.mark(end);
    let mut body = code.finish(end);
    body.locals.push(LocalVariableNode {
        name: this_name.to_owned(),
        descriptor: receiver,
        signature: None,
        start,
        end,
        index: 0,
    });
    let mut slot = 1;
    for (param_name, param_desc) in call_param_locals {
        body.locals.push(LocalVariableNode {
            name: param_name,
            descriptor: param_desc.clone(),
            signature: None,
            start,
            end,
            index: slot,
        });
        slot += i32::from(width(&param_desc));
    }
    MethodNode {
        access,
        name,
        descriptor,
        signature: None,
        exceptions: Vec::new(),
        visible_annotations: Vec::new(),
        invisible_annotations: Vec::new(),
        visible_parameter_annotations: Vec::new(),
        annotable_parameters: None,
        invisible_parameter_annotations: Vec::new(),
        code: Some(body),
    }
}

/// Adds the members that other classes use to `class`, after its own members and before its static
/// initializer. A marker constructor that the class has comes last, as kotlinc writes it.
///
/// The marker constructor of a companion is where the outer class asked for it
/// (`Synthetic::CompanionMarker`): kotlinc creates the accessors in the order it meets their uses,
/// and the outer class makes its companion at the start of its static initializer.
// Kotlin: compiler/ir/backend.jvm/lower/src/org/jetbrains/kotlin/backend/jvm/lower/SyntheticAccessorLowering.kt:lower
pub fn add_members(class: &mut ClassNode, members: &[Synthetic], line: u32) {
    let owner = class.name.clone();
    let mut at = class
        .methods
        .iter()
        .position(|method| method.name == "<clinit>")
        .unwrap_or(class.methods.len());
    let mut marker = None;
    if at > 0
        && class.methods[at - 1].name == "<init>"
        && class.methods[at - 1].descriptor == format!("({MARKER})V")
    {
        at -= 1;
        if members.contains(&Synthetic::CompanionMarker) {
            marker = Some(class.methods.remove(at));
        }
    } else if at > 0
        && class.methods[at - 1].name == "<init>"
        && class.super_name.as_deref() == Some("java/lang/Enum")
        && class.methods[at - 1]
            .descriptor
            .ends_with("Lkotlin/jvm/internal/DefaultConstructorMarker;)V")
    {
        // An enum's marker constructor (of its entries' bodies) is the class's last method, after the accessors of
        // other classes (derived from kotlinc output, sweep program `h246p` of row 15h246e: `access$getBySymbol$cp`
        // comes before `Op(String, int, String, int, DefaultConstructorMarker)`).
        at -= 1;
        marker = Some(class.methods.remove(at));
    }
    for synthetic in members {
        if *synthetic == Synthetic::CompanionMarker {
            if let Some(method) = marker.take() {
                class.methods.insert(at, method);
                at += 1;
            }
            continue;
        }
        class.methods.insert(at, member(&owner, synthetic, line));
        at += 1;
    }
    if let Some(method) = marker {
        class.methods.insert(at, method);
    }
}
