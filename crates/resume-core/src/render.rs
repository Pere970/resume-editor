//! Compile a resume to PDF, SVG or PNG.

use typst::foundations::Smart;
use typst::layout::Abs;
use typst_layout::PagedDocument;

use crate::model::Resume;
use crate::templates;
use crate::view;
use crate::world::ResumeWorld;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("unknown template `{0}`")]
    UnknownTemplate(String),
    #[error("typesetting failed: {}", .0.join("; "))]
    Typst(Vec<String>),
    #[error("export failed: {0}")]
    Export(String),
}

/// An image to embed (the profile photo).
#[derive(Debug, Clone)]
pub struct Photo {
    pub bytes: Vec<u8>,
    /// Lower-case file extension: `jpg`, `png`, `webp`, `gif` or `svg`.
    pub extension: String,
}

impl Photo {
    pub fn from_file_name(name: &str, bytes: Vec<u8>) -> Self {
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        let extension = if extension == "jpeg" { "jpg".into() } else { extension };
        Self { bytes, extension }
    }
}

/// A laid-out resume, ready to export in any format.
pub struct Document {
    doc: PagedDocument,
    ident: String,
}

impl Document {
    pub fn page_count(&self) -> usize {
        self.doc.pages().len()
    }

    pub fn pdf(&self) -> Result<Vec<u8>, RenderError> {
        let options = typst_pdf::PdfOptions {
            ident: Smart::Custom(self.ident.clone()),
            creator: Smart::Custom(Some("resume-editor".into())),
            ..Default::default()
        };
        typst_pdf::pdf(&self.doc, &options).map_err(|e| {
            RenderError::Export(e.iter().map(|d| d.message.to_string()).collect::<Vec<_>>().join("; "))
        })
    }

    /// One standalone SVG document per page.
    pub fn svg_pages(&self) -> Vec<String> {
        let options = typst_svg::SvgOptions::default();
        self.doc.pages().iter().map(|p| typst_svg::svg(p, &options)).collect()
    }

    /// One PNG per page at the given resolution (pixels per point; 2.0 ≈ 144 dpi).
    pub fn png_pages(&self, pixel_per_pt: f32) -> Result<Vec<Vec<u8>>, RenderError> {
        let options = typst_render::RenderOptions {
            pixel_per_pt: (pixel_per_pt as f64).into(),
            ..Default::default()
        };
        self.doc
            .pages()
            .iter()
            .map(|p| {
                typst_render::render(p, &options)
                    .encode_png()
                    .map_err(|e| RenderError::Export(e.to_string()))
            })
            .collect()
    }

    /// Height of the first page in points (useful for thumbnails).
    pub fn page_height_pt(&self) -> f64 {
        self.doc.pages().first().map(|p| p.frame.height()).unwrap_or(Abs::zero()).to_pt()
    }
}

/// Lay out `resume` with its template.
pub fn compile(resume: &Resume, photo: Option<&Photo>) -> Result<Document, RenderError> {
    let template = templates::get(&resume.template)
        .ok_or_else(|| RenderError::UnknownTemplate(resume.template.clone()))?;

    let mut files = Vec::new();
    let photo_path = match photo {
        Some(photo) if resume.settings.show_photo && !photo.bytes.is_empty() => {
            let path = format!("/photo.{}", photo.extension);
            files.push((path.clone(), photo.bytes.clone()));
            Some(path)
        }
        _ => None,
    };

    let view = view::build(resume, photo_path);
    let json = serde_json::to_vec(&view).expect("view model serializes");
    files.push(("/data.json".to_string(), json));

    let world = ResumeWorld::new(template.source, files);
    let result = typst::compile::<PagedDocument>(&world);
    // Keep Typst's memoization cache bounded in long-running processes.
    typst::comemo::evict(30);

    let doc = result.output.map_err(|errors| {
        RenderError::Typst(
            errors
                .iter()
                .map(|e| {
                    let mut msg = e.message.to_string();
                    for hint in &e.hints {
                        msg.push_str(&format!(" (hint: {})", hint.v));
                    }
                    msg
                })
                .collect(),
        )
    })?;

    let ident = if resume.id.is_empty() { "resume".to_string() } else { resume.id.clone() };
    Ok(Document { doc, ident })
}
