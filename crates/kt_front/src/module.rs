//! The declarations of the sources being compiled, indexed by package and name.

use std::collections::{HashMap, HashSet};

use kt_parse::ast::{
    Block, ClassDeclaration, ClassKind, Declaration, Expr, File, FunctionBody, FunctionDeclaration,
    Lambda, Member, PropertyDeclaration, Statement, StringPart, TypeAliasDeclaration, TypeRef,
    WhenCondition, WhenSubject,
};

use crate::names::ClassId;

/// A parsed source file.
pub struct SourceFile {
    pub path: String,
    pub file: File,
    /// The number of lines of the text, counting the line after the last newline as kotlinc does.
    pub lines: u32,
}

impl SourceFile {
    pub fn package(&self) -> String {
        self.file.package.join(".")
    }

    /// The name given by `@file:JvmName("X")`, if any.
    pub fn jvm_name(&self) -> Option<String> {
        let annotation = self
            .file
            .annotations
            .iter()
            .find(|annotation| annotation.simple_name() == Some("JvmName"))?;
        match &annotation.arguments.first()?.value {
            kt_parse::ast::Expr::String { parts, .. } => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        kt_parse::ast::StringPart::Text(chunk) => text.push_str(chunk),
                        _ => return None,
                    }
                }
                Some(text)
            }
            _ => None,
        }
    }

    /// Whether the file is annotated `@file:JvmMultifileClass`: its declarations go to a part class,
    /// and its facade (the `@file:JvmName` class) holds a delegate for each.
    pub fn is_multifile(&self) -> bool {
        self.file
            .annotations
            .iter()
            .any(|annotation| annotation.simple_name() == Some("JvmMultifileClass"))
    }

    /// The simple name of the file facade: the `@file:JvmName` name, or `MainKt` for `main.kt`.
    // Kotlin: compiler/frontend.common.jvm/src/org/jetbrains/kotlin/fileClasses/JvmFileClassUtil.kt:getFileClassInfoNoResolve
    // (the `@JvmName` argument, when it is a valid identifier, over the file's part name).
    pub fn facade_simple_name(&self) -> String {
        if let Some(name) = self.jvm_name() {
            return name;
        }
        self.default_facade_simple_name()
    }

    /// The simple name of the file's own facade, from the file name, ignoring `@file:JvmName`: `MainKt`.
    pub fn default_facade_simple_name(&self) -> String {
        let source = std::path::Path::new(&self.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let stem = source.strip_suffix(".kt").unwrap_or(source);
        let mut chars = stem.chars();
        let mut name = match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        };
        name.push_str("Kt");
        name
    }

    /// The simple name of a multifile part: the facade name, `__`, and the file's own facade name
    /// (`Util__MainKt` for `@file:JvmName("Util")` in `main.kt`).
    // Derived from kotlinc output (`p/q/Util__MainKt` for `main.kt` with `@file:JvmName("Util")`).
    pub fn multifile_part_simple_name(&self) -> String {
        format!(
            "{}__{}",
            self.facade_simple_name(),
            self.default_facade_simple_name()
        )
    }
}

/// A class declared in the sources: where it is, and the declaration.
pub struct SourceClass<'a> {
    pub file: usize,
    pub declaration: &'a ClassDeclaration,
    /// The class it is nested in, if any.
    pub outer: Option<ClassId>,
}

