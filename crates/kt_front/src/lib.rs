//! The front end of the new pipeline (step 15g): the module's declarations, the classpath, and
//! resolution of the names the sources use.

pub mod classpath;
pub mod module;
pub mod names;
pub mod resolve;

pub use classpath::Classpath;
pub use module::{SourceFile, SourceModule};
pub use names::ClassId;
pub use resolve::{Classifier, Resolver, Unresolved};

#[cfg(test)]
mod tests;
