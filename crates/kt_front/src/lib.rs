//! The front end of the new pipeline (step 15g): the module's declarations, the classpath, and
//! resolution of the names the sources use.

pub mod captures;
pub mod check;
pub mod classpath;
pub mod deprecation;
pub mod fir;
pub mod java;
pub mod meta_annotation;
pub mod module;
pub mod names;
pub mod predefined;
pub mod relations;
pub mod report;
pub mod resolve;
pub mod session;
pub mod symbols;
pub mod types;

pub use classpath::Classpath;
pub use module::{SourceFile, SourceModule};
pub use names::ClassId;
pub use resolve::{Classifier, Resolver, Unresolved};
pub use session::{Session, TypeContext};
pub use types::{Type, TypeArg, TypeParamId, Variance};

#[cfg(test)]
mod tests;
