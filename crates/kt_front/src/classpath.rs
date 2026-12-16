//! The classes and packages a compilation can see outside its sources: the standard library (with
//! its built-in classes, which have no class files), the jars of `-classpath`, and the JDK image.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use kt_jar::Jar;
use kt_jimage::JImage;
use kt_metadata::model::{MClass, MPackage, read_builtins_fragment, read_package_metadata};

use crate::names::ClassId;

const ACC_SYNTHETIC: u16 = 0x1000;

/// The members of one facade or multifile part: its JVM facade class and what it declares.
pub struct Facade {
    /// The class that holds the members at run time: the file facade, or the multifile facade of a
    /// part (`kotlin/collections/CollectionsKt` for `CollectionsKt__CollectionsKt`).
    pub facade: String,
    /// The class file the metadata was read from.
    pub part: String,
    pub members: MPackage,
    /// The methods of `part` as `(name, descriptor, synthetic)`. kotlinc makes a declaration
    /// deprecated with `hiddenSince` (`maxBy` of `_CollectionsJvm.kt`, hidden since 1.6) a synthetic
    /// JVM method, and resolution does not see it; its metadata still lists it.
    pub methods: Vec<(String, String, bool)>,
}

pub struct Classpath {
    /// The standard library first, then the jars of `-classpath`, in order.
    jars: Vec<Jar>,
    /// The entry names of each jar, for lookups by name.
    entries: Vec<HashSet<String>>,
    /// The packages (slash-separated) that hold a class in some jar.
    packages: HashSet<String>,
    jdk: Option<JImage>,
    /// The Java classes of the module's own `.java` sources, by internal name.
    java_sources: HashMap<String, kt_classfile::JavaClass>,
    /// The classes of the `.kotlin_builtins` files, such as `kotlin.String`.
    builtins: HashMap<ClassId, Rc<MClass>>,
    /// The package members of the `.kotlin_builtins` files, by package (dot-separated).
    builtin_packages: HashMap<String, Rc<MPackage>>,
    /// The facade and multifile-part classes of each Kotlin package (dot-separated), from the jars'
    /// `.kotlin_module` files: the jar's index and the class's internal name.
    package_parts: HashMap<String, Vec<(usize, String)>>,
    /// The facades of each package (dot-separated), read on first use.
    facades: RefCell<HashMap<String, Rc<Vec<Facade>>>>,
    /// Whether an inline library function copies a lambda parameter, by part, name and arity, read on first use.
    copying: RefCell<HashMap<String, bool>>,
    /// The class files of the jars and the JDK read as Java classes, by internal name, read on first
    /// use: a session asks for the same JDK classes again, and for each supertype of each one.
    java_classes: RefCell<HashMap<String, Option<Rc<kt_classfile::JavaClass>>>>,
}

/// Kotlin metadata kinds of classes whose metadata is a `Package`: a file facade and a multifile part.
const FILE_FACADE: i32 = 2;
const MULTIFILE_PART: i32 = 5;

/// A class name as metadata writes it (`kotlin/collections/Map.Entry`) as a class id.
pub fn class_id_of_metadata_name(name: &str) -> ClassId {
    match name.rsplit_once('/') {
        Some((package, relative)) => ClassId::new(package.replace('/', "."), relative),
        None => ClassId::new("", name),
    }
}

