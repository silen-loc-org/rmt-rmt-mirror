//! The new back end: class files from the checked tree (`kt_front::check`), written through the
//! tree model and writer of `kt_asm`. It is the only back end: it replaced the subset pipeline of
//! the syntax tree (step 15g4c).

mod access;
mod box_null_tests;
mod class;
mod code;
mod constant_condition;
mod data;
mod enum_when;
mod facade;
mod inline;
mod lambda;
mod library;
mod mangle;
mod module;
mod redundant_cast;
mod reference;
mod suspend;
mod tailrec;
mod value;

use kt_front::check::ModuleCheck;

/// A class file to write, relative to the output directory.
pub struct Output {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Compiles the module: one file facade per source file that declares top-level functions.
pub fn compile<'a>(
    files: &[kt_front::SourceFile],
    check: &ModuleCheck<'a>,
    module: Option<&str>,
    classpath: &'a kt_front::Classpath,
) -> Result<Vec<Output>, String> {
    // Files are lowered in order, but kotlinc compiles an inline function of a later file on demand
    // when a call needs its bytecode, and regenerates the classes of its lambdas at the call
    // (`ZipkinTraces$special$$inlined$composite$1` from `LensSpecKt$composite$2`). A call that
    // asked for such a class before its owner was lowered makes the module compile again, starting
    // with the classes the first pass recorded.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/IrSourceCompilerForInline.kt:compileInlineFunction
    code::reset_inplace_state();
    let (mut outputs, mut rerun) = compile_pass(files, check, module, classpath, None)?;
    // A method with a `print` of a local and an inline call kept in place stores that call's arguments: kotlinc's
    // in-place pass rejects the whole method (`code::note_orphan_print`). The module is lowered again with those methods blocked.
    let conflicts = code::inplace_conflicts();
    if !conflicts.is_empty() {
        code::block_inplace(conflicts);
        (outputs, rerun) = compile_pass(files, check, module, classpath, rerun)?;
    }
    match rerun {
        Some(records) => {
            compile_pass(files, check, module, classpath, Some(records)).map(|(outputs, _)| outputs)
        }
        None => Ok(outputs),
    }
}

/// A multifile facade being built: its internal name, the index of its first file, its parts'
/// internal names, the stubs and the `const val` fields moved from the parts.
type MultifileFacade = (
    String,
    usize,
    Vec<String>,
    Vec<kt_asm::tree::MethodNode>,
    Vec<kt_asm::tree::FieldNode>,
);