pub struct SourceModule<'a> {
    pub files: &'a [SourceFile],
    pub classes: HashMap<ClassId, SourceClass<'a>>,
    /// Top-level typealiases by package.
    pub typealiases: HashSet<(String, String)>,
    /// Top-level functions and properties by package.
    pub callables: HashSet<(String, String)>,
    pub packages: HashSet<String>,
    /// Top-level typealiases by package and name, with their files.
    pub typealias_declarations: HashMap<(String, String), (usize, &'a TypeAliasDeclaration)>,
    /// Top-level functions by package, with their files.
    pub functions: HashMap<String, Vec<(usize, &'a FunctionDeclaration)>>,
    /// Top-level properties by package, with their files.
    pub properties: HashMap<String, Vec<(usize, &'a PropertyDeclaration)>>,
    /// The local classes declared directly in the body of a top-level function, by declaration.
    /// Each is a source class named `<facade>$<function>.<Name>` (its JVM name is
    /// `<facade>$<function>$<Name>`, kotlinc's name for a local class).
    pub local_classes: HashMap<*const ClassDeclaration, ClassId>,
    /// The simple name of each local class, by its id (`Tick` for `MainKt$countDown.Tick`).
    pub local_simple_names: HashMap<ClassId, String>,
    /// The lambda a local class is declared in, by its id (row 15u37d4e1).
    pub lambda_scopes: HashMap<ClassId, LambdaScope>,
}

/// The lambda that a local class is declared in: its key (`1` for `run { class L }`, `f$1` for
/// `val f = { class Lam }`), which the checker must reach when it checks the class, and the class and
/// method of its enclosing function (`MainKt`, `main`).
#[derive(Clone, Debug, PartialEq)]
pub struct LambdaScope {
    pub key: String,
    pub owner: ClassId,
    pub method: String,
}

/// A local class that is lowered: a plain `class` with no modifiers, type parameters or supertypes,
/// and no nested class, companion or enum entry in its body. Other local classes stay refused.
fn plain_local_class(class: &ClassDeclaration) -> bool {
    class.kind == ClassKind::Class
        && class
            .modifiers
            .keywords
            .iter()
            .all(|keyword| matches!(keyword.as_str(), "data" | "open" | "abstract"))
        && class.modifiers.annotations.is_empty()
        && class.type_parameters.is_empty()
        && class.constraints.is_empty()
        // A supertype is an interface or an open class with plain arguments (probe `super`); a delegation
        // (`by`) or a type argument is not measured, so it stays refused.
        && class.supertypes.iter().all(|supertype| {
            supertype.delegate.is_none()
                && matches!(&supertype.ty, TypeRef::Named { parts, .. }
                    if parts.iter().all(|part| part.arguments.is_empty()))
        })
        && class
            .primary_constructor
            .as_ref()
            .is_none_or(|primary| primary.parameters.iter().all(|p| p.default.is_none()))
        && class.body.as_ref().is_none_or(|body| {
            body.enum_entries.is_empty()
                && body.members.iter().all(|m| match m {
                    Member::Declaration(Declaration::Class(_)) => false,
                    // A member with a default value (`$default` of the class) is not lowered yet.
                    Member::Declaration(Declaration::Function(f)) => {
                        f.parameters.iter().all(|p| p.default.is_none())
                    }
                    _ => true,
                })
        })
}

/// The local classes declared in a block, and in the blocks of its `if` branches, its loops (`for`,
/// `while`, `do`), its `try` and `catch` blocks and its `when` branches, in source order (probe `block`:
/// kotlinc names a class of an `if` block as one of the function; probes `loop`, `tryw`: the same name
/// in a loop, `try` and `when` block). A lambda's body is not walked (kotlinc names its class after the
/// lambda, `$main$f$1$Lam`, row 15u37d4e).
fn block_classes<'a>(block: &'a Block, out: &mut Vec<&'a ClassDeclaration>) {
    for statement in &block.statements {
        match statement {
            Statement::Declaration(Declaration::Class(class)) => out.push(class.as_ref()),
            Statement::Expression(expr) => expression_block_classes(expr, out),
            Statement::For { body, .. }
            | Statement::While { body, .. }
            | Statement::DoWhile { body, .. } => expression_block_classes(body, out),
            _ => {}
        }
    }
}

fn expression_block_classes<'a>(expr: &'a Expr, out: &mut Vec<&'a ClassDeclaration>) {
    match expr {
        Expr::Block(block) => block_classes(block, out),
        Expr::If {
            then, otherwise, ..
        } => {
            expression_block_classes(then, out);
            if let Some(otherwise) = otherwise {
                expression_block_classes(otherwise, out);
            }
        }
        Expr::Try {
            body,
            catches,
            finally,
            ..
        } => {
            block_classes(body, out);
            for catch in catches {
                block_classes(&catch.body, out);
            }
            if let Some(finally) = finally {
                block_classes(finally, out);
            }
        }
        Expr::When { entries, .. } => {
            for entry in entries {
                expression_block_classes(&entry.body, out);
            }
        }
        _ => {}
    }
}

