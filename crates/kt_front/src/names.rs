//! Names of classes as the front end uses them.

/// A class by its package and its name inside the package, both dot-separated: `kotlin.collections`
/// and `Map.Entry` (FIR's `ClassId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClassId {
    pub package: String,
    pub relative: String,
}

impl ClassId {
    pub fn new(package: impl Into<String>, relative: impl Into<String>) -> Self {
        ClassId {
            package: package.into(),
            relative: relative.into(),
        }
    }

    /// The class nested in this one under `name`.
    pub fn nested(&self, name: &str) -> ClassId {
        ClassId::new(self.package.clone(), format!("{}.{name}", self.relative))
    }

    /// The JVM internal name of the class file: `kotlin/collections/Map$Entry`.
    pub fn internal_name(&self) -> String {
        let relative = self.relative.replace('.', "$");
        if self.package.is_empty() {
            relative
        } else {
            format!("{}/{relative}", self.package.replace('.', "/"))
        }
    }

    /// The fully qualified name: `kotlin.collections.Map.Entry`.
    pub fn fq_name(&self) -> String {
        if self.package.is_empty() {
            self.relative.clone()
        } else {
            format!("{}.{}", self.package, self.relative)
        }
    }

    /// The simple name: `Entry` for `Map.Entry`.
    pub fn short_name(&self) -> &str {
        self.relative.rsplit('.').next().unwrap_or(&self.relative)
    }
}

impl std::fmt::Display for ClassId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.fq_name())
    }
}
