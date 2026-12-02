# resume-editor

> I was tired of paying for resume builders just to edit a few lines and
> download a PDF, so I made my own. It's free and open source.

A local, private resume builder. Edit your CV in the browser with a live
preview and export a pixel-perfect PDF. No accounts, no subscriptions: your
data stays in plain JSON files on your machine.

![Editor with live preview](docs/editor.png)

Written in Rust. PDFs are typeset by [Typst](https://typst.app), embedded as a
library, so the output is real vector text (selectable, searchable, ATS
friendly) with proper typography and page breaks.

## Quick start

```sh
cargo run --release
```

This starts the editor at <http://127.0.0.1:4321> and opens your browser.

## Features

- Live preview while you type, with autosave
- Templates: **Timeline** (two columns with a vertical timeline) and **Classic**
  (single column, ATS friendly)
- Accent color, font size, A4 / US Letter, English / Spanish / Catalan labels
- Profile photo, links, skills (with optional levels), languages, courses
- Unlimited custom sections (projects, volunteering, awards…)
- Reorder sections and rename any heading
- Lightweight rich text in descriptions: `- bullets`, `1. numbered`,
  `**bold**`, `*italic*`, `[links](https://…)`
- Duplicate a resume to tailor it per job; import/export as JSON
- Single self-contained binary: templates, fonts and the web UI are embedded

## CLI

```sh
resume-editor                       # same as `serve`
resume-editor serve --port 8080 --no-open
resume-editor list                  # stored resumes
resume-editor export <id> -o cv.pdf
resume-editor import my-cv.json --photo me.jpg
resume-editor render examples/sample.json -o sample.pdf   # no data dir needed
resume-editor render examples/sample.json -f png --template classic
resume-editor templates
```

Install it on your `PATH` with `cargo install --path crates/resume-editor`.

## Where is my data?

One folder per resume under your OS data directory:

| OS      | Location                                              |
| ------- | ----------------------------------------------------- |
| macOS   | `~/Library/Application Support/resume-editor/resumes` |
| Linux   | `~/.local/share/resume-editor/resumes`                |
| Windows | `%APPDATA%\resume-editor\resumes`                     |

Override with `--data-dir <path>` or `RESUME_EDITOR_DATA=<path>`, for example
to keep your resumes in a synced folder.

## Project layout

```
crates/
  resume-core/        data model, rich text, view model, Typst world, rendering
    templates/        one .typ file per template + shared lib.typ and icons
    fonts/            bundled fonts (Oswald, Source Sans 3; SIL OFL)
  resume-editor/      binary: HTTP API, file storage, CLI
    web/              editor UI (vanilla JS, no build step)
examples/sample.json  a complete example resume
```

## Adding a template

1. Create `crates/resume-core/templates/<id>.typ`. Import the helpers with
   `#import "/lib.typ": *` and read everything from `data` (the view model in
   `crates/resume-core/src/view.rs`). Rich text comes pre-parsed, so render it
   with `render-blocks(...)`.
2. Register it in `TEMPLATES` in `crates/resume-core/src/templates.rs`.
3. `cargo test` renders every template against the sample and an empty resume.

Iterate quickly with:

```sh
cargo run -- render examples/sample.json -t <id> -f png
```

## Roadmap

- Cover letters sharing the resume's header and style
- More templates
- Rich text editing without markdown markers
- Per-job tailoring helpers

## License

MIT. Bundled fonts are licensed under the SIL Open Font License (see
`crates/resume-core/fonts`).
