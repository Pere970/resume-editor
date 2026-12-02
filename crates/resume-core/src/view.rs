//! Turns a [`Resume`] into the JSON view model that templates consume.
//!
//! Templates receive ready-to-print data: dates are formatted, headings are
//! localized, rich text is parsed into blocks and empty sections are dropped.

use serde::Serialize;

use crate::model::{Entry, Locale, Resume, SectionKey};
use crate::richtext::{self, Block};

#[derive(Debug, Serialize)]
pub struct View {
    pub page: &'static str,
    pub accent: String,
    pub font_scale: f32,
    pub show_skill_levels: bool,
    /// Virtual path of the photo inside the Typst world, if any.
    pub photo: Option<String>,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub job_title: String,
    /// "City, Country" style location for headers.
    pub location: String,
    pub phone: String,
    pub email: String,
    pub details: Details,
    pub links: Vec<LinkView>,
    pub skills: Vec<SkillView>,
    pub languages: Vec<LanguageView>,
    pub titles: Titles,
    /// Main column sections, in the user's order, empty ones removed.
    pub sections: Vec<SectionView>,
}

#[derive(Debug, Serialize)]
pub struct Details {
    /// Postal address lines (street, city + zip, country).
    pub address: Vec<String>,
    pub phone: String,
    pub email: String,
    /// Optional labelled facts (nationality, driving license...).
    pub extra: Vec<LabelValue>,
}