impl Classpath {
    /// Opens the standard library, the classpath jars and the JDK image (`<home>/lib/modules`).
    pub fn open(
        stdlib: Option<&Path>,
        classpath: &[PathBuf],
        jdk_home: Option<&Path>,
    ) -> Result<Self, String> {
        let mut jars = Vec::new();
        for path in stdlib
            .into_iter()
            .chain(classpath.iter().map(PathBuf::as_path))
        {
            jars.push(Jar::open(path).map_err(|error| format!("{}: {error}", path.display()))?);
        }
        let mut entries = Vec::with_capacity(jars.len());
        let mut packages = HashSet::new();
        let mut builtins = HashMap::new();
        let mut builtin_packages = HashMap::new();
        let mut package_parts: HashMap<String, Vec<(usize, String)>> = HashMap::new();
        for (jar_index, jar) in jars.iter().enumerate() {
            let names: HashSet<String> = jar.names().map(str::to_owned).collect();
            for name in &names {
                if let Some(class) = name.strip_suffix(".class")
                    && let Some((package, _)) = class.rsplit_once('/')
                {
                    packages.insert(package.to_owned());
                }
                if name.starts_with("META-INF/") && name.ends_with(".kotlin_module") {
                    let bytes = read_entry(jar, name)?;
                    for (package, classes) in kt_metadata::read_module_package_parts(&bytes)
                        .map_err(|error| format!("{name}: {error}"))?
                    {
                        let parts = package_parts.entry(package.clone()).or_default();
                        parts.extend(classes.into_iter().map(|class| (jar_index, class)));
                        packages.insert(package.replace('.', "/"));
                    }
                }
                if name.ends_with(".kotlin_builtins") {
                    let bytes = read_entry(jar, name)?;
                    let (classes, members) = read_builtins_fragment(&bytes)
                        .map_err(|error| format!("{name}: {error}"))?;
                    let package = name
                        .rsplit_once('/')
                        .map(|(package, _)| package.replace('/', "."))
                        .unwrap_or_default();
                    builtin_packages.insert(package, Rc::new(members));
                    for class in classes {
                        let id = class_id_of_metadata_name(&class.name);
                        packages.insert(id.package.replace('.', "/"));
                        builtins.insert(id, Rc::new(class));
                    }
                }
            }
            entries.push(names);
        }
        let jdk = match jdk_home {
            Some(home) => Some(JImage::open(&home.join("lib/modules"))?),
            None => None,
        };
        Ok(Classpath {
            jars,
            entries,
            packages,
            jdk,
            java_sources: HashMap::new(),
            builtins,
            builtin_packages,
            package_parts,
            facades: RefCell::new(HashMap::new()),
            copying: RefCell::new(HashMap::new()),
            java_classes: RefCell::new(HashMap::new()),
        })
    }

    /// Adds the classes declared by the module's Java sources, which Kotlin sources can use.
    pub fn add_java_sources(&mut self, classes: Vec<kt_classfile::JavaClass>) {
        for class in classes {
            if let Some((package, _)) = class.name.rsplit_once('/') {
                self.packages.insert(package.to_owned());
            }
            self.java_sources.insert(class.name.clone(), class);
        }
    }

    /// A class of the module's Java sources, by internal name.
    pub fn java_source(&self, internal: &str) -> Option<&kt_classfile::JavaClass> {
        self.java_sources.get(internal)
    }

    /// Whether a library declares this class: a class file in a jar or the JDK, or a built-in class.
    pub fn has_class(&self, id: &ClassId) -> bool {
        if self.builtins.contains_key(id) {
            return true;
        }
        let internal = id.internal_name();
        if self.java_sources.contains_key(&internal) {
            return true;
        }
        let file = format!("{internal}.class");
        self.entries.iter().any(|names| names.contains(&file))
            || self.jdk.as_ref().is_some_and(|jdk| jdk.contains(&internal))
    }

    /// Whether this is a built-in class (declared in a `.kotlin_builtins` file).
    pub fn is_builtin(&self, id: &ClassId) -> bool {
        self.builtins.contains_key(id)
    }

    /// The metadata of a built-in class.
    pub fn builtin_class(&self, id: &ClassId) -> Option<Rc<MClass>> {
        self.builtins.get(id).cloned()
    }

    /// The package members of a built-in package, such as `kotlin`.
    pub fn builtin_package(&self, package: &str) -> Option<Rc<MPackage>> {
        self.builtin_packages.get(package).cloned()
    }

    /// The bytes of a class file by its internal name, from the jars or the JDK.
    pub fn class_file(&self, internal: &str) -> Result<Option<Vec<u8>>, String> {
        let file = format!("{internal}.class");
        for (jar, names) in self.jars.iter().zip(&self.entries) {
            if names.contains(&file) {
                return Ok(Some(read_entry(jar, &file)?));
            }
        }
        match &self.jdk {
            Some(jdk) => jdk.read_class(internal),
            None => Ok(None),
        }
    }