/// A lambda of a function body that takes a number from the function's counter, with the key that
/// kotlinc names its local classes by (`1` for `run { }`, `f$1` for `val f = { }`).
struct LambdaSite<'a> {
    key: String,
    lambda: &'a Lambda,
}

/// Numbers the lambdas of a function body as the checker does (`scope_local_number`, probes `lambda`,
/// `two`, `order`): the lambdas, objects and callable references of a function share one counter, in
/// source order, and the lambdas of a property initializer count with the property's name (`f$1`).
/// A lambda body, an object, and a local function are not walked, so their lambdas are not numbered
/// here (the checker refuses a mismatch, row 15u37d4e1). Derived from kotlinc output (no upstream source).
#[derive(Default)]
struct LambdaNumbering<'a> {
    counts: HashMap<String, u32>,
    path: Vec<String>,
    sites: Vec<LambdaSite<'a>>,
}

impl<'a> LambdaNumbering<'a> {
    /// Takes the next number of the current name path and returns its key (`1`, `f$1`).
    fn number(&mut self) -> String {
        let prefix = self.path.join("$");
        let count = self.counts.entry(prefix.clone()).or_insert(0);
        *count += 1;
        let number = *count;
        if prefix.is_empty() {
            number.to_string()
        } else {
            format!("{prefix}${number}")
        }
    }

    fn block(&mut self, block: &'a Block) {
        for statement in &block.statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &'a Statement) {
        match statement {
            Statement::Declaration(Declaration::Property(property)) => {
                if let Some(value) = &property.initializer {
                    self.path.push(property.name.clone());
                    self.expr(value);
                    self.path.pop();
                }
            }
            Statement::Declaration(_) => {}
            Statement::Destructuring { value, .. } | Statement::Expression(value) => {
                self.expr(value);
            }
            Statement::Assignment { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Statement::For { iterable, body, .. } => {
                self.expr(iterable);
                self.expr(body);
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::DoWhile {
                condition, body, ..
            } => {
                self.expr(condition);
                self.expr(body);
            }
        }
    }

    /// A lambda takes its number, then its body is walked with the key as the name path, so a lambda in
    /// it is numbered in its scope (`f$1$g$1` for `val g = { }` in `val f = { }`), as the checker does
    /// (`name_path` in `check/expr.rs`, row 15u37d4e1b). The sites stay in source order.
    fn site(&mut self, lambda: &'a Lambda) {
        let key = self.number();
        let path = key.split('$').map(str::to_owned).collect();
        self.sites.push(LambdaSite { key, lambda });
        let saved = std::mem::replace(&mut self.path, path);
        self.block(&lambda.body);
        self.path = saved;
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(lambda) => self.site(lambda),
            Expr::Call {
                callee,
                arguments,
                trailing_lambda,
                ..
            } => {
                self.expr(callee);
                for argument in arguments {
                    self.expr(&argument.value);
                }
                if let Some(lambda) = trailing_lambda {
                    self.site(lambda);
                }
            }
            Expr::Index {
                receiver, indices, ..
            } => {
                self.expr(receiver);
                for index in indices {
                    self.expr(index);
                }
            }
            Expr::Member { receiver, .. } => self.expr(receiver),
            Expr::Prefix { operand, .. } | Expr::Postfix { operand, .. } => self.expr(operand),
            Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Is { value, .. } | Expr::As { value, .. } => self.expr(value),
            Expr::Object { .. } | Expr::AnonymousFunction(_) => {
                self.number();
            }
            Expr::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                self.expr(condition);
                self.expr(then);
                if let Some(otherwise) = otherwise {
                    self.expr(otherwise);
                }
            }
            Expr::When {
                subject, entries, ..
            } => {
                match subject.as_deref() {
                    Some(WhenSubject::Expression(value) | WhenSubject::Variable { value, .. }) => {
                        self.expr(value);
                    }
                    None => {}
                }
                for entry in entries {
                    for condition in &entry.conditions {
                        match condition {
                            WhenCondition::Expression(value)
                            | WhenCondition::In { range: value, .. } => self.expr(value),
                            WhenCondition::Is { .. } => {}
                        }
                    }
                    self.expr(&entry.body);
                }
            }
            Expr::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.block(body);
                for catch in catches {
                    self.block(&catch.body);
                }
                if let Some(finally) = finally {
                    self.block(finally);
                }
            }
            Expr::Throw { value, .. } | Expr::Annotated { value, .. } => self.expr(value),
            Expr::Labeled { value, .. } | Expr::Parenthesized(value) => self.expr(value),
            Expr::Return {
                value: Some(value), ..
            } => self.expr(value),
            Expr::String { parts, .. } => {
                for part in parts {
                    if let StringPart::Expression(value) = part {
                        self.expr(value);
                    }
                }
            }
            Expr::CallableReference { receiver, .. } => {
                if let Some(receiver) = receiver {
                    self.expr(receiver);
                }
                self.number();
            }
            Expr::ClassLiteral { receiver, .. } => self.expr(receiver),
            Expr::Block(block) => self.block(block),
            Expr::Statement(statement) => self.statement(statement),
            _ => {}
        }
    }
}