#[derive(Debug, Serialize)]
pub struct LabelValue {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct LinkView {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct SkillView {
    pub name: String,
    pub level: Option<u8>,
}

#[derive(Debug, Serialize)]
pub struct LanguageView {
    pub name: String,
    pub level: String,
}

#[derive(Debug, Serialize)]
pub struct Titles {
    pub details: String,
    pub links: String,
    pub skills: String,
    pub languages: String,
}

#[derive(Debug, Serialize)]
pub struct SectionView {
    /// `profile`, `employment`, `education`, `courses` or `custom`.
    pub key: &'static str,
    pub title: String,
    /// Rich text body (profile only).
    pub blocks: Vec<Block>,
    pub items: Vec<ItemView>,
}

#[derive(Debug, Serialize)]
pub struct ItemView {
    /// Pre-composed heading, e.g. "Backend Engineer at Acme, Remote".
    pub heading: String,
    pub title: String,
    pub organization: String,
    pub city: String,
    /// Formatted date range, e.g. "May 2024 — Present".
    pub date: String,
    pub blocks: Vec<Block>,
}

struct Strings {
    months: [&'static str; 12],
    present: &'static str,
    at: &'static str,
    profile: &'static str,
    employment: &'static str,
    education: &'static str,
    courses: &'static str,
    details: &'static str,
    links: &'static str,
    skills: &'static str,
    languages: &'static str,
    nationality: &'static str,
    driving_license: &'static str,
    date_of_birth: &'static str,
    place_of_birth: &'static str,
}

fn strings(locale: Locale) -> &'static Strings {
    const EN: Strings = Strings {
        months: [
            "January", "February", "March", "April", "May", "June", "July", "August",
            "September", "October", "November", "December",
        ],
        present: "Present",
        at: "at",
        profile: "Profile",
        employment: "Employment History",
        education: "Education",
        courses: "Courses",
        details: "Details",
        links: "Links",
        skills: "Skills",
        languages: "Languages",
        nationality: "Nationality",
        driving_license: "Driving license",
        date_of_birth: "Date of birth",
        place_of_birth: "Place of birth",
    };
    const ES: Strings = Strings {
        months: [
            "Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto",
            "Septiembre", "Octubre", "Noviembre", "Diciembre",
        ],
        present: "Actualidad",
        at: "en",
        profile: "Perfil",
        employment: "Experiencia laboral",
        education: "Formación",
        courses: "Cursos",
        details: "Datos",
        links: "Enlaces",
        skills: "Habilidades",
        languages: "Idiomas",
        nationality: "Nacionalidad",
        driving_license: "Carné de conducir",
        date_of_birth: "Fecha de nacimiento",
        place_of_birth: "Lugar de nacimiento",
    };
    const CA: Strings = Strings {
        months: [
            "Gener", "Febrer", "Març", "Abril", "Maig", "Juny", "Juliol", "Agost",
            "Setembre", "Octubre", "Novembre", "Desembre",
        ],
        present: "Actualitat",
        at: "a",
        profile: "Perfil",
        employment: "Experiència laboral",
        education: "Formació",
        courses: "Cursos",
        details: "Dades",
        links: "Enllaços",
        skills: "Habilitats",
        languages: "Idiomes",
        nationality: "Nacionalitat",
        driving_license: "Carnet de conduir",
        date_of_birth: "Data de naixement",
        place_of_birth: "Lloc de naixement",
    };
    match locale {
        Locale::En => &EN,
        Locale::Es => &ES,
        Locale::Ca => &CA,
    }
}

/// Build the view model. `photo_path` is the virtual path the photo will be
/// mounted at, if the resume has one and the user wants it shown.
pub fn build(resume: &Resume, photo_path: Option<String>) -> View {
    let s = strings(resume.settings.locale);
    let p = &resume.personal;
    let t = &resume.sections.titles;
    let pick = |custom: &str, default: &str| {
        let custom = custom.trim();
        if custom.is_empty() { default.to_string() } else { custom.to_string() }
    };

    let mut sections = Vec::new();
    for key in &resume.sections.order {
        match key {
            SectionKey::Profile => {
                let blocks = richtext::parse(&resume.profile);
                if !blocks.is_empty() {
                    sections.push(SectionView {
                        key: "profile",
                        title: pick(&t.profile, s.profile),
                        blocks,
                        items: Vec::new(),
                    });
                }
            }
            SectionKey::Employment => push_entries(
                &mut sections,
                "employment",
                pick(&t.employment, s.employment),
                &resume.employment,
                s,
                true,
            ),
            SectionKey::Education => push_entries(
                &mut sections,
                "education",
                pick(&t.education, s.education),
                &resume.education,
                s,
                false,
            ),
            SectionKey::Courses => {
                let items: Vec<ItemView> = resume
                    .courses
                    .iter()
                    .filter(|c| !c.title.trim().is_empty() || !c.institution.trim().is_empty())
                    .map(|c| ItemView {
                        heading: join_non_empty(&[&c.title, &c.institution], ", "),
                        title: c.title.trim().into(),
                        organization: c.institution.trim().into(),
                        city: String::new(),
                        date: date_range(&c.start, &c.end, false, s),
                        blocks: Vec::new(),
                    })
                    .collect();
                if !items.is_empty() {
                    sections.push(SectionView {
                        key: "courses",
                        title: pick(&t.courses, s.courses),
                        blocks: Vec::new(),
                        items,
                    });
                }
            }
            SectionKey::Custom => {
                for custom in &resume.custom_sections {
                    let title = if custom.title.trim().is_empty() {
                        "Untitled".to_string()
                    } else {
                        custom.title.trim().to_string()
                    };
                    push_entries(&mut sections, "custom", title, &custom.items, s, false);
                }
            }
        }
    }

    let mut extra = Vec::new();
    for (label, value) in [
        (s.nationality, &p.nationality),
        (s.driving_license, &p.driving_license),
        (s.date_of_birth, &p.date_of_birth),
        (s.place_of_birth, &p.place_of_birth),
    ] {
        if !value.trim().is_empty() {
            extra.push(LabelValue { label: label.into(), value: value.trim().into() });
        }
    }

    let city_line = join_non_empty(&[&p.city, &p.postal_code], " ");
    let address = [p.address.trim(), city_line.as_str(), p.country.trim()]
        .into_iter()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();

    View {
        page: resume.settings.page_size.typst_name(),
        accent: sanitize_color(&resume.settings.accent_color),
        font_scale: resume.settings.font_scale,
        show_skill_levels: resume.settings.show_skill_levels,
        photo: photo_path,
        name: resume.full_name(),
        first_name: p.first_name.trim().into(),
        last_name: p.last_name.trim().into(),
        job_title: p.job_title.trim().into(),
        location: join_non_empty(&[&p.city, &p.country], ", "),
        phone: p.phone.trim().into(),
        email: p.email.trim().into(),
        details: Details { address, phone: p.phone.trim().into(), email: p.email.trim().into(), extra },
        links: resume
            .links
            .iter()
            .filter(|l| !l.label.trim().is_empty() || !l.url.trim().is_empty())
            .map(|l| LinkView {
                label: if l.label.trim().is_empty() { l.url.trim().into() } else { l.label.trim().into() },
                url: normalize_url(&l.url),
            })
            .collect(),
        skills: resume
            .skills
            .iter()
            .filter(|k| !k.name.trim().is_empty())
            .map(|k| SkillView { name: k.name.trim().into(), level: k.level })
            .collect(),
        languages: resume
            .languages
            .iter()
            .filter(|l| !l.name.trim().is_empty())
            .map(|l| LanguageView { name: l.name.trim().into(), level: l.level.trim().into() })
            .collect(),
        titles: Titles {
            details: pick(&t.details, s.details),
            links: pick(&t.links, s.links),
            skills: pick(&t.skills, s.skills),
            languages: pick(&t.languages, s.languages),
        },
        sections,
    }
}

fn push_entries(
    sections: &mut Vec<SectionView>,
    key: &'static str,
    title: String,
    entries: &[Entry],
    s: &Strings,
    is_job: bool,
) {
    let items: Vec<ItemView> = entries
        .iter()
        .filter(|e| !e.title.trim().is_empty() || !e.organization.trim().is_empty())
        .map(|e| ItemView {
            heading: entry_heading(e, s, is_job),
            title: e.title.trim().into(),
            organization: e.organization.trim().into(),
            city: e.city.trim().into(),
            date: date_range(&e.start, &e.end, e.current, s),
            blocks: richtext::parse(&e.description),
        })
        .collect();
    if !items.is_empty() {
        sections.push(SectionView { key, title, blocks: Vec::new(), items });
    }
}

fn entry_heading(e: &Entry, s: &Strings, is_job: bool) -> String {
    let (title, org, city) = (e.title.trim(), e.organization.trim(), e.city.trim());
    let main = if is_job && !title.is_empty() && !org.is_empty() {
        format!("{title} {} {org}", s.at)
    } else {
        join_non_empty(&[title, org], ", ")
    };
    join_non_empty(&[&main, city], ", ")
}

fn join_non_empty(parts: &[&str], sep: &str) -> String {
    parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(sep)
}

/// `2024-05` → "May 2024", `2024` → "2024", anything else is kept verbatim.
fn format_date(raw: &str, s: &Strings) -> String {
    let raw = raw.trim();
    if let Some((y, m)) = raw.split_once('-') {
        if y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(m) = m.parse::<usize>() {
                if (1..=12).contains(&m) {
                    return format!("{} {y}", s.months[m - 1]);
                }
            }
        }
    }
    raw.to_string()
}

fn date_range(start: &str, end: &str, current: bool, s: &Strings) -> String {
    let start = format_date(start, s);
    let end = if current { s.present.to_string() } else { format_date(end, s) };
    match (start.is_empty(), end.is_empty()) {
        (false, false) => format!("{start} — {end}"),
        (false, true) => start,
        (true, false) => end,
        (true, true) => String::new(),
    }
}

fn sanitize_color(c: &str) -> String {
    let c = c.trim();
    let hex = c.strip_prefix('#').unwrap_or(c);
    if matches!(hex.len(), 3 | 6) && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        format!("#{hex}")
    } else {
        "#1e2532".into()
    }
}

