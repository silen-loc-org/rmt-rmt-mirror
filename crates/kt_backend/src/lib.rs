//! The new back end: class files from the checked tree (`kt_front::check`), written through the
//! tree model and writer of `kt_asm`. It replaces `kt_codegen`, which works on the syntax tree, one
//! construct at a time. Only what the fixtures use so far is lowered; anything else is an error.

mod class;
mod code;
mod data;
mod facade;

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
            let class = class::class(checked, &source_file, &facades, module, &sealed_subclasses)?;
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
        let class = facade::class(facade, &source_file, functions, &facades, module)?;
        outputs.push(Output {
            path: format!("{facade}.class"),
            bytes: class.to_bytes(),
        });
    }
    Ok(outputs)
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
