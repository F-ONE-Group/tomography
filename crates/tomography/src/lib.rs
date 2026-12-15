//! Tomography: check a codebase against a map of the architecture it should have.
//!
//! A map says which modules exist, what each may use, and how their parts are named. The engine
//! reads source text, never running it, and reports where the code and the map differ.

pub mod complexity;
pub mod facts;
pub mod facts_document;
pub mod lang;
pub mod map;
pub mod measurements;
pub mod patterns;
pub mod project;
pub mod reflect;
pub mod schemas;
pub mod value;
