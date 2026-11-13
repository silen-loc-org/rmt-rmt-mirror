//! The classes and packages a compilation can see outside its sources: the standard library (with
//! its built-in classes, which have no class files), the jars of `-classpath`, and the JDK image.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use kt_jar::Jar;
use kt_jimage::JImage;

use crate::names::ClassId;

pub struct Classpath {
    /// The standard library first, then the jars of `-classpath`, in order.
    jars: Vec<Jar>,
    /// The entry names of each jar, for lookups by name.
    entries: Vec<HashSet<String>>,
    /// The packages (slash-separated) that hold a class in some jar.
    packages: HashSet<String>,
    jdk: Option<JImage>,
    /// The classes of the `.kotlin_builtins` files, such as `kotlin.String` or `kotlin.collections.List`.
    builtins: HashSet<ClassId>,
    /// The top-level functions and properties of the built-in packages, by package (dot-separated).
    builtin_callables: HashSet<(String, String)>,
    /// The facade and multifile-part classes of each Kotlin package (dot-separated), from the jars'
    /// `.kotlin_module` files: the jar's index and the class's internal name.
    package_parts: HashMap<String, Vec<(usize, String)>>,
    /// The members of each package (dot-separated), read from its facades on first use.
    package_members: RefCell<HashMap<String, Rc<PackageMembers>>>,
}

/// The top-level names a package declares in library facades.
#[derive(Default)]
struct PackageMembers {
    callables: HashSet<String>,
    typealiases: HashSet<String>,
}

/// Kotlin metadata kinds of classes whose metadata is a `Package`: a file facade and a multifile part.
const FILE_FACADE: i32 = 2;
const MULTIFILE_PART: i32 = 5;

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
        let mut builtins = HashSet::new();
        let mut builtin_callables = HashSet::new();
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
                    let bytes = jar
                        .read(name)
                        .map_err(|error| error.to_string())?
                        .ok_or_else(|| format!("{name}: missing"))?;
                    for (package, classes) in kt_metadata::read_module_package_parts(&bytes)
                        .map_err(|error| format!("{name}: {error}"))?
                    {
                        let parts = package_parts.entry(package.clone()).or_default();
                        parts.extend(classes.into_iter().map(|class| (jar_index, class)));
                        packages.insert(package.replace('.', "/"));
                    }
                }
                if name.ends_with(".kotlin_builtins") {
                    let bytes = jar
                        .read(name)
                        .map_err(|error| error.to_string())?
                        .ok_or_else(|| format!("{name}: missing"))?;
                    let declared = kt_metadata::read_builtins(&bytes)
                        .map_err(|error| format!("{name}: {error}"))?;
                    let package = name
                        .rsplit_once('/')
                        .map(|(package, _)| package.replace('/', "."))
                        .unwrap_or_default();
                    for callable in declared.callables {
                        builtin_callables.insert((package.clone(), callable));
                    }
                    for class in declared.classes {
                        packages.insert(class.package.replace('.', "/"));
                        builtins.insert(ClassId::new(class.package, class.relative_name));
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
            builtins,
            builtin_callables,
            package_parts,
            package_members: RefCell::new(HashMap::new()),
        })
    }

    /// Whether a library declares this class: a class file in a jar or the JDK, or a built-in class.
    pub fn has_class(&self, id: &ClassId) -> bool {
        if self.builtins.contains(id) {
            return true;
        }
        let internal = id.internal_name();
        let file = format!("{internal}.class");
        self.entries.iter().any(|names| names.contains(&file))
            || self.jdk.as_ref().is_some_and(|jdk| jdk.contains(&internal))
    }

    /// Whether this is a built-in class (declared in a `.kotlin_builtins` file).
    pub fn is_builtin(&self, id: &ClassId) -> bool {
        self.builtins.contains(id)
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
        Ok(self.package_members(package)?.typealiases.contains(name))
    }

    /// Whether a library declares a top-level function or property `name` in this package.
    pub fn has_callable(&self, package: &str, name: &str) -> Result<bool, String> {
        if self
            .builtin_callables
            .contains(&(package.to_owned(), name.to_owned()))
        {
            return Ok(true);
        }
        Ok(self.package_members(package)?.callables.contains(name))
    }

    /// The members of a package, read from the facades and multifile parts its `.kotlin_module`
    /// entries list (which may live in another JVM package, as `@file:JvmPackageName` allows).
    fn package_members(&self, package: &str) -> Result<Rc<PackageMembers>, String> {
        if let Some(members) = self.package_members.borrow().get(package) {
            return Ok(Rc::clone(members));
        }
        let mut members = PackageMembers::default();
        for (jar, class) in self.package_parts.get(package).into_iter().flatten() {
            let entry = format!("{class}.class");
            let Some(bytes) = self.jars[*jar]
                .read(&entry)
                .map_err(|error| error.to_string())?
            else {
                continue;
            };
            let Some(metadata) = kt_classfile::read_kotlin_metadata(&bytes)? else {
                continue;
            };
            if metadata.kind == FILE_FACADE || metadata.kind == MULTIFILE_PART {
                let names =
                    kt_metadata::read_package_member_names(&metadata.data1, &metadata.data2)?;
                members.callables.extend(names.callables);
                members.typealiases.extend(names.typealiases);
            }
        }
        let members = Rc::new(members);
        self.package_members
            .borrow_mut()
            .insert(package.to_owned(), Rc::clone(&members));
        Ok(members)
    }
}
