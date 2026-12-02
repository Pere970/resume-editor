//! Resume data model and rendering.
//!
//! ```no_run
//! let mut resume: resume_core::Resume = serde_json::from_str("{}").unwrap();
//! resume.normalize();
//! let pdf = resume_core::render::compile(&resume, None).unwrap().pdf().unwrap();
//! # let _ = pdf;
//! ```

pub mod model;
pub mod render;
pub mod richtext;
pub mod templates;
pub mod view;
pub mod world;

pub use model::Resume;
pub use render::{compile, Document, Photo, RenderError};
