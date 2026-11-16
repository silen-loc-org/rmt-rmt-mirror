//! A port of the writer side of ASM 9.6, the bytecode library kotlinc writes class files with
//! (`ClassWriter` with `COMPUTE_FRAMES | COMPUTE_MAXS`), so that rmt's class files are built the
//! way kotlinc's are.
//!
//! The modules follow ASM's classes: `bytes` (ByteVector), `symbols` (SymbolTable), `label`,
//! `frame` (Frame), `method` (MethodWriter), `annotation` (AnnotationWriter), `class` (ClassWriter),
//! `tree` (the node model) and `reader` (class file to nodes).

pub mod annotation;
pub mod bytes;
pub mod class;
pub mod descriptor;
pub mod frame;
pub mod label;
pub mod method;
pub mod opcodes;
pub mod reader;
pub mod symbols;
pub mod tree;

#[cfg(test)]
mod tests;