/// One lowering of the module, from the inline records of a first pass when there is one; the
/// records to compile again with when a call needed a class of a file lowered after it.
fn compile_pass<'a>(
    files: &[kt_front::SourceFile],
    check: &ModuleCheck<'a>,
    module: Option<&str>,
    classpath: &'a kt_front::Classpath,
    seed: Option<module::InlineRecords>,
) -> Result<(Vec<Output>, Option<module::InlineRecords>), String> {
    // `@JvmPackageName` and `@JvmSynthetic` are not written yet (row 15r43b).
    for file in files {
        for annotation in &file.file.annotations {
            if let Some(name @ ("JvmPackageName" | "JvmSynthetic")) = annotation.simple_name() {
                return Err(format!("{}: @file:{name} is not supported", file.path));
            }
        }
    }
    // A multifile file's class is a part, `Name__PartKt`; its facade `Name` gets the stubs.
    let facades: Vec<String> = files
        .iter()
        .map(|file| {
            if file.is_multifile() {
                facade::facade_name(&file.package(), &file.multifile_part_simple_name())
            } else {
                facade::facade_name(&file.package(), &file.facade_simple_name())
            }
        })
        .collect();
    // The part of each multifile class, by its internal name: its facade and its file's index.
    let multifile_parts: std::collections::HashMap<String, (String, usize)> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| file.is_multifile())
        .map(|(index, file)| {
            (
                facades[index].clone(),
                (
                    facade::facade_name(&file.package(), &file.facade_simple_name()),
                    index,
                ),
            )
        })
        .collect();
    let lines: Vec<u32> = files.iter().map(|file| file.lines).collect();
    let names: Vec<String> = files
        .iter()
        .map(|file| {
            std::path::Path::new(&file.path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    code::set_module_suffix(module.unwrap_or("main").replace('-', "_"));
    code::set_multifile_parts(
        files
            .iter()
            .enumerate()
            .filter(|(_, file)| file.is_multifile())
            .map(|(index, file)| (index, file.multifile_part_simple_name()))
            .collect(),
        files
            .iter()
            .filter(|file| file.is_multifile())
            .map(|file| facade::facade_name(&file.package(), &file.multifile_part_simple_name()))
            .collect(),
    );
    let shared = module::Module::new(facades, &names, &lines, check, classpath, module);
    let seeded = seed.is_some();
    if let Some(records) = seed {
        shared.seed_inline(records);
    }
    let nested: Vec<kt_asm::tree::InnerClassNode> = check
        .classes
        .iter()
        .flatten()
        .filter(|class| {
            class.symbol.kind == kt_front::symbols::ClassKind::Companion
                || (class.symbol.visibility != kt_front::symbols::Visibility::Local
                    && class.symbol.id.relative.contains('.'))
        })
        .map(|class| class::nested_entry(&class.symbol))
        .chain(
            check
                .classes
                .iter()
                .flatten()
                .filter(|class| class.symbol.visibility == kt_front::symbols::Visibility::Local)
                .map(|class| match class::enum_entry_of_symbol(&class.symbol) {
                    // An enum entry's subclass is a nested `static final` class of the enum, named by the entry.
                    Some((owner, entry)) => kt_asm::tree::InnerClassNode {
                        name: class.symbol.id.internal_name(),
                        outer: Some(owner),
                        inner: Some(entry),
                        access: kt_asm::opcodes::ACC_STATIC | kt_asm::opcodes::ACC_FINAL,
                    },
                    // A local class of a function is listed with its simple name and no outer class
                    // (derived from kotlinc output, probe `lc1`).
                    None if check
                        .local_classes
                        .contains(&class.symbol.id.internal_name()) =>
                    {
                        kt_asm::tree::InnerClassNode {
                            name: class.symbol.id.internal_name(),
                            outer: None,
                            inner: Some(class.symbol.id.short_name().to_owned()),
                            access: local_class_access(class.symbol.modality),
                        }
                    }
                    None => kt_asm::tree::InnerClassNode {
                        name: class.symbol.id.internal_name(),
                        outer: None,
                        inner: None,
                        access: kt_asm::opcodes::ACC_PUBLIC
                            | kt_asm::opcodes::ACC_STATIC
                            | kt_asm::opcodes::ACC_FINAL,
                    },
                }),
        )
        .collect();
    let mut outputs = Vec::new();
    let mut pending = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if let Some(errors) = check.errors.get(index).filter(|errors| !errors.is_empty()) {
            let first = &errors[0];
            return Err(format!("{}:{}: {}", file.path, first.line, first.message));
        }
        facade::register_file_local_functions(
            &check.functions[index],
            &check.classes[index],
            &shared,
        );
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
            let companion = checked.symbol.companion.as_ref().and_then(|id| {
                check.classes[index]
                    .iter()
                    .find(|class| class.symbol.id.internal_name() == id.internal_name())
            });
            let stash = shared.begin_body(index);
            let lowered = class::class(
                checked,
                companion,
                &source_file,
                &shared,
                module,
                &sealed_subclasses,
            )
            .map_err(|error| format!("{}: {error}", checked.symbol.id.internal_name()));
            let mut lowered = lowered;
            if let Ok(class) = &mut lowered {
                shared.finalize_lambda_lines(index, class);
            }
            // An object's or an interface companion's `Delegates` copy in its static initializer leaves its inlined
            // lines out of the map, as the file facade's does (`InlineRange::copy`; probes `c1`, `c3b`, `ifacecompdeleg15r44a1a2c6`,
            // and `ph`: the object's map keeps its local `Delegates` expansions only).
            let smap = lowered.as_ref().ok().and_then(|class| {
                source_map(&shared, index, &class.name, &source_file, file.lines)
            });
            shared.end_body(index, stash);
            let mut class = lowered?;
            // The subclass of an enum entry with a body has the entry's constructor (`Op$PLUS(String, int)`).
            if let Some(enum_name) = class::enum_entry_super(checked, &shared) {
                // An entry body with property initializers or `init` blocks has its own `<init>`, which takes the name and
                // the ordinal and calls the enum's constructor with them (`class::anonymous_constructor`; derived from
                // kotlinc output, probe `en1`). Other bodies get the constructor `enum_entry_constructor` writes.
                if !checked.init_blocks.is_empty()
                    || checked
                        .property_initializers
                        .iter()
                        .any(|p| p.initializer.is_some())
                {
                    // A public property with an initializer in an entry body writes other metadata bytes than kotlinc's
                    // (`X\u0086D` against `X\u0080@` in `d1`, probe `v2`): refused until measured (row 15u14b15d1).
                    if checked.property_initializers.iter().any(|p| {
                        p.initializer.is_some()
                            && p.symbol.visibility != kt_front::symbols::Visibility::Private
                    }) {
                        return Err(format!(
                            "{}: a public property with an initializer in an enum entry body is not lowered yet (row 15u14b15d1)",
                            checked.symbol.id.internal_name()
                        ));
                    }
                    if !check.classes[index].iter().any(|enum_class| {
                        enum_class.symbol.id.internal_name() == enum_name
                            && enum_class
                                .symbol
                                .constructors
                                .iter()
                                .all(|c| c.params.is_empty())
                    }) {
                        return Err(format!(
                            "{}: an enum entry body with initializers of an enum with constructor parameters is not lowered yet (row 15u35d)",
                            checked.symbol.id.internal_name()
                        ));
                    }
                    class::enum_entry_body_constructor(&mut class);
                } else {
                    let entry_name = checked
                        .symbol
                        .id
                        .internal_name()
                        .strip_prefix(&format!("{enum_name}$"))
                        .unwrap_or_default()
                        .to_owned();
                    let enum_checked = check.classes[index]
                        .iter()
                        .find(|enum_class| enum_class.symbol.id.internal_name() == enum_name)
                        .ok_or_else(|| {
                            format!(
                                "{}: enum {enum_name} is not checked",
                                checked.symbol.id.internal_name()
                            )
                        })?;
                    class::enum_entry_constructor(
                        &mut class,
                        enum_checked,
                        &entry_name,
                        checked.line,
                        &shared,
                    )?;
                }
            }
            shared.add_enum_mappings(&class.name);
            attach_source_map(&mut class, smap);
            if let Some((owner, method)) = &class.outer {
                let kotlin_method = checked
                    .enclosing
                    .as_ref()
                    .map(|enclosing| enclosing.name.clone())
                    .or_else(|| method.as_ref().map(|(m, _)| m.clone()));
                shared.record_outer(class.name.clone(), owner.clone(), kotlin_method);
            }
            if let Some(enclosing) = &checked.enclosing {
                shared.record_enclosing_function(class.name.clone(), enclosing);
            }
            shared.record_creation(&class.name);
            for entry in &mut class.inner_classes {
                if let Some(full) = nested.iter().find(|full| full.name == entry.name) {
                    *entry = full.clone();
                }
            }
            // Collect declared nested classes, referenced nested/synthetic classes, and outer
            // chains; `sort_inner_classes` orders them in kotlinc's final order before serialization.
            let declared: Vec<_> = checked
                .symbol
                .nested
                .iter()
                .filter_map(|simple| {
                    let name = format!("{}${simple}", class.name);
                    nested.iter().find(|entry| entry.name == name).cloned()
                })
                .collect();
            class
                .inner_classes
                .retain(|known| !declared.iter().any(|entry| entry.name == known.name));
            referenced_nested(
                &mut class,
                &nested,
                &shared.synthetic_entries(),
                &shared,
                Scan::Initializer,
            );
            class.inner_classes.extend(declared);
            referenced_nested(
                &mut class,
                &nested,
                &shared.synthetic_entries(),
                &shared,
                Scan::Rest,
            );
            enclosing_classes_first(&mut class, &nested);
            outer_classes_first(&mut class, &nested);
            outputs.push(Output {
                path: format!("{}.class", class.name),
                bytes: Vec::new(),
            });
            pending.push((outputs.len() - 1, class));
            let impls_stash = shared.begin_body(index);
            let impls_result = class::default_impls(checked, &source_file, &shared);
            let impls_smap = impls_result
                .as_ref()
                .ok()
                .and_then(|opt| opt.as_ref())
                .and_then(|impls| {
                    source_map(&shared, index, &impls.name, &source_file, file.lines)
                });
            shared.end_body(index, impls_stash);
            if let Some(mut impls) = impls_result? {
                attach_source_map(&mut impls, impls_smap);
                referenced_nested(
                    &mut impls,
                    &nested,
                    &shared.synthetic_entries(),
                    &shared,
                    Scan::Rest,
                );
                outer_classes_first(&mut impls, &nested);
                sort_inner_classes(&mut impls, &shared);
                outputs.push(Output {
                    path: format!("{}.class", impls.name),
                    bytes: impls.to_bytes()?,
                });
            }
        }
        push_synthetic(&shared, &mut outputs, &source_file, &nested)?;
        push_inlined(&shared, &mut outputs, &nested)?;
        let functions = &check.functions[index];
        let properties = &check.properties[index];
        if functions.is_empty() && properties.is_empty() && check.type_aliases[index].is_empty() {
            continue;
        }
        let facade = shared[index].clone();
        let mut type_aliases = Vec::new();
        let mut alias_deprecations = Vec::new();
        for entry in &check.type_aliases[index] {
            let (name, ty, line) = (&entry.name, &entry.expanded, &entry.line);
            let deprecation = entry.deprecated.clone()?.map(facade::deprecation_of);
            let params: Vec<(kt_front::types::TypeParamId, String)> = entry.params.clone();
            type_aliases.push(kt_metadata::TypeAliasSignature {
                name: name.clone(),
                class_name: code::metadata_class(ty)?,
                nullable: code::is_marked_nullable(ty),
                extension: ty.is_extension_function(),
                underlying_alias: code::type_alias_ref(&[], &params, ty)?,
                declared: *line,
                annotations: deprecation
                    .iter()
                    .map(|deprecation| deprecation.meta.clone())
                    .collect(),
                type_parameters: params.iter().map(|(_, name)| name.clone()).collect(),
                arguments: code::type_argument_refs(&[], &params, ty)?,
                visibility: match entry.visibility {
                    kt_front::symbols::Visibility::Internal => 0,
                    kt_front::symbols::Visibility::Private => 1,
                    _ => 3,
                },
            });
            if let Some(deprecation) = deprecation {
                alias_deprecations.push((name.clone(), deprecation));
            }
        }
        let mut class = facade::class(
            &facade,
            &source_file,
            functions,
            properties,
            &shared,
            module,
            &type_aliases,
            &alias_deprecations,
            &check.local_delegates[index],
        )?;
        // `@file:JvmName` is kept on the facade (BINARY retention), before `kotlin.Metadata`.
        // Derived from kotlinc output (`@file:JvmName("Solo")`: `RuntimeInvisibleAnnotations`
        // with `kotlin.jvm.JvmName(name="Solo")`, its pool entries after the methods').
        if files[index].is_multifile() {
            facade::multifile_part(
                &mut class,
                &facade::facade_name(&file.package(), &file.facade_simple_name()),
            );
        } else if let Some(name) = files[index].jvm_name() {
            class.invisible_annotations.insert(
                0,
                kt_asm::tree::AnnotationNode {
                    descriptor: "Lkotlin/jvm/JvmName;".to_owned(),
                    values: vec![(
                        "name".to_owned(),
                        kt_asm::annotation::AnnotationValue::String(name),
                    )],
                },
            );
        }
        shared.add_enum_mappings(&facade);
        referenced_nested(
            &mut class,
            &nested,
            &shared.synthetic_entries(),
            &shared,
            Scan::Initializer,
        );
        referenced_nested(
            &mut class,
            &nested,
            &shared.synthetic_entries(),
            &shared,
            Scan::Rest,
        );
        shared.finalize_lambda_lines(index, &mut class);
        // A file facade's `Delegates` copy in its static initializer leaves no ranges in the map (probe `d1`, as for
        // an object, probe `c1`): `source_map` drops them (`InlineRange::copy`).
        let smap = source_map(&shared, index, &facade, &source_file, file.lines);
        attach_source_map(&mut class, smap);
        outputs.push(Output {
            path: format!("{facade}.class"),
            bytes: Vec::new(),
        });
        pending.push((outputs.len() - 1, class));
        push_synthetic(&shared, &mut outputs, &source_file, &nested)?;
        push_inlined(&shared, &mut outputs, &nested)?;
    }
    // The members that other classes use of a class's private members are added once every class
    // of the module is lowered, so that all the requests are known.
    // An object made by a property initializer of an anonymous object names that object's
    // constructor, known now that every class is lowered.
    let constructors: std::collections::HashMap<String, String> = pending
        .iter()
        .filter_map(|(_, class)| {
            let init = class
                .methods
                .iter()
                .find(|method| method.name == "<init>")?;
            Some((class.name.clone(), init.descriptor.clone()))
        })
        .collect();
    // The facade of each multifile class, with the stubs of its parts, in the order of the parts.
    let mut multifile_facades: Vec<MultifileFacade> = Vec::new();
    // The facade of each part, by the part's internal name: calls to a part's public functions go to
    // the facade, from every class.
    let part_facades: std::collections::HashMap<String, String> = multifile_parts
        .iter()
        .map(|(part, (facade, _))| (part.clone(), facade.clone()))
        .collect();
    for (index, mut class) in pending {
        facade::multifile_calls_to_facade(&mut class, &part_facades);
        if let Some((facade, file_index)) = multifile_parts.get(&class.name) {
            let stubs = facade::multifile_stubs(&class);
            // A `const val` of a part is a field of the facade, not of the part
            // (`GenerateMultifileFacades.kt:moveFieldsOfConstProperties`).
            let (constants, fields): (Vec<_>, Vec<_>) = std::mem::take(&mut class.fields)
                .into_iter()
                .partition(|field| field.constant.is_some());
            class.fields = fields;
            match multifile_facades
                .iter_mut()
                .find(|entry| entry.0 == *facade)
            {
                Some(entry) => {
                    entry.2.push(class.name.clone());
                    entry.3.extend(stubs);
                    entry.4.extend(constants);
                }
                None => multifile_facades.push((
                    facade.clone(),
                    *file_index,
                    vec![class.name.clone()],
                    stubs,
                    constants,
                )),
            }
        }
        if let Some((owner, Some((_, descriptor)))) = &mut class.outer
            && descriptor.is_empty()
            && let Some(init) = constructors.get(owner.as_str())
        {
            descriptor.clone_from(init);
        }
        let members = shared.members_of(&class.name);
        if !members.is_empty() {
            let line = shared.class_line(&class.name);
            access::add_members(&mut class, &members, line);
        }
        sort_inner_classes(&mut class, &shared);
        outputs[index].bytes = class.to_bytes()?;
    }
    for (facade_name, file_index, mut parts, methods, fields) in multifile_facades {
        parts.sort();
        // kotlinc writes the facade's `SourceFile` only for one part file; with several it has none.
        let source_file = (parts.len() == 1).then(|| names[file_index].as_str());
        let class = facade::multifile_facade(&facade_name, source_file, &parts, methods, fields);
        outputs.push(Output {
            path: format!("{facade_name}.class"),
            bytes: class.to_bytes()?,
        });
    }
    let mut parts: Vec<(String, Vec<kt_metadata::ModulePart>)> = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if check.functions[index].is_empty()
            && check.properties[index].is_empty()
            && check.type_aliases[index].is_empty()
        {
            continue;
        }
        let package = file.package();
        let short = shared[index]
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let member = kt_metadata::ModulePart {
            short_name: short,
            facade: file.is_multifile().then(|| file.facade_simple_name()),
        };
        match parts.iter_mut().find(|(name, _)| *name == package) {
            Some((_, members)) => members.push(member),
            None => parts.push((package, vec![member])),
        }
    }
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    outputs.push(Output {
        path: format!("META-INF/{}.kotlin_module", module.unwrap_or("main")),
        bytes: kt_metadata::serialize_module(&parts),
    });
    let rerun = if seeded {
        None
    } else {
        shared.inline_records_for_rerun()
    };
    if let Some(reason) = shared.take_classpath_error() {
        return Err(reason);
    }
    Ok((outputs, rerun))
}

