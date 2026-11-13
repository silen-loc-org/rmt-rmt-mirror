//! The Kotlin standard library as a source of declarations. Functions are read from the class
//! files of a kotlin-stdlib jar: a package's file facades and multifile parts carry their
//! signatures in `kotlin.Metadata`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use kt_classfile::{ClassInfo, read_class, read_kotlin_metadata};
use kt_jar::Jar;
use kt_jimage::JImage;
use kt_metadata::{PackageFunction, read_package_functions};

/// A top-level function of the library and the JVM class that holds its bytecode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryFunction {
    /// JVM internal name of the facade, such as `kotlin/text/StringsKt`. Calls are `invokestatic`
    /// on it.
    pub owner: String,
    /// JVM internal name of the class that holds the function's bytecode: the facade itself, or
    /// the multifile part that declares it, such as `kotlin/collections/CollectionsKt___CollectionsKt`.
    pub part: String,
    pub function: PackageFunction,
}

/// The index of one package: its top-level functions by name.
type PackageIndex = Rc<HashMap<String, Vec<LibraryFunction>>>;

pub struct Library {
    jar: Jar,
    packages: RefCell<HashMap<String, PackageIndex>>,
}

impl Library {
    pub fn open(path: &Path) -> Result<Self, String> {
        let jar = Jar::open(path).map_err(|e| e.to_string())?;
        Ok(Self {
            jar,
            packages: RefCell::new(HashMap::new()),
        })
    }

    /// The bytes of a class of the library, such as the multifile part `kotlin/text/StringsKt__StringsKt`.
    pub fn class_bytes(&self, class: &str) -> Result<Option<Vec<u8>>, String> {
        self.jar
            .read(&format!("{class}.class"))
            .map_err(|e| e.to_string())
    }

    /// The top-level functions named `name` in `package`, such as `kotlin/text`. The package is
    /// read on first use.
    pub fn functions(&self, package: &str, name: &str) -> Result<Vec<LibraryFunction>, String> {
        let index = self.package(package)?;
        Ok(index.get(name).cloned().unwrap_or_default())
    }

    fn package(&self, package: &str) -> Result<PackageIndex, String> {
        if let Some(index) = self.packages.borrow().get(package) {
            return Ok(Rc::clone(index));
        }
        let index = Rc::new(self.build_package(package)?);
        self.packages
            .borrow_mut()
            .insert(package.to_owned(), Rc::clone(&index));
        Ok(index)
    }

    fn build_package(
        &self,
        package: &str,
    ) -> Result<HashMap<String, Vec<LibraryFunction>>, String> {
        let prefix = format!("{package}/");
        let classes: Vec<String> = self
            .jar
            .names()
            .filter(|name| {
                name.strip_prefix(&prefix)
                    .is_some_and(|rest| rest.ends_with(".class") && !rest.contains('/'))
            })
            .map(str::to_owned)
            .collect();
        let mut index: HashMap<String, Vec<LibraryFunction>> = HashMap::new();
        for class in classes {
            let bytes = self
                .jar
                .read(&class)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("{class} vanished from the jar"))?;
            let Some(metadata) =
                read_kotlin_metadata(&bytes).map_err(|e| format!("{class}: {e}"))?
            else {
                continue;
            };
            // A file facade declares its own functions. A multifile part declares them for the
            // facade named in `xs`, which is the class that the callers invoke.
            let owner = match metadata.kind {
                2 => class.trim_end_matches(".class").to_owned(),
                5 => metadata
                    .extra_string
                    .clone()
                    .ok_or_else(|| format!("{class}: multifile part without a facade"))?,
                _ => continue,
            };
            let functions = read_package_functions(&metadata.data1, &metadata.data2)
                .map_err(|e| format!("{class}: {e}"))?;
            for function in functions {
                index
                    .entry(function.name.clone())
                    .or_default()
                    .push(LibraryFunction {
                        owner: owner.clone(),
                        part: class.trim_end_matches(".class").to_owned(),
                        function,
                    });
            }
        }
        Ok(index)
    }
}

/// The JDK's classes, read from its module image on demand.
pub struct Jdk {
    image: JImage,
    classes: RefCell<HashMap<String, Option<Rc<ClassInfo>>>>,
}

impl Jdk {
    /// Opens the JDK at `home`, which holds `lib/modules`.
    pub fn open(home: &Path) -> Result<Self, String> {
        let image = JImage::open(&home.join("lib/modules"))?;
        Ok(Self {
            image,
            classes: RefCell::new(HashMap::new()),
        })
    }