fn normalize_url(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() || url.contains("://") || url.starts_with("mailto:") || url.starts_with("tel:") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Entry;

    #[test]
    fn dates() {
        let s = strings(Locale::En);
        assert_eq!(date_range("2024-05", "", true, s), "May 2024 — Present");
        assert_eq!(date_range("2015-09", "2020-06", false, s), "September 2015 — June 2020");
        assert_eq!(date_range("2019", "", false, s), "2019");
        assert_eq!(date_range("", "", false, s), "");
        assert_eq!(format_date("Summer 2019", s), "Summer 2019");
    }

    #[test]
    fn headings() {
        let s = strings(Locale::En);
        let e = Entry {
            title: "Backend Engineer".into(),
            organization: "Acme".into(),
            city: "Remote".into(),
            ..Default::default()
        };
        assert_eq!(entry_heading(&e, s, true), "Backend Engineer at Acme, Remote");
        assert_eq!(entry_heading(&e, s, false), "Backend Engineer, Acme, Remote");
    }

    #[test]
    fn empty_sections_are_dropped() {
        let mut r = Resume::default();
        r.normalize();
        r.employment.push(Entry::default());
        let v = build(&r, None);
        assert!(v.sections.is_empty());
    }

    #[test]
    fn colors_and_urls() {
        assert_eq!(sanitize_color("abc"), "#abc");
        assert_eq!(sanitize_color("red\"); evil"), "#1e2532");
        assert_eq!(normalize_url("github.com/x"), "https://github.com/x");
    }
}