/// Attaches a `SourceDebugExtension` attribute and its matching invisible annotation to a class.
fn attach_source_map(class: &mut kt_asm::tree::ClassNode, smap: Option<String>) {
    if let Some(text) = smap {
        class.source_debug = Some(text.clone());
        class
            .invisible_annotations
            .push(kt_asm::tree::AnnotationNode {
                descriptor: "Lkotlin/jvm/internal/SourceDebugExtension;".to_owned(),
                values: vec![(
                    "value".to_owned(),
                    kt_asm::annotation::AnnotationValue::Array(vec![
                        kt_asm::annotation::AnnotationValue::String(text),
                    ]),
                )],
            });
    }
}

/// The source map of a file's inlined code, which `SourceDebugExtension` holds: the lines of each
/// inline function body (`Kotlin` stratum) and the call lines that they are inlined at
/// (`KotlinDebug`), with the virtual lines that they map to. None when nothing is inlined.
/// The expansions of a static copy of a `Delegates` property (`InlineRange::copy`: a file facade's, an object's,
/// an interface companion's) are left out, and so is a source file that only they use; the other files are
/// renumbered from `+ 2` (derived from kotlinc output, probe `pe`: a file with a local
/// `Delegates.observable` keeps its SMAP, with the `Delegates.kt` section of the local only; probe `pg`
/// with the copy alone has none).
pub(crate) fn source_map(
    shared: &module::Module<'_>,
    file: usize,
    facade: &str,
    source_file: &str,
    lines: u32,
) -> Option<String> {
    let ranges = shared.ranges(file);
    let mut ids: Vec<Option<u32>> = Vec::new();
    let mut files = String::new();
    let mut next = 2;
    for (index, (name, library_facade)) in shared.sources(file).into_iter().enumerate() {
        let id = index as u32 + 2;
        let copied_only = ranges.iter().any(|range| range.copy && range.file == id)
            && !ranges.iter().any(|range| !range.copy && range.file == id);
        if copied_only {
            ids.push(None);
            continue;
        }
        files.push_str(&format!("+ {next} {name}\n{library_facade}\n"));
        ids.push(Some(next));
        next += 1;
    }
    // The ranges of a copy are dropped; the others take their renumbered file.
    let mut mapped: Vec<module::InlineRange> = ranges
        .into_iter()
        .filter(|range| !range.copy)
        .filter_map(|mut range| {
            // File 1 is the source file itself, which is never omitted.
            let id = match range.file {
                1 => 1,
                file => (file as usize)
                    .checked_sub(2)
                    .and_then(|index| ids.get(index).copied().flatten())?,
            };
            range.file = id;
            Some(range)
        })
        .collect();
    if mapped.is_empty() {
        return None;
    }
    let mut text = format!(
        "SMAP\n{source_file}\nKotlin\n*S Kotlin\n*F\n+ 1 {source_file}\n{facade}\n{files}*L\n1#1,{lines}:1\n"
    );
    // The mappings of each source file come together, in the order of their output lines.
    mapped.sort_by_key(|range| (range.file, range.virt));
    for range in &mapped {
        text.push_str(&format!(
            "{}#{}{}:{}\n",
            range.first,
            range.file,
            count_suffix(range.count),
            range.virt
        ));
    }
    // A marker's line of an `@InlineOnly` body has no call site, so it is in the `Kotlin` stratum only.
    let calls: Vec<_> = mapped.iter().filter(|range| range.call_line != 0).collect();
    if !calls.is_empty() {
        text.push_str(&format!(
            "*S KotlinDebug\n*F\n+ 1 {source_file}\n{facade}\n*L\n"
        ));
        for range in calls {
            text.push_str(&format!(
                "{}#1:{}{}\n",
                range.call_line,
                range.virt,
                count_suffix(range.count)
            ));
        }
    }
    text.push_str("*E\n");
    Some(text)
}

