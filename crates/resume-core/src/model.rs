//! The persisted resume document.
//!
//! Everything here is plain data that round-trips through JSON. Rendering
//! concerns (date formatting, rich-text parsing, section ordering) live in
//! [`crate::view`], so templates never have to deal with raw user input.

use serde::{Deserialize, Serialize};

/// Bumped whenever the on-disk format changes in a non-additive way.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Resume {
    pub schema: u32,
    pub id: String,
    /// Internal document name shown in the resume list ("Backend - Spain").
    pub name: String,
    pub template: String,
    pub updated_at: String,
    pub settings: Settings,
    pub personal: Personal,
    /// Rich text (see [`crate::richtext`]).
    pub profile: String,
    pub links: Vec<Link>,
    pub skills: Vec<Skill>,
    pub languages: Vec<Language>,
    pub employment: Vec<Entry>,
    pub education: Vec<Entry>,
    pub courses: Vec<Course>,
    pub custom_sections: Vec<CustomSection>,
    pub sections: SectionConfig,
}

impl Default for Resume {
    fn default() -> Self {
        Self {
            schema: SCHEMA_VERSION,
            id: String::new(),
            name: "Untitled resume".into(),
            template: crate::templates::DEFAULT_TEMPLATE.into(),
            updated_at: String::new(),
            settings: Settings::default(),
            personal: Personal::default(),
            profile: String::new(),
            links: Vec::new(),
            skills: Vec::new(),
            languages: Vec::new(),
            employment: Vec::new(),
            education: Vec::new(),
            courses: Vec::new(),
            custom_sections: Vec::new(),
            sections: SectionConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// Hex color, e.g. `#1e2532`.
    pub accent_color: String,
    pub page_size: PageSize,
    /// Multiplier applied to the template's base font size (0.8 – 1.2).
    pub font_scale: f32,
    pub show_photo: bool,
    /// Display skill levels when the template supports it.
    pub show_skill_levels: bool,
    /// Language used for generated labels such as month names and "Present".
    pub locale: Locale,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent_color: "#1e2532".into(),
            page_size: PageSize::A4,
            font_scale: 1.0,
            show_photo: true,
            show_skill_levels: false,
            locale: Locale::En,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PageSize {
    #[default]
    A4,
    UsLetter,
}

impl PageSize {
    pub fn typst_name(self) -> &'static str {
        match self {
            PageSize::A4 => "a4",
            PageSize::UsLetter => "us-letter",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Es,
    Ca,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Personal {
    pub first_name: String,
    pub last_name: String,
    pub job_title: String,
    pub email: String,
    pub phone: String,
    pub country: String,
    pub city: String,
    pub address: String,
    pub postal_code: String,
    pub nationality: String,
    pub driving_license: String,
    pub place_of_birth: String,
    pub date_of_birth: String,
    /// File name of the uploaded photo inside the resume's storage folder.
    pub photo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Skill {
    pub name: String,
    /// 1 (novice) to 5 (expert); `None` hides the level.
    pub level: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Language {
    pub name: String,
    /// Free text: "Native", "C1", "Fluent"...
    pub level: String,
}

/// A dated entry: a job, a degree or an item of a custom section.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Entry {
    /// Job title / degree.
    pub title: String,
    /// Employer / school.
    pub organization: String,
    pub city: String,
    /// `YYYY-MM`, `YYYY` or free text.
    pub start: String,
    /// Same format as `start`; ignored when `current` is set.
    pub end: String,
    pub current: bool,
    /// Rich text.
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Course {
    pub title: String,
    pub institution: String,
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct CustomSection {
    pub id: String,
    pub title: String,
    pub items: Vec<Entry>,
}

/// The sections a template lays out in its main column.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SectionKey {
    Profile,
    Employment,
    Education,
    Courses,
    /// All custom sections, in their own order.
    Custom,
}

impl SectionKey {
    pub const ALL: [SectionKey; 5] = [
        SectionKey::Profile,
        SectionKey::Employment,
        SectionKey::Education,
        SectionKey::Courses,
        SectionKey::Custom,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SectionConfig {
    pub order: Vec<SectionKey>,
    /// Optional overrides of the default section headings.
    pub titles: SectionTitles,
}

impl Default for SectionConfig {
    fn default() -> Self {
        Self { order: SectionKey::ALL.to_vec(), titles: SectionTitles::default() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SectionTitles {
    pub profile: String,
    pub employment: String,
    pub education: String,
    pub courses: String,
    pub details: String,
    pub links: String,
    pub skills: String,
    pub languages: String,
}

impl Resume {
    /// Name shown in the header, e.g. "Jane Doe".
    pub fn full_name(&self) -> String {
        let p = &self.personal;
        format!("{} {}", p.first_name.trim(), p.last_name.trim()).trim().to_string()
    }

    /// Fill gaps left by older or hand-written files so the rest of the code
    /// can rely on every section key being present exactly once.
    pub fn normalize(&mut self) {
        let mut seen = Vec::new();
        self.sections.order.retain(|k| {
            if seen.contains(k) {
                false
            } else {
                seen.push(*k);
                true
            }
        });
        for key in SectionKey::ALL {
            if !self.sections.order.contains(&key) {
                self.sections.order.push(key);
            }
        }
        for skill in &mut self.skills {
            skill.level = skill.level.map(|l| l.clamp(1, 5));
        }
        self.settings.font_scale = if self.settings.font_scale.is_finite() {
            self.settings.font_scale.clamp(0.8, 1.2)
        } else {
            1.0
        };
        if !crate::templates::exists(&self.template) {
            self.template = crate::templates::DEFAULT_TEMPLATE.into();
        }
        self.schema = SCHEMA_VERSION;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let r: Resume = serde_json::from_str(r#"{"personal":{"first_name":"Ada"}}"#).unwrap();
        assert_eq!(r.personal.first_name, "Ada");
        assert_eq!(r.settings.page_size, PageSize::A4);
        assert_eq!(r.sections.order.len(), SectionKey::ALL.len());
    }

    #[test]
    fn normalize_dedups_and_completes_section_order() {
        let mut r = Resume::default();
        r.sections.order = vec![SectionKey::Education, SectionKey::Education];
        r.normalize();
        assert_eq!(r.sections.order[0], SectionKey::Education);
        assert_eq!(r.sections.order.len(), SectionKey::ALL.len());
    }
}
