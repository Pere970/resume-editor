//! Storage, HTTP API and MCP server shared by the CLI and the desktop app.

pub mod mcp;
pub mod server;
pub mod store;

use std::path::PathBuf;

use anyhow::{Context, Result};
use resume_core::Resume;

pub use store::Store;

/// The per-user data directory, unless overridden with `RESUME_EDITOR_DATA`.
pub fn default_data_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("RESUME_EDITOR_DATA").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let base = dirs::data_dir().context("could not determine the OS data directory; pass --data-dir")?;
    Ok(base.join("resume-editor"))
}

/// A safe download file name such as `Jane_Doe_CV`.
pub fn file_stem(resume: &Resume) -> String {
    let base = if resume.full_name().is_empty() { resume.name.clone() } else { resume.full_name() };
    let cleaned = base
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if cleaned.is_empty() { "resume".into() } else { format!("{cleaned}_CV") }
}

/// Render a stored resume to PDF bytes.
pub fn render_pdf(store: &Store, id: &str) -> Result<(Resume, Vec<u8>)> {
    let resume = store.get(id)?;
    let photo = store.photo(id)?;
    let pdf = resume_core::compile(&resume, photo.as_ref())?.pdf()?;
    Ok((resume, pdf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_stems() {
        let mut r = Resume::default();
        r.personal.first_name = "Jane Mary".into();
        r.personal.last_name = "Doe-Smith".into();
        assert_eq!(file_stem(&r), "Jane_Mary_Doe_Smith_CV");
        assert_eq!(file_stem(&Resume { name: "".into(), ..Default::default() }), "resume");
    }
}