/// The count of a range of an SMAP line, which is left out when it is 1.
fn count_suffix(count: u32) -> String {
    if count == 1 {
        String::new()
    } else {
        format!(",{count}")
    }
}

/// Which part of a class's methods a pass of `referenced_nested` scans, and which classes it lists.
#[derive(Clone, Copy, PartialEq)]
enum Scan {
    /// The static initializer, for the synthetic classes it makes.
    Initializer,
    /// Every method, for the nested and the synthetic classes they refer to, listed by name.
    Rest,
    /// Every method, for the nested and the synthetic classes at once, in the order of the references.
    All,
}

/// The class names that an instruction refers to, as `InnerClasses` counts them.
pub(crate) fn referenced_names(insn: &kt_asm::tree::Insn) -> Vec<String> {
    use kt_asm::tree::Insn;
    match insn {
        Insn::Type(_, name) => vec![name.clone()],
        Insn::Ldc(kt_asm::symbols::Constant::Class(name)) => vec![name.clone()],
        Insn::Field(_, owner, _, descriptor) | Insn::Method(_, owner, _, descriptor, _) => {
            let mut names = vec![owner.clone()];
            names.extend(descriptor_classes(descriptor));
            names
        }
        _ => Vec::new(),
    }
}

/// Adds the `InnerClasses` entry of each nested class that the class refers to. kotlinc lists the
/// synthetic classes of the static initializer first, in the order they are made; the declared nested
/// classes come next, and the rest (the classes that the methods refer to) are listed by name.
fn referenced_nested(
    class: &mut kt_asm::tree::ClassNode,
    nested: &[kt_asm::tree::InnerClassNode],
    synthetic: &[kt_asm::tree::InnerClassNode],
    shared: &module::Module<'_>,
    scan: Scan,
) {
    let mut owners = Vec::new();
    // A nested class in a generic signature is listed too (a captured `(HttpRequest.Builder) ->
    // HttpRequest.Builder` field: `Function1<HttpRequest$Builder, ..>`), as kotlinc's type mapper
    // records it when it writes the signature.
    // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:generateInnerAndOuterClasses
    if scan != Scan::Initializer {
        for field in &class.fields {
            if let Some(signature) = &field.signature {
                owners.extend(signature_classes(signature));
            }
        }
        // A nested supertype is listed too (`E : Map.Entry` lists `java/util/Map$Entry`), as
        // kotlinc's class file does (derived from kotlinc output).
        // The `KMutableMap$Entry` marker of a `MutableMap.MutableEntry` is not listed (derived from kotlinc output, probe
        // `15u42a6b3ba`: `E`'s `InnerClasses` has `Map$Entry` only).
        owners.extend(
            class
                .interfaces
                .iter()
                .filter(|interface| {
                    interface.as_str() != "kotlin/jvm/internal/markers/KMutableMap$Entry"
                })
                .cloned(),
        );
        owners.extend(class.super_name.iter().cloned());
    }
    for method in class.methods.iter().filter(|method| match scan {
        Scan::Initializer => method.name == "<clinit>",
        _ => true,
    }) {
        // A nested class in a method's descriptor is listed too (`DefaultImpls.getStopMode` returns `StopMode`).
        owners.extend(descriptor_classes(&method.descriptor));
        if let Some(signature) = &method.signature {
            owners.extend(signature_classes(signature));
        }
        let Some(code) = &method.code else {
            continue;
        };
        owners.extend(code.inline_refs.iter().cloned());
        for insn in &code.insns {
            // An `instanceof` alone does not list its class (kotlinc, measured on `RouterKt`: a nested
            // class that only `is` checks name has no `InnerClasses` entry); a `checkcast`, a `new`
            // and a member's owner do.
            if matches!(
                insn,
                kt_asm::tree::Insn::Type(kt_asm::opcodes::INSTANCEOF, _)
            ) {
                continue;
            }
            owners.extend(referenced_names(insn));
        }
    }
    // A copy of a crossinline lambda that holds a `Ref` cell of a captured `var` (`$hits$inlined`) lists no cell
    // (kotlinc's regenerated copy does not record them, derived from kotlinc output, probe `p1`: its `run` reads
    // the cell's `element` and its constructor takes it, yet `InnerClasses` names the copy only).
    if class.name.contains("$$inlined$")
        && class
            .fields
            .iter()
            .any(|field| field.descriptor.starts_with("Lkotlin/jvm/internal/Ref$"))
    {
        owners.retain(|owner| !owner.starts_with("kotlin/jvm/internal/Ref$"));
    }
    // The local superclass of a referenced anonymous object is listed too (`object : O(2)` lists `MainKt$main$O`,
    // derived from kotlinc output, probe `openobj`); a nested superclass is not (probe `nestobj`). The chain of a
    // referenced local class is listed too, as the facade lists `Mid` and `Shape` for `Leaf : Mid : Base` (probe
    // `localhier15h258b`), but a class's own chain stops at its direct superclass: `Leaf` lists `Mid`, not `Base`.
    let mut superclasses = Vec::new();
    for owner in &owners {
        let own = owner == &class.name || Some(owner) == class.super_name.as_ref();
        if !is_anonymous_class_name(owner) && own {
            continue;
        }
        let mut name = owner.clone();
        while let Some(superclass) = shared.local_superclass(&name) {
            superclasses.push(superclass.to_owned());
            name = superclass.to_owned();
        }
    }
    owners.extend(superclasses);
    // A library nested class that only inlined library bytecode refers to has no entry.
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for owner in &owners {
        *counts.entry(owner.as_str()).or_insert(0) += 1;
    }
    let inlined_only: Vec<String> = counts
        .iter()
        .filter(|(name, count)| {
            name.contains('$')
                && shared.inlined_reference_count(&class.name, name) >= **count
                && !shared.source_referenced(&class.name, name)
        })
        .map(|(name, _)| (*name).to_owned())
        .collect();
    owners.retain(|owner| !inlined_only.contains(owner));
    // A library nested class that the class refers to (`Duration$Companion`, `Random$Default`,
    // `Map$Entry`, etc.) is listed with its `InnerClasses` entry from the library class file.
    let mut nested = nested.to_vec();
    if scan != Scan::Initializer {
        for owner in &owners {
            if owner.contains('$')
                && !nested.iter().any(|entry| &entry.name == owner)
                && !synthetic.iter().any(|entry| &entry.name == owner)
            {
                if let Some(entry) = shared.library_inner_class(owner) {
                    nested.push(entry);
                } else if owner.ends_with("$Companion") {
                    let outer = owner.rsplit_once('$').map(|(outer, _)| outer.to_owned());
                    nested.push(kt_asm::tree::InnerClassNode {
                        name: owner.clone(),
                        outer,
                        inner: Some("Companion".to_owned()),
                        access: kt_asm::opcodes::ACC_PUBLIC
                            | kt_asm::opcodes::ACC_STATIC
                            | kt_asm::opcodes::ACC_FINAL,
                    });
                }
            }
        }
    }
    // A nested class brings its outer classes, which the class file lists too, outermost first.
    let known: Vec<&kt_asm::tree::InnerClassNode> = match scan {
        Scan::Initializer => synthetic
            .iter()
            .chain(nested.iter().filter(|entry| entry.inner.is_none()))
            .collect(),
        Scan::Rest | Scan::All => nested.iter().chain(synthetic).collect(),
    };
    let mut found: Vec<&kt_asm::tree::InnerClassNode> = Vec::new();
    for owner in owners {
        let mut chain = Vec::new();
        let mut name = owner.as_str();
        while let Some(entry) = known.iter().find(|entry| entry.name == name) {
            chain.push(*entry);
            match name.rfind('$') {
                Some(index) => name = &name[..index],
                None => break,
            }
        }
        found.extend(chain.into_iter().rev());
    }
    // The synthetic classes of the methods are listed by name, as kotlinc lists them.
    if scan == Scan::Rest {
        found.sort_by(|a, b| a.name.cmp(&b.name));
    }
    for entry in found {
        if !class
            .inner_classes
            .iter()
            .any(|known| known.name == entry.name)
        {
            class.inner_classes.push(entry.clone());
        }
    }
}