/// The lambdas of a function's body, numbered as the checker numbers them (`LambdaNumbering`).
fn lambda_sites(block: &Block) -> Vec<LambdaSite<'_>> {
    let mut numbering = LambdaNumbering::default();
    numbering.block(block);
    numbering.sites
}

/// The name kotlinc gives an unnamed `companion object`.
pub const DEFAULT_COMPANION: &str = "Companion";

/// The name of a class declaration: its own, or `Companion` for an unnamed companion object.
pub fn class_name(declaration: &ClassDeclaration) -> &str {
    declaration.name.as_deref().unwrap_or(DEFAULT_COMPANION)
}

impl<'a> SourceModule<'a> {
    pub fn new(files: &'a [SourceFile]) -> Self {
        let mut module = SourceModule {
            files,
            classes: HashMap::new(),
            typealiases: HashSet::new(),
            callables: HashSet::new(),
            packages: HashSet::new(),
            typealias_declarations: HashMap::new(),
            functions: HashMap::new(),
            properties: HashMap::new(),
            local_classes: HashMap::new(),
            local_simple_names: HashMap::new(),
            lambda_scopes: HashMap::new(),
        };
        for (index, source) in files.iter().enumerate() {
            let package = source.package();
            let mut prefix = String::new();
            for part in &source.file.package {
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(part);
                module.packages.insert(prefix.clone());
            }
            module.packages.insert(package.clone());
            for declaration in &source.file.declarations {
                match declaration {
                    Declaration::Class(class) => {
                        let id = ClassId::new(package.clone(), class_name(class));
                        module.add_class(index, class, id, None);
                        // A plain class's member functions declare local classes too (`C$fn$Local`, row 15u37d4).
                        if let (Some(name), ClassKind::Class, Some(body)) =
                            (&class.name, class.kind, &class.body)
                        {
                            for member in &body.members {
                                if let Member::Declaration(Declaration::Function(function)) = member
                                {
                                    module.add_local_classes(index, source, function, Some(name));
                                }
                            }
                        }
                    }
                    Declaration::TypeAlias(alias) => {
                        module
                            .typealiases
                            .insert((package.clone(), alias.name.clone()));
                        module
                            .typealias_declarations
                            .insert((package.clone(), alias.name.clone()), (index, alias));
                    }
                    Declaration::Function(function) => {
                        if let Some(name) = &function.name {
                            module.callables.insert((package.clone(), name.clone()));
                        }
                        module.add_local_classes(index, source, function, None);
                        module
                            .functions
                            .entry(package.clone())
                            .or_default()
                            .push((index, function));
                    }
                    Declaration::Property(property) => {
                        module
                            .callables
                            .insert((package.clone(), property.name.clone()));
                        module
                            .properties
                            .entry(package.clone())
                            .or_default()
                            .push((index, property));
                    }
                }
            }
        }
        module
    }

