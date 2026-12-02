# Resume JSON format

Every field is optional; missing fields take defaults. Unknown fields are ignored.

```json
{
  "name": "Backend - Acme",            // document name in the resume list (not printed)
  "template": "timeline",              // see list_templates: "timeline" | "classic" | "modern" | "compact" | "elegant"
  "settings": {
    "accent_color": "#1e2532",         // hex color for headings, icons and rules
    "page_size": "a4",                 // "a4" | "us-letter"
    "font_scale": 1.0,                 // 0.8 – 1.2
    "show_photo": true,
    "show_skill_levels": false,        // draw skill level bars (template permitting)
    "locale": "en"                     // printed labels: "en" | "es" | "ca"
  },
  "personal": {
    "first_name": "", "last_name": "", "job_title": "",
    "email": "", "phone": "", "city": "", "country": "",
    "address": "", "postal_code": "", "nationality": "",
    "driving_license": "", "place_of_birth": "", "date_of_birth": ""
    // the photo is managed with set_photo / remove_photo
  },
  "profile": "rich text",              // professional summary
  "links": [{ "label": "GitHub", "url": "https://github.com/me" }],
  "skills": [{ "name": "Rust", "level": 4 }],          // level 1–5 or null
  "languages": [{ "name": "English", "level": "Fluent" }],
  "employment": [{
    "title": "Backend Engineer",       // job title
    "organization": "Acme",            // employer
    "city": "Remote",
    "start": "2023-02",                // "YYYY-MM", "YYYY" or free text
    "end": "",                         // ignored when current is true
    "current": true,
    "description": "rich text"
  }],
  "education": [{ "title": "BSc Computer Science", "organization": "University", "city": "",
                  "start": "2014-09", "end": "2018-06", "current": false, "description": "" }],
  "courses": [{ "title": "CKA", "institution": "CNCF", "start": "2022-03", "end": "" }],
  "custom_sections": [{ "id": "projects", "title": "Projects", "items": [ /* same shape as employment */ ] }],
  "sections": {
    "order": ["profile", "employment", "education", "courses", "custom"],
    "titles": { "profile": "", "employment": "", "education": "", "courses": "",
                "details": "", "links": "", "skills": "", "languages": "" }  // "" = default heading
  }
}
```

## Rich text

Used by `profile` and every `description`:

- A blank line starts a new paragraph.
- Lines starting with `- ` form a bullet list; `1. ` a numbered list.
- `**bold**`, `*italic*`, `[label](https://example.com)`.

A typical job description:

```
Responsibilities:
- Designed the payments API.
- Ran the on-call rotation.

Key accomplishments:
- Cut p99 latency by **35%**.
```

## Tips

- Dates print as "May 2024 — Present" (localized by `settings.locale`).
- Entries print in array order; put the most recent job first.
- Empty entries and empty sections are not printed.
- Use `preview_resume` after larger edits to check the result and page count.