/// A synthetic class lists the nested class that encloses it (its `EnclosingMethod` class) before itself,
/// with that class's own outer classes, as kotlinc does (`ClientFilters$Cookies$invoke$1` lists `Cookies`).
fn enclosing_classes_first(
    class: &mut kt_asm::tree::ClassNode,
    nested: &[kt_asm::tree::InnerClassNode],
) {
    let Some((owner, _)) = class.outer.clone() else {
        return;
    };
    let mut chain = Vec::new();
    let mut name = owner.as_str();
    loop {
        if let Some(entry) = nested.iter().find(|entry| entry.name == name) {
            chain.push(entry.clone());
        }
        match name.rfind('$') {
            Some(index) => name = &name[..index],
            None => break,
        }
    }
    if chain.is_empty() {
        return;
    }
    class
        .inner_classes
        .retain(|entry| !chain.iter().any(|outer| outer.name == entry.name));
    let at = class
        .inner_classes
        .iter()
        .position(|entry| entry.name == class.name)
        .unwrap_or(0);
    for (offset, entry) in chain.into_iter().rev().enumerate() {
        class.inner_classes.insert(at + offset, entry);
    }
}

/// A nested class lists its outer classes before itself in `InnerClasses`, as kotlinc does; the classes
/// it declares come after.
fn outer_classes_first(
    class: &mut kt_asm::tree::ClassNode,
    nested: &[kt_asm::tree::InnerClassNode],
) {
    // An anonymous object's outers are those of its `EnclosingMethod` class, which
    // `enclosing_classes_first` already lists. Its name prefixes are not its outers: `C$Companion$k$1`
    // is enclosed by `C`, so `C$Companion` is not listed (derived from kotlinc output, fixtures
    // `anoncomp15u42a6b5a` and `anonnest15u42a6b5a`; `A$B$f$1` lists `A$B` and `A` through its `EnclosingMethod`).
    let anonymous = class
        .name
        .rsplit('$')
        .next()
        .is_some_and(|last| !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()));
    if anonymous && class.outer.is_some() {
        return;
    }
    let mut chain = Vec::new();
    let mut name = class.name.as_str();
    while let Some(index) = name.rfind('$') {
        name = &name[..index];
        if let Some(entry) = nested.iter().find(|entry| entry.name == name) {
            chain.push(entry.clone());
        }
    }
    if chain.is_empty() {
        return;
    }
    class
        .inner_classes
        .retain(|entry| !chain.iter().any(|outer| outer.name == entry.name));
    let at = class
        .inner_classes
        .iter()
        .position(|entry| entry.name == class.name)
        .unwrap_or(0);
    for (offset, entry) in chain.into_iter().rev().enumerate() {
        class.inner_classes.insert(at + offset, entry);
    }
}