    /// The class file of a class by its internal name, read as a Java class (`read_java_class`),
    /// once per classpath.
    pub fn java_class_file(
        &self,
        internal: &str,
    ) -> Result<Option<Rc<kt_classfile::JavaClass>>, String> {
        if let Some(found) = self.java_classes.borrow().get(internal) {
            return Ok(found.clone());
        }
        let class = match self.class_file(internal)? {
            Some(bytes) => Some(Rc::new(
                kt_classfile::read_java_class(&bytes)
                    .map_err(|error| format!("{internal}: {error}"))?,
            )),
            None => None,
        };
        self.java_classes
            .borrow_mut()
            .insert(internal.to_owned(), class.clone());
        Ok(class)
    }

    /// Whether a library has a class in this package (dot-separated).
    pub fn has_package(&self, package: &str) -> bool {
        let slashed = package.replace('.', "/");
        self.packages.contains(&slashed)
            || self
                .jdk
                .as_ref()
                .is_some_and(|jdk| jdk.has_package(&slashed))
    }

    /// Whether a library declares a typealias `name` in this package (dot-separated).
    pub fn has_typealias(&self, package: &str, name: &str) -> Result<bool, String> {
        Ok(self.facades(package)?.iter().any(|facade| {
            facade
                .members
                .typealiases
                .iter()
                .any(|alias| alias.name == name)
        }))
    }

    /// Whether a library declares a top-level function or property `name` in this package.
    pub fn has_callable(&self, package: &str, name: &str) -> Result<bool, String> {
        if let Some(members) = self.builtin_packages.get(package)
            && (members.functions.iter().any(|f| f.name == name)
                || members.properties.iter().any(|p| p.name == name))
        {
            return Ok(true);
        }
        Ok(self.facades(package)?.iter().any(|facade| {
            facade.members.functions.iter().any(|f| f.name == name)
                || facade.members.properties.iter().any(|p| p.name == name)
        }))
    }

    /// Whether the inline library function `function` hands its lambda argument `index` to an anonymous
    /// object it makes, so kotlinc regenerates the object in the caller with the lambda inside it, and
    /// the lambda's captured `var`s are read through `Ref` cells there (`groupingBy`). Read from the
    /// function's body in its multifile part's class file.
    // Kotlin: compiler/backend/src/org/jetbrains/kotlin/codegen/inline/AnonymousObjectTransformer.kt:extractParametersMappingAndPatchConstructor
    // (derived from kotlinc output: `groupingBy` is `aload_1; invokespecial CollectionsKt___CollectionsKt$groupingBy$1.<init>`).
    pub fn copies_lambda(
        &self,
        function: &crate::symbols::FunctionSymbol<'_>,
        index: usize,
    ) -> bool {
        let Some(part) = function.flags.body_class.as_deref() else {
            return false;
        };
        let name = function
            .jvm_name
            .clone()
            .unwrap_or_else(|| function.name.clone());
        let receiver = usize::from(function.receiver.is_some());
        let count = function.params.len() + receiver;
        let position = index + receiver;
        let key = format!("{part}.{name}/{count}/{position}");
        if let Some(known) = self.copying.borrow().get(&key) {
            return *known;
        }
        let copies = match self.class_file(part) {
            Ok(Some(bytes)) => copies_lambda_in(&bytes, &name, count, position),
            _ => false,
        };
        self.copying.borrow_mut().insert(key, copies);
        copies
    }

