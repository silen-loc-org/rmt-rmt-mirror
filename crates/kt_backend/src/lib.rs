//! The new back end: class files from the checked tree (`kt_front::check`), written through the
//! tree model and writer of `kt_asm`. It replaces `kt_codegen`, which works on the syntax tree, one
//! construct at a time. Only what the fixtures use so far is lowered; anything else is an error.

mod class;
mod code;
mod data;
mod facade;
mod lambda;

use kt_front::check::ModuleCheck;

/// A class file to write, relative to the output directory.
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Compiles the module: one file facade per source file that declares top-level functions.
pub fn compile(
    files: &[kt_front::SourceFile],
    check: &ModuleCheck<'_>,
    module: Option<&str>,
) -> Result<Vec<Output>, String> {
    let facades: Vec<String> = files
        .iter()
        .map(|file| {
            let source_file = std::path::Path::new(&file.path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            facade::facade_name(&file.package(), source_file)
        })
        .collect();
    let nested: Vec<kt_asm::tree::InnerClassNode> = check
        .classes
        .iter()
        .flatten()
        .filter(|class| class.symbol.kind == kt_front::symbols::ClassKind::Companion)
        .map(|class| class::inner_class_entry(&class.symbol.id))
        .collect();
    let mut outputs = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if let Some(errors) = check.errors.get(index).filter(|errors| !errors.is_empty()) {
            let first = &errors[0];
            return Err(format!("{}:{}: {}", file.path, first.line, first.message));
        }
        let source_file = std::path::Path::new(&file.path)
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("{}: file name is not UTF-8", file.path))?
            .to_owned();
        for checked in &check.classes[index] {
            let sealed_subclasses =
                if checked.symbol.modality == kt_front::symbols::Modality::Sealed {
                    subclasses_in_file(checked, &check.classes[index])
                } else {
                    Vec::new()
                };
            let mut class =
                class::class(checked, &source_file, &facades, module, &sealed_subclasses)?;
            referenced_nested(&mut class, &nested);
            outputs.push(Output {
                path: format!("{}.class", class.name),
                bytes: class.to_bytes(),
            });
        }
        let functions = &check.functions[index];
        if functions.is_empty() {
            continue;
        }
        let facade = &facades[index];
        let type_aliases = check.type_aliases[index]
            .iter()
            .map(|(name, ty)| {
                Ok(kt_metadata::TypeAliasSignature {
                    name: name.clone(),
                    class_name: code::metadata_class(ty)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut class = facade::class(
            facade,
            &source_file,
            functions,
            &facades,
            module,
            &type_aliases,
        )?;
        referenced_nested(&mut class, &nested);
        outputs.push(Output {
            path: format!("{facade}.class"),
            bytes: class.to_bytes(),
        });
    }
    Ok(outputs)
}

/// Adds the `InnerClasses` entry of each nested class that the class refers to, in the order of
/// the first reference, as kotlinc does.
fn referenced_nested(class: &mut kt_asm::tree::ClassNode, nested: &[kt_asm::tree::InnerClassNode]) {
    use kt_asm::tree::Insn;
    let mut owners = Vec::new();
    for method in &class.methods {
        let Some(code) = &method.code else {
            continue;
        };
        for insn in &code.insns {
            match insn {
                Insn::Type(_, name) => owners.push(name.clone()),
                Insn::Field(_, owner, _, _) | Insn::Method(_, owner, _, _, _) => {
                    owners.push(owner.clone())
                }
                _ => {}
            }
        }
    }
    for owner in owners {
        let Some(entry) = nested.iter().find(|entry| entry.name == owner) else {
            continue;
        };
        if !class.inner_classes.iter().any(|known| known.name == owner) {
            class.inner_classes.push(entry.clone());
        }
    }
}

/// The classes of the file that extend `checked`, in declaration order: a sealed class's subclasses.
fn subclasses_in_file(
    checked: &kt_front::check::CheckedClass<'_>,
    classes: &[kt_front::check::CheckedClass<'_>],
) -> Vec<String> {
    let name = checked.symbol.id.internal_name();
    classes
        .iter()
        .filter(|class| {
            class.symbol.supertypes.iter().any(|ty| {
                matches!(ty, kt_front::types::Type::Class { id, .. } if id.internal_name() == name)
            })
        })
        .map(|class| class.symbol.id.internal_name())
        .collect()
}