/// The internal names of the classes that a descriptor names (`Ljava/lang/String;` is one).
fn descriptor_classes(descriptor: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = descriptor;
    while let Some(start) = rest.find('L') {
        let Some(end) = rest[start..].find(';') else {
            break;
        };
        names.push(rest[start + 1..start + end].to_owned());
        rest = &rest[start + end + 1..];
    }
    names
}

/// The internal names of the classes that a generic signature names
/// (`Lkotlin/jvm/functions/Function1<Ljava/net/http/HttpRequest$Builder;..>;` names both).
fn signature_classes(signature: &str) -> Vec<String> {
    let mut names = Vec::new();
    let bytes = signature.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        // A class type starts with `L`; a type variable (`TT;`) is skipped whole.
        match bytes[index] {
            b'T' => {
                while index < bytes.len() && bytes[index] != b';' {
                    index += 1;
                }
            }
            // The inner part of a generic outer class's type (`Outer<TT;>.Inner`) is skipped.
            b'.' => {
                while index + 1 < bytes.len() && !matches!(bytes[index + 1], b'<' | b';') {
                    index += 1;
                }
            }
            b'L' => {
                let start = index + 1;
                let mut end = start;
                while end < bytes.len() && !matches!(bytes[end], b'<' | b';' | b'.') {
                    end += 1;
                }
                names.push(signature[start..end].to_owned());
                index = end;
                continue;
            }
            _ => {}
        }
        index += 1;
    }
    names
}

