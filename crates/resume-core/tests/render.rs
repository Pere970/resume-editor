use resume_core::{templates, Resume};

fn sample() -> Resume {
    let text = include_str!("../../../examples/sample.json");
    let mut resume: Resume = serde_json::from_str(text).expect("sample parses");
    resume.normalize();
    resume
}

#[test]
fn every_template_renders_the_sample() {
    for template in templates::TEMPLATES {
        let mut resume = sample();
        resume.template = template.id.into();
        resume.settings.show_skill_levels = true;
        let doc = resume_core::compile(&resume, None)
            .unwrap_or_else(|e| panic!("template {} failed: {e}", template.id));
        assert!(doc.page_count() >= 1);
        let pdf = doc.pdf().unwrap();
        assert!(pdf.starts_with(b"%PDF"), "template {} produced no PDF", template.id);
        assert_eq!(doc.svg_pages().len(), doc.page_count());
    }
}

#[test]
fn every_template_renders_an_empty_resume() {
    for template in templates::TEMPLATES {
        let mut resume = Resume::default();
        resume.template = template.id.into();
        resume.normalize();
        resume_core::compile(&resume, None)
            .unwrap_or_else(|e| panic!("template {} failed on empty input: {e}", template.id));
    }
}

#[test]
fn user_text_is_not_evaluated_as_typst() {
    let mut resume = sample();
    resume.personal.first_name = "#panic(\"boom\") $x$ [link] <label> @ref".into();
    resume.profile = "#import \"/etc/passwd\" *bold* _x_ `code`".into();
    for template in templates::TEMPLATES {
        resume.template = template.id.into();
        resume_core::compile(&resume, None).expect("markup-like input renders literally");
    }
}

#[test]
fn locales_and_paper_sizes() {
    use resume_core::model::{Locale, PageSize};
    for locale in [Locale::En, Locale::Es, Locale::Ca] {
        let mut resume = sample();
        resume.settings.locale = locale;
        resume.settings.page_size = PageSize::UsLetter;
        resume_core::compile(&resume, None).unwrap();
    }
}
