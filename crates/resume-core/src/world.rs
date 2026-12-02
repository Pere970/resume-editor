//! A self-contained, in-memory Typst world.
//!
//! Nothing is read from disk at render time: templates, icons and fonts are
//! embedded in the binary and the resume data/photo are injected per render.

use std::collections::HashMap;
use std::sync::LazyLock;

use chrono::{Datelike, Local, Utc};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/Oswald-Light.ttf"),
    include_bytes!("../fonts/Oswald-Regular.ttf"),
    include_bytes!("../fonts/Oswald-Medium.ttf"),
    include_bytes!("../fonts/SourceSans3-Regular.ttf"),
    include_bytes!("../fonts/SourceSans3-It.ttf"),
    include_bytes!("../fonts/SourceSans3-Semibold.ttf"),
    include_bytes!("../fonts/SourceSans3-SemiboldIt.ttf"),
    include_bytes!("../fonts/SourceSans3-Bold.ttf"),
    include_bytes!("../fonts/SourceSans3-BoldIt.ttf"),
];

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

static FONTS: LazyLock<Fonts> = LazyLock::new(|| {
    let fonts: Vec<Font> = BUNDLED_FONTS
        .iter()
        .copied()
        // Typst's own fonts act as a fallback for glyphs our fonts lack.
        .chain(typst_assets::fonts())
        .flat_map(|data| Font::iter(Bytes::new(data)))
        .collect();
    Fonts { book: LazyHash::new(FontBook::from_fonts(&fonts)), fonts }
});

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

/// Names of every font family available to templates.
pub fn font_families() -> Vec<String> {
    let mut names: Vec<String> = FONTS.book.families().map(|(name, _)| name.to_string()).collect();
    names.dedup();
    names
}

pub struct ResumeWorld {
    main: FileId,
    sources: HashMap<FileId, Source>,
    files: HashMap<FileId, Bytes>,
}

pub fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("static virtual paths are valid");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

impl ResumeWorld {
    /// `main` is the template source; `files` are extra virtual files
    /// (`/data.json`, `/photo.jpg`...) on top of the shared template files.
    pub fn new(main: &str, files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let main_id = file_id("/main.typ");
        let mut sources = HashMap::new();
        let mut binaries = HashMap::new();
        sources.insert(main_id, Source::new(main_id, main.to_string()));

        for (path, data) in crate::templates::SHARED_FILES {
            insert(&mut sources, &mut binaries, path, data.to_vec());
        }
        for (path, data) in files {
            insert(&mut sources, &mut binaries, &path, data);
        }
        Self { main: main_id, sources, files: binaries }
    }
}

fn insert(
    sources: &mut HashMap<FileId, Source>,
    files: &mut HashMap<FileId, Bytes>,
    path: &str,
    data: Vec<u8>,
) {
    let id = file_id(path);
    if path.ends_with(".typ") {
        let text = String::from_utf8(data).expect("templates are UTF-8");
        sources.insert(id, Source::new(id, text));
    } else {
        files.insert(id, Bytes::new(data));
    }
}

impl World for ResumeWorld {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.sources.get(&id).cloned().ok_or_else(|| not_found(id))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(source) = self.sources.get(&id) {
            return Ok(Bytes::from_string(source.clone()));
        }
        self.files.get(&id).cloned().ok_or_else(|| not_found(id))
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.fonts.get(index).cloned()
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let date = match offset {
            None => Local::now().date_naive(),
            Some(offset) => {
                let hours = offset.hours() as i64;
                (Utc::now() + chrono::Duration::hours(hours)).date_naive()
            }
        };
        Datetime::from_ymd(date.year(), date.month() as u8, date.day() as u8)
    }
}

fn not_found(id: FileId) -> FileError {
    FileError::NotFound(id.vpath().get_with_slash().into())
}