/// The `InnerClasses` access of a local class: `public static`, and `final` unless it is open or abstract
/// (`abstract` adds `ACC_ABSTRACT`). Derived from kotlinc output (probe `open1`: `public static`; `abstract`: `public static abstract`).
pub(crate) fn local_class_access(modality: kt_front::symbols::Modality) -> i32 {
    use kt_front::symbols::Modality;
    let modality_flag = match modality {
        Modality::Final => kt_asm::opcodes::ACC_FINAL,
        Modality::Abstract => kt_asm::opcodes::ACC_ABSTRACT,
        Modality::Open | Modality::Sealed => 0,
    };
    kt_asm::opcodes::ACC_PUBLIC | kt_asm::opcodes::ACC_STATIC | modality_flag
}

/// Sorts `InnerClasses` entries by Kotlin FQ name, stably preserving creation order for anonymous
/// classes with the same enclosing declaration.
///
/// // Kotlin: compiler/ir/backend.jvm/codegen/src/org/jetbrains/kotlin/backend/jvm/codegen/ClassCodegen.kt:generateInnerAndOuterClasses
fn sort_inner_classes(class: &mut kt_asm::tree::ClassNode, shared: &module::Module<'_>) {
    let self_outer = class
        .outer
        .as_ref()
        .map(|(owner, method)| (owner.clone(), method.as_ref().map(|(m, _)| m.clone())));
    // Anonymous classes of the same enclosing name keep the order in which kotlinc generated their
    // functions (an inline overload expanded by an earlier file is generated first), then the order in
    // which the code of the class first uses them (`innerorder15u14a9a`: `Int::inc`'s class before an
    // anonymous object created later in the same function).
    let first_use = first_use_positions(class, shared);
    class.inner_classes.sort_by_key(|entry| {
        (
            inner_class_sort_key(entry, &class.name, self_outer.as_ref(), shared),
            // A class of an inline lambda body is created when its call expands, after the classes of
            // the enclosing body, so kotlinc's insertion order lists it last
            // (`ClassCodegen.kt:generateInnerAndOuterClasses`, `innerClasses` set).
            shared.is_inlined_created(&entry.name),
            // The classes of a lambda body (local classes and objects) share one rank, so first use orders them
            // (probe `nc`, row 15u37d4e1c).
            if shared.lambda_local_outer(&entry.name).is_some()
                || shared.lambda_outer_of(&entry.name).is_some()
            {
                // A lambda's local class is listed before the anonymous objects of its function (probe `mix`:
                // `lamorder15u37d4e1`, the object `MainKt$main$2` after `MainKt$main$g$1$G`).
                0
            } else if entry.inner.is_some() {
                usize::MAX
            } else {
                shared.generation_rank(&entry.name).saturating_add(1)
            },
            // A class's own entry is listed first among its group (probe `nc`: the object `MainKt$main$h$1$o$1`
            // lists itself before its superclass `MainKt$main$h$1$C`, as `openobj15u37d4d1c` does).
            usize::from(entry.name != class.name),
            first_use.get(&entry.name).copied().unwrap_or(usize::MAX),
            shared.creation_rank(&entry.name),
        )
    });
}

/// Whether a class name is an anonymous object's or a lambda's: its last `$` part is a number (`MainKt$main$1`).
fn is_anonymous_class_name(name: &str) -> bool {
    name.rsplit('$')
        .next()
        .is_some_and(|last| !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()))
}

/// The position, over the instructions of the class's methods in order, of the first instruction that names
/// each class: `new`, `checkcast`, `getstatic`/`invokestatic` owners, `invokedynamic` handles. Derived from
/// kotlinc output (`innerorder15u14a9a`: `getstatic MainKt$main$1.INSTANCE` comes before `new MainKt$main$d$1`,
/// and `InnerClasses` lists `MainKt$main$1` first). A local superclass of a named anonymous object is noted
/// right after it: kotlinc registers the superclass when it registers the object (probe `cap2`:
/// `MainKt$main$f$1$d$1$C` follows `o$1`, which the code names, while `C` is named nowhere in the facade's code).
fn first_use_positions(
    class: &kt_asm::tree::ClassNode,
    shared: &module::Module<'_>,
) -> std::collections::HashMap<String, usize> {
    let mut positions = std::collections::HashMap::new();
    let mut position = 0usize;
    let mut note = |name: &str| {
        positions.entry(name.to_owned()).or_insert(position);
        position += 1;
        let mut superclass = shared.local_superclass(name);
        while let Some(local) = superclass {
            positions.entry(local.to_owned()).or_insert(position);
            position += 1;
            superclass = shared.local_superclass(local);
        }
    };
    for method in &class.methods {
        let Some(code) = &method.code else { continue };
        for insn in &code.insns {
            match insn {
                kt_asm::tree::Insn::Type(_, name) => note(name),
                kt_asm::tree::Insn::Field(_, owner, _, _)
                | kt_asm::tree::Insn::Method(_, owner, _, _, _) => note(owner),
                _ => {}
            }
        }
    }
    positions
}

fn owner_fq_sort_key(owner: &str, shared: &module::Module<'_>) -> String {
    if let Some((parent, method)) = shared.outer_of(owner) {
        let parent_fq = owner_fq_sort_key(&parent, shared);
        let method_name = method.as_deref().unwrap_or("<clinit>");
        format!("{parent_fq}.{method_name}.<no name provided>")
    } else {
        owner.replace(['/', '$'], ".")
    }
}

