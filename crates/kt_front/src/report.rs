//! Whole-module checks that measure the front end on a project (step 15g).

use std::collections::{BTreeSet, HashSet};

use crate::names::ClassId;
use crate::session::Session;
use crate::symbols::Origin;
use crate::types::{Type, TypeArg};

/// What loading the module's symbols found.
#[derive(Debug, Default)]
pub struct SymbolReport {
    pub source_classes: usize,
    pub library_classes: usize,
    pub java_classes: usize,
    pub builtin_classes: usize,
    pub package_functions: usize,
    pub package_properties: usize,
    /// Classes named by a type that no library or source declares.
    pub missing_classes: BTreeSet<String>,
    /// Classes whose class files could not be read.
    pub errors: Vec<String>,
}

fn class_ids(ty: &Type, out: &mut Vec<ClassId>) {
    match ty {
        Type::Class { id, args, .. } => {
            out.push(id.clone());
            for arg in args {
                if let TypeArg::Type(_, inner) = arg {
                    class_ids(inner, out);
                }
            }
        }
        Type::Flexible(lower, upper) => {
            class_ids(lower, out);
            class_ids(upper, out);
        }
        Type::Param { .. } | Type::Error => {}
    }
}

/// Loads every source class and package member, then every class named by their types and by
/// the supertypes of what was loaded.
pub fn load_symbols(session: &Session<'_>) -> Result<SymbolReport, String> {
    let mut report = SymbolReport::default();
    let mut pending: Vec<ClassId> = session.module.classes.keys().cloned().collect();
    pending.sort();
    let mut packages: Vec<&String> = session.module.packages.iter().collect();
    packages.sort();
    for package in packages {
        let scope = session.package(package)?;
        for functions in scope.functions.values() {
            for function in functions {
                if matches!(function.origin, Origin::Source { .. }) {
                    report.package_functions += 1;
                    let mut ids = Vec::new();
                    for ty in function
                        .receiver
                        .iter()
                        .chain(function.params.iter().map(|p| &p.ty))
                        .chain([&function.return_type])
                    {
                        class_ids(ty, &mut ids);
                    }
                    pending.extend(ids);
                }
            }
        }
        for properties in scope.properties.values() {
            for property in properties {
                if matches!(property.origin, Origin::Source { .. }) {
                    report.package_properties += 1;
                    let mut ids = Vec::new();
                    class_ids(&property.ty, &mut ids);
                    pending.extend(ids);
                }
            }
        }
    }
    let mut seen = HashSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) || id.package == "<local>" {
            continue;
        }
        let class = match session.class(&id) {
            Ok(Some(class)) => class,
            Ok(None) => {
                report.missing_classes.insert(id.fq_name());
                continue;
            }
            Err(error) => {
                report.errors.push(error);
                continue;
            }
        };
        match class.origin {
            Origin::Source { .. } => report.source_classes += 1,
            Origin::Kotlin => report.library_classes += 1,
            Origin::Java => report.java_classes += 1,
            Origin::Builtin => report.builtin_classes += 1,
        }
        let mut ids = Vec::new();
        for ty in &class.supertypes {
            class_ids(ty, &mut ids);
        }
        if matches!(class.origin, Origin::Source { .. }) {
            for function in class.functions.iter().chain(&class.constructors) {
                for ty in function
                    .receiver
                    .iter()
                    .chain(function.params.iter().map(|p| &p.ty))
                    .chain([&function.return_type])
                {
                    class_ids(ty, &mut ids);
                }
            }
            for property in &class.properties {
                class_ids(&property.ty, &mut ids);
            }
        }
        pending.extend(ids);
    }
    Ok(report)
}