    /// The class with this internal name, such as `java/lang/Math`, or `None` if the JDK has none.
    pub fn class(&self, internal_name: &str) -> Result<Option<Rc<ClassInfo>>, String> {
        if let Some(class) = self.classes.borrow().get(internal_name) {
            return Ok(class.clone());
        }
        let class = match self.image.read_class(internal_name)? {
            Some(bytes) => Some(Rc::new(
                read_class(&bytes).map_err(|e| format!("{internal_name}: {e}"))?,
            )),
            None => None,
        };
        self.classes
            .borrow_mut()
            .insert(internal_name.to_owned(), class.clone());
        Ok(class)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Jdk, Library};

    /// The stdlib of the pinned kotlinc, when the test runs under `mise` (which puts it on PATH).
    fn stdlib() -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|dir| dir.join("kotlinc"))
            .find(|candidate| candidate.is_file())
            .and_then(|kotlinc| std::fs::canonicalize(kotlinc).ok())
            .and_then(|kotlinc| Some(kotlinc.parent()?.parent()?.join("lib/kotlin-stdlib.jar")))
            .filter(|jar| jar.is_file())
    }

    #[test]
    fn finds_the_string_extension_repeat() {
        let Some(jar) = stdlib() else {
            eprintln!("kotlin-stdlib not found on PATH; skipping");
            return;
        };
        let library = Library::open(&jar).unwrap();
        let functions = library.functions("kotlin/text", "repeat").unwrap();
        let repeat = functions
            .iter()
            .find(|f| f.function.receiver.is_some())
            .expect("repeat has a receiver");
        assert_eq!(repeat.owner, "kotlin/text/StringsKt");
        assert_eq!(
            repeat
                .function
                .receiver
                .as_ref()
                .unwrap()
                .class_name
                .as_deref(),
            Some("kotlin/CharSequence")
        );
        assert_eq!(repeat.function.parameters.len(), 1);
        assert_eq!(
            repeat.function.return_type.class_name.as_deref(),
            Some("kotlin/String")
        );
    }

    #[test]
    fn finds_jdk_static_methods() {
        let Some(home) = std::env::var_os("JAVA_HOME") else {
            eprintln!("JAVA_HOME not set; skipping");
            return;
        };
        let jdk = Jdk::open(&PathBuf::from(home)).unwrap();
        let math = jdk.class("java/lang/Math").unwrap().expect("Math exists");
        assert_eq!(math.name, "java/lang/Math");
        assert!(
            math.methods
                .iter()
                .any(|m| m.name == "max" && m.descriptor == "(II)I")
        );
        assert!(jdk.class("no/such/Class").unwrap().is_none());
    }
}

#[cfg(test)]
mod inline_body_tests {
    use super::Library;
    use kt_classfile::{Op, read_method_code};

    /// Reads the body of `Iterable.all` from the stdlib named by `RMT_STDLIB`.
    #[test]
    fn reads_the_inline_body_of_iterable_all() {
        let Some(path) = std::env::var_os("RMT_STDLIB") else {
            return;
        };
        let library = Library::open(std::path::Path::new(&path)).expect("a jar");
        let functions = library
            .functions("kotlin/collections", "all")
            .expect("an index");
        let all = functions
            .iter()
            .find(|candidate| {
                candidate.function.flags & kt_metadata::FUNCTION_FLAG_INLINE != 0
                    && candidate
                        .function
                        .receiver
                        .as_ref()
                        .and_then(|receiver| receiver.class_name.as_deref())
                        == Some("kotlin/collections/Iterable")
            })
            .expect("the inline all");
        let bytes = library
            .class_bytes(&all.part)
            .expect("readable")
            .expect("the part class");
        let code = read_method_code(
            &bytes,
            "all",
            "(Ljava/lang/Iterable;Lkotlin/jvm/functions/Function1;)Z",
        )
        .expect("decoded")
        .expect("all has code");
        assert_eq!(all.part, "kotlin/collections/CollectionsKt___CollectionsKt");
        assert!(matches!(
            code.instructions.last().map(|i| &i.op),
            Some(Op::Simple(0xac))
        ));
        let names: Vec<&str> = code.locals.iter().map(|l| l.name.as_str()).collect();
        assert!(names.contains(&"element"), "{names:?}");
    }
}