/// The `fqNameWhenAvailable?.asString()` key used by `ClassCodegen.generateInnerAndOuterClasses`.
fn inner_class_sort_key(
    entry: &kt_asm::tree::InnerClassNode,
    self_name: &str,
    self_outer: Option<&(String, Option<String>)>,
    shared: &module::Module<'_>,
) -> String {
    if entry.inner.is_some() {
        // A local class of a lambda body is named under the lambda, whose FQ name is `<no name provided>` (it sorts
        // before the function's own local classes); a class of an inline lambda is created when its call expands,
        // so it sorts after them (derived from kotlinc output, probes `mix`, `mix4`, `mix5`, `two`, `order`).
        if let Some((owner, method)) = shared.lambda_local_outer(&entry.name) {
            let group = if shared.is_inlined_created(&entry.name) {
                "~"
            } else {
                "<no name provided>"
            };
            return format!("{}.{method}.{group}", owner_fq_sort_key(&owner, shared));
        }
        // Java-to-Kotlin mapped nested classes keep their Kotlin FQ name in IR (`Map.Entry`).
        if entry.name == "java/util/Map$Entry" {
            return "kotlin.collections.Map.Entry".to_owned();
        }
        return entry.name.replace(['/', '$'], ".");
    }
    let outer = if entry.name == self_name {
        self_outer.cloned().or_else(|| shared.outer_of(&entry.name))
    } else {
        shared.outer_of(&entry.name)
    };
    if let Some((owner, method)) = outer {
        if let Some(lambda) = shared.lambda_outer_of(&entry.name) {
            // An object in a lambda body shares the group of the lambda's local classes, the function's
            // `<no name provided>` (kotlinc lists the classes of the lambdas of a function in first-use order,
            // probe `nc`: `f$1$C`, `h$1$o$1`, `h$1$C`; row 15u37d4e1c).
            let group = method.as_deref().unwrap_or(&lambda);
            return format!(
                "{}.{group}.<no name provided>",
                owner_fq_sort_key(&owner, shared)
            );
        }
        let owner_fq = owner_fq_sort_key(&owner, shared);
        let method_name = method.as_deref().unwrap_or("<clinit>");
        format!("{owner_fq}.{method_name}.<no name provided>")
    } else if let Some((prefix, _)) = entry.name.rsplit_once('$') {
        // A reference class is named after the variable it is bound to (`MainKt$main$id$1`): its key is
        // its method's, so that the classes of one method keep their generation order.
        let method = match prefix.rsplit_once('$') {
            Some((method, _)) if method.contains('$') => method,
            _ => prefix,
        };
        format!("{}.<no name provided>", method.replace(['/', '$'], "."))
    } else {
        entry.name.replace(['/', '$'], ".")
    }
}

/// The classes of the file that extend `checked`, sorted by FQ name: a sealed class's subclasses.
fn subclasses_in_file(
    checked: &kt_front::check::CheckedClass<'_>,
    classes: &[kt_front::check::CheckedClass<'_>],
) -> Vec<String> {
    let name = checked.symbol.id.internal_name();
    let mut subclasses: Vec<String> = classes
        .iter()
        .filter(|class| {
            class.symbol.supertypes.iter().any(|ty| {
                matches!(ty, kt_front::types::Type::Class { id, .. } if id.internal_name() == name)
            })
        })
        .map(|class| class.symbol.id.internal_name())
        .collect();
    subclasses.sort_by_key(|a| a.replace(['/', '$'], "."));
    subclasses
}

/// Writes the synthetic classes that the lowering of a file recorded (its callable references),
/// with the file's source name.
/// The copies of library anonymous classes that the inline bodies of the file made, each with the
/// nested classes it refers to.
fn push_inlined(
    shared: &module::Module<'_>,
    outputs: &mut Vec<Output>,
    nested: &[kt_asm::tree::InnerClassNode],
) -> Result<(), String> {
    loop {
        let objects = shared.take_inlined_objects();
        let copies = shared.take_inlined();
        if objects.is_empty() && copies.is_empty() {
            return Ok(());
        }
        for mut class in objects {
            referenced_nested(
                &mut class,
                nested,
                &shared.synthetic_entries(),
                shared,
                Scan::All,
            );
            sort_inner_classes(&mut class, shared);
            outputs.push(Output {
                path: format!("{}.class", class.name),
                bytes: class.to_bytes()?,
            });
        }
        for copy in &copies {
            let mut class = library::inlined_class(shared, copy)?;
            referenced_nested(
                &mut class,
                nested,
                &shared.synthetic_entries(),
                shared,
                Scan::All,
            );
            // A copy of a library's anonymous object lists no library nested class that its inlined code
            // refers to (`Map$Entry` in the `checkcast` of `compareByDescending`'s selector), only one a class
            // literal names (`ldc`, `Intrinsics$Kotlin` in `enumBox`). Derived from kotlinc output: 8 copies
            // with `Map$Entry` have no entry, 15 copies with an `ldc` of `Intrinsics$Kotlin` have it
            // (probes: the sweep's `b03`, `b27`, `A24`, `A05`, `Z06`; the corpus `enumBox`, `ev`).
            let literal: Vec<String> = class
                .methods
                .iter()
                .filter_map(|method| method.code.as_ref())
                .flat_map(|code| code.insns.iter())
                .filter_map(|insn| match insn {
                    kt_asm::tree::Insn::Ldc(kt_asm::symbols::Constant::Class(name)) => {
                        Some(name.clone())
                    }
                    _ => None,
                })
                .collect();
            class.inner_classes.retain(|entry| {
                entry.name == class.name
                    || literal.contains(&entry.name)
                    || shared.library_inner_class(&entry.name).is_none()
            });
            sort_inner_classes(&mut class, shared);
            outputs.push(Output {
                path: format!("{}.class", class.name),
                bytes: class.to_bytes()?,
            });
        }
    }
}

fn push_synthetic(
    shared: &module::Module<'_>,
    outputs: &mut Vec<Output>,
    source_file: &str,
    nested: &[kt_asm::tree::InnerClassNode],
) -> Result<(), String> {
    for mut class in shared.take_synthetic() {
        // A copy of a function in another file keeps that file as its source.
        class
            .source_file
            .get_or_insert_with(|| source_file.to_owned());
        referenced_nested(
            &mut class,
            nested,
            &shared.synthetic_entries(),
            shared,
            Scan::All,
        );
        enclosing_classes_first(&mut class, nested);
        sort_inner_classes(&mut class, shared);
        outputs.push(Output {
            path: format!("{}.class", class.name),
            bytes: class.to_bytes()?,
        });
    }
    Ok(())
}
