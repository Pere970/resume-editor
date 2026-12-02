//! Built-in templates, compiled into the binary.
//!
//! A template is a single Typst file. It imports `/lib.typ`, reads the view
//! model from `/data.json` and may use any icon in `/icons`. Adding a style
//! means dropping a new `.typ` file here and registering it in [`TEMPLATES`].

use serde::Serialize;

pub const DEFAULT_TEMPLATE: &str = "timeline";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip)]
    pub source: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "timeline",
        name: "Timeline",
        description: "Centered header, sidebar with details and skills, sections on a vertical timeline.",
        source: include_str!("../templates/timeline.typ"),
    },
    Template {
        id: "classic",
        name: "Classic",
        description: "Single column, left-aligned and ATS friendly, dates on the right.",
        source: include_str!("../templates/classic.typ"),
    },
    Template {
        id: "modern",
        name: "Modern",
        description: "Accent header band with photo, experience on the left, skills as chips on the right.",
        source: include_str!("../templates/modern.typ"),
    },
    Template {
        id: "compact",
        name: "Compact",
        description: "Dense single column with dates in a left gutter, built to fit a long career on one page.",
        source: include_str!("../templates/compact.typ"),
    },
    Template {
        id: "elegant",
        name: "Elegant",
        description: "Serif type, centered header and section titles between thin rules, for traditional roles.",
        source: include_str!("../templates/elegant.typ"),
    },
];

/// Files every template can access, as (virtual path, contents).
pub const SHARED_FILES: &[(&str, &[u8])] = &[
    ("/lib.typ", include_bytes!("../templates/lib.typ")),
    ("/icons/user.svg", include_bytes!("../templates/icons/user.svg")),
    ("/icons/briefcase.svg", include_bytes!("../templates/icons/briefcase.svg")),
    ("/icons/cap.svg", include_bytes!("../templates/icons/cap.svg")),
    ("/icons/badge.svg", include_bytes!("../templates/icons/badge.svg")),
    ("/icons/pin.svg", include_bytes!("../templates/icons/pin.svg")),
    ("/icons/phone.svg", include_bytes!("../templates/icons/phone.svg")),
    ("/icons/mail.svg", include_bytes!("../templates/icons/mail.svg")),
    ("/icons/link.svg", include_bytes!("../templates/icons/link.svg")),
    ("/icons/list.svg", include_bytes!("../templates/icons/list.svg")),
];

pub fn get(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

pub fn exists(id: &str) -> bool {
    get(id).is_some()
}