    /// The facades and multifile parts of a package, as its `.kotlin_module` entries list them
    /// (they may live in another JVM package, as `@file:JvmPackageName` allows).
    pub fn facades(&self, package: &str) -> Result<Rc<Vec<Facade>>, String> {
        if let Some(facades) = self.facades.borrow().get(package) {
            return Ok(Rc::clone(facades));
        }
        let mut facades = Vec::new();
        for (jar, class) in self.package_parts.get(package).into_iter().flatten() {
            let Some(bytes) = self.jars[*jar]
                .read(&format!("{class}.class"))
                .map_err(|error| error.to_string())?
            else {
                continue;
            };
            let Some(metadata) = kt_classfile::read_kotlin_metadata(&bytes)? else {
                continue;
            };
            let facade = match metadata.kind {
                FILE_FACADE => class.clone(),
                MULTIFILE_PART => match &metadata.extra_string {
                    Some(facade) => facade.clone(),
                    None => continue,
                },
                _ => continue,
            };
            let members = read_package_metadata(&metadata.data1, &metadata.data2)
                .map_err(|error| format!("{class}: {error}"))?;
            // Derived from kotlinc output: a declaration deprecated with `hiddenSince` is an `ACC_SYNTHETIC`
            // JVM method in the stdlib (`CollectionsKt___CollectionsJvmKt.maxBy`, hidden since 1.6), and
            // `@InlineOnly` functions are synthetic too (`filterIsInstance`).
            let methods = kt_classfile::read_java_class(&bytes)
                .map_err(|error| format!("{class}: {error}"))?
                .methods
                .into_iter()
                .map(|method| {
                    let synthetic = method.access & ACC_SYNTHETIC != 0;
                    (method.name, method.descriptor, synthetic)
                })
                .collect();
            facades.push(Facade {
                facade,
                part: class.clone(),
                members,
                methods,
            });
        }
        let facades = Rc::new(facades);
        self.facades
            .borrow_mut()
            .insert(package.to_owned(), Rc::clone(&facades));
        Ok(facades)
    }
}

fn read_entry(jar: &Jar, name: &str) -> Result<Vec<u8>, String> {
    jar.read(name)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{name}: missing"))
}

/// Whether a method of `bytes` named `name` with `count` parameters hands its function parameter at
/// `position` to an anonymous object: `aload p; invokespecial C.<init>` with `C` anonymous.
fn copies_lambda_in(bytes: &[u8], name: &str, count: usize, position: usize) -> bool {
    let Ok(class) = kt_classfile::read_class(bytes) else {
        return false;
    };
    class
        .methods
        .iter()
        .filter(|method| method.name == name)
        .filter_map(|method| {
            let slots = parameter_slots(&method.descriptor);
            let (slot, parameter) = slots.get(position)?;
            (slots.len() == count && parameter.starts_with("Lkotlin/jvm/functions/Function"))
                .then_some((method, *slot))
        })
        .any(|(method, slot)| {
            let Ok(Some(code)) = kt_classfile::read_method_code(bytes, name, &method.descriptor)
            else {
                return false;
            };
            let ops: Vec<&kt_classfile::Op> = code.instructions.iter().map(|i| &i.op).collect();
            ops.iter().enumerate().any(|(index, op)| {
                matches!(op, kt_classfile::Op::Load(ALOAD, s) if u32::from(*s) == slot)
                    && ops[index + 1..]
                        .iter()
                        .find(|next| !matches!(next, kt_classfile::Op::Load(..)))
                        .is_some_and(|next| {
                            matches!(next,
                            kt_classfile::Op::Invoke(INVOKESPECIAL, member)
                                if member.name == "<init>" && is_anonymous_class(&member.owner))
                        })
            })
        })
}

const ALOAD: u8 = 0x19;
const INVOKESPECIAL: u8 = 0xb7;

/// The parameters of a method descriptor as `(slot, descriptor)`, for a static method.
fn parameter_slots(descriptor: &str) -> Vec<(u32, String)> {
    let mut parameters = Vec::new();
    let mut chars = descriptor
        .strip_prefix('(')
        .unwrap_or("")
        .chars()
        .peekable();
    let mut slot = 0;
    while let Some(&first) = chars.peek() {
        if first == ')' {
            break;
        }
        let mut text = String::new();
        while chars.peek() == Some(&'[') {
            text.push(chars.next().unwrap_or('['));
        }
        match chars.next() {
            Some('L') => {
                text.push('L');
                for c in chars.by_ref() {
                    text.push(c);
                    if c == ';' {
                        break;
                    }
                }
            }
            Some(c) => text.push(c),
            None => break,
        }
        let wide = text == "J" || text == "D";
        parameters.push((slot, text));
        slot += if wide { 2 } else { 1 };
    }
    parameters
}

/// Whether an internal class name is an anonymous class (`Outer$groupingBy$1`).
fn is_anonymous_class(internal: &str) -> bool {
    internal
        .rsplit_once('$')
        .is_some_and(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}