    /// Registers the local classes declared directly in a top-level function's block body
    /// (`fun countDown() { class Tick(..) {..} }`). A class with a nested class, or a name that
    /// another local class of the same function has, is not registered (it stays refused).
    fn add_local_classes(
        &mut self,
        file: usize,
        source: &SourceFile,
        function: &'a FunctionDeclaration,
        owner: Option<&str>,
    ) {
        let Some(FunctionBody::Block(block)) = &function.body else {
            return;
        };
        let Some(function_name) = &function.name else {
            return;
        };
        // An inline, suspend or tail-recursive function, or one with a default value, is not lowered
        // with a local class yet (kotlinc's copies and `$default` methods are not measured).
        if ["inline", "suspend", "tailrec"]
            .iter()
            .any(|k| function.modifiers.keywords.iter().any(|m| m == k))
            || function.parameters.iter().any(|p| p.default.is_some())
        {
            return;
        }
        let package = source.package();
        // A member function's local classes are named after its class (`C$fn$Local`, probe `member`).
        let scope = owner.map_or_else(|| source.facade_simple_name(), str::to_owned);
        // The classes of the body take the function's name (`MainKt$main.Tick`); those of a lambda body take
        // the lambda's key too (`MainKt$main$1.Lam`, `MainKt$main$f$1.Lam`, row 15u37d4e1).
        let mut classes: Vec<(String, &'a ClassDeclaration)> = Vec::new();
        let mut found = Vec::new();
        block_classes(block, &mut found);
        classes.extend(found.into_iter().map(|class| (String::new(), class)));
        for site in lambda_sites(block) {
            let mut found = Vec::new();
            block_classes(&site.lambda.body, &mut found);
            classes.extend(found.into_iter().map(|class| (site.key.clone(), class)));
        }
        // A supertype that is another local class of the function is lowered only when that class is lowered
        // too, in the same body (same key): a superclass that is not registered would be written as `Object`
        // (probe `open2`). Such a class stays refused (row 15u37d4d1b, row 15h258b).
        let local_names: HashSet<&str> =
            classes.iter().map(|(_, class)| class_name(class)).collect();
        let mut lowered: Vec<bool> = classes
            .iter()
            .map(|(_, class)| plain_local_class(class))
            .collect();
        loop {
            let mut changed = false;
            for index in 0..classes.len() {
                if !lowered[index] {
                    continue;
                }
                let (key, class) = &classes[index];
                let supertypes_lowered = class.supertypes.iter().all(|supertype| {
                    let TypeRef::Named { parts, .. } = &supertype.ty else {
                        return true;
                    };
                    let Some(part) = parts.last() else {
                        return true;
                    };
                    if !local_names.contains(part.name.as_str()) {
                        return true;
                    }
                    classes
                        .iter()
                        .enumerate()
                        .any(|(other, (other_key, other_class))| {
                            lowered[other]
                                && other_key == key
                                && class_name(other_class) == part.name
                        })
                });
                if !supertypes_lowered {
                    lowered[index] = false;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut names: HashSet<String> = HashSet::new();
        for (index, (key, class)) in classes.into_iter().enumerate() {
            let simple = class_name(class);
            let relative = if key.is_empty() {
                format!("{scope}${function_name}.{simple}")
            } else {
                format!("{scope}${function_name}${key}.{simple}")
            };
            if !lowered[index] || !names.insert(relative.clone()) {
                continue;
            }
            let id = ClassId::new(package.clone(), relative);
            self.local_classes
                .insert(std::ptr::from_ref(class), id.clone());
            self.local_simple_names
                .insert(id.clone(), simple.to_owned());
            if !key.is_empty() {
                let owner = ClassId::new(package.clone(), scope.clone());
                self.lambda_scopes.insert(
                    id.clone(),
                    LambdaScope {
                        key,
                        owner,
                        method: function_name.clone(),
                    },
                );
            }
            self.add_class(file, class, id, None);
        }
    }

    /// The local classes declared in the same function body as a local class, by id, in name order (the
    /// classes of one function share its owner prefix, `P2Kt$g.O` and `P2Kt$g.S`). A local class's
    /// header names them, so a supertype that is another local class resolves (row 15h258b).
    pub fn local_siblings(&self, id: &ClassId) -> Vec<ClassId> {
        if !self.local_simple_names.contains_key(id) {
            return Vec::new();
        }
        let Some((owner, _)) = id.relative.rsplit_once('.') else {
            return Vec::new();
        };
        let mut siblings: Vec<ClassId> = self
            .local_classes
            .values()
            .filter(|sibling| {
                sibling.package == id.package
                    && sibling
                        .relative
                        .rsplit_once('.')
                        .is_some_and(|(prefix, _)| prefix == owner)
            })
            .cloned()
            .collect();
        siblings.sort_by(|a, b| a.relative.cmp(&b.relative));
        siblings
    }

    /// The ids of the local classes declared directly in a function's block body.
    pub fn local_class_ids(&self, function: &FunctionDeclaration) -> Vec<ClassId> {
        let Some(FunctionBody::Block(block)) = &function.body else {
            return Vec::new();
        };
        block
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::Declaration(Declaration::Class(class)) => self
                    .local_classes
                    .get(&std::ptr::from_ref(class.as_ref()))
                    .cloned(),
                _ => None,
            })
            .collect()
    }

    /// The simple name of a source class: its local name for a local class, else its short name.
    pub fn simple_name<'b>(&'b self, id: &'b ClassId) -> &'b str {
        self.local_simple_names
            .get(id)
            .map_or_else(|| id.short_name(), String::as_str)
    }

    fn add_class(
        &mut self,
        file: usize,
        declaration: &'a ClassDeclaration,
        id: ClassId,
        outer: Option<ClassId>,
    ) {
        if let Some(body) = &declaration.body {
            for member in &body.members {
                if let Member::Declaration(Declaration::Class(nested)) = member {
                    let nested_id = id.nested(class_name(nested));
                    self.add_class(file, nested, nested_id, Some(id.clone()));
                }
            }
        }
        self.classes.insert(
            id,
            SourceClass {
                file,
                declaration,
                outer,
            },
        );
    }

    /// The names of the classes nested directly in a source class.
    pub fn nested_names(&self, id: &ClassId) -> Vec<&'a str> {
        let Some(class) = self.classes.get(id) else {
            return Vec::new();
        };
        let Some(body) = &class.declaration.body else {
            return Vec::new();
        };
        body.members
            .iter()
            .filter_map(|member| match member {
                Member::Declaration(Declaration::Class(nested)) => Some(class_name(nested)),
                _ => None,
            })
            .collect()
    }

    /// The companion object of a source class, if it has one.
    pub fn companion(&self, id: &ClassId) -> Option<ClassId> {
        let class = self.classes.get(id)?;
        let body = class.declaration.body.as_ref()?;
        body.members.iter().find_map(|member| match member {
            Member::Declaration(Declaration::Class(nested))
                if nested.kind == ClassKind::Object && nested.modifiers.has("companion") =>
            {
                Some(id.nested(class_name(nested)))
            }
            _ => None,
        })
    }
}
