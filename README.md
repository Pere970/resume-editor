# resume-editor

> I was tired of paying for resume builders just to edit a few lines and
> download a PDF, so I made my own. It's free and open source.

A local, private resume builder for macOS, Windows and Linux. Edit your CV
with a live preview and export a pixel-perfect PDF. No accounts, no subscriptions: your
data stays in plain JSON files on your machine.

![Editor with live preview](docs/editor.png)

Written in Rust. PDFs are typeset by [Typst](https://typst.app), embedded as a
library, so the output is real vector text (selectable, searchable, ATS
friendly) with proper typography and page breaks.

## Download

Get the installer for your system from the
[latest release](https://github.com/Pere970/resume-editor/releases/latest):

| Platform                      | File                       |
| ----------------------------- | -------------------------- |
| macOS (Apple Silicon & Intel) | `…_universal.dmg`          |
| Windows                       | `…_x64-setup.exe` or `.msi` |
| Linux                         | `.AppImage`, `.deb` or `.rpm` |

The builds are not code-signed yet, so the first launch needs one extra step:

- **macOS**: open the app once and click **Done** on the "not opened" warning. Then go to
  **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to
  "Resume Editor". Or run `xattr -dr com.apple.quarantine "/Applications/Resume Editor.app"`
  in Terminal, which removes the download flag macOS checks.
- **Windows**: if SmartScreen appears, click **More info** → **Run anyway**.

### Run from source

```sh
cargo run --release -p resume-editor           # web editor at http://127.0.0.1:4321
cargo install tauri-cli --version "^2" --locked
cd crates/resume-desktop && cargo tauri dev     # desktop app
```

## Features

- Live preview while you type, with autosave
- Five templates:
  - **Timeline**: two columns with a vertical timeline
  - **Classic**: single column, ATS friendly
  - **Modern**: accent header band with photo, skills as chips
  - **Compact**: dense single column that fits a long career on one page
  - **Elegant**: serif type, centered header, for traditional roles
- Accent color, font size, A4 / US Letter, English / Spanish / Catalan labels
- Profile photo, links, skills (with optional levels), languages, courses
- Unlimited custom sections (projects, volunteering, awards…)
- Reorder sections and rename any heading
- Lightweight rich text in descriptions: `- bullets`, `1. numbered`,
  `**bold**`, `*italic*`, `[links](https://…)`
- Duplicate a resume to tailor it per job; import/export as JSON
- Single self-contained binary: templates, fonts and the web UI are embedded
- Built-in [MCP](https://modelcontextprotocol.io) server so AI assistants can
  edit your resumes, with changes appearing live in the editor

## Use it with an AI assistant (MCP)

Resume Editor ships an MCP server, so Claude, Codex, Gemini, Cursor, VS Code or
any other MCP client can create, edit, preview and export your resumes by
chatting. It works on the same local files as the app, and an open editor
window picks up the changes immediately. Nothing leaves your computer except
what you send to your AI assistant.

In the app, click **Connect AI assistant** to get the exact command or
config for your installation and client, ready to copy. The server is the app
itself started with `mcp`:

| Installed from            | Command                                                         |
| ------------------------- | --------------------------------------------------------------- |
| macOS `.dmg`              | `/Applications/Resume Editor.app/Contents/MacOS/resume-editor-app` |
| Windows installer         | `%LOCALAPPDATA%\Resume Editor\resume-editor-app.exe`            |
| Linux `.deb`              | `/usr/bin/resume-editor-app`                                    |
| Source (`cargo install`)  | `resume-editor`                                                 |

Below, `APP` stands for that command (quote it if it contains spaces).

**Claude Code**

```sh
claude mcp add --scope user resume-editor -- APP mcp
```

**Codex** (CLI, IDE extension and app share the same config)

```sh
codex mcp add resume-editor -- APP mcp
```

or add to `~/.codex/config.toml`:

```toml
[mcp_servers.resume-editor]
command = "APP"
args = ["mcp"]
```

**Gemini CLI**

```sh
gemini mcp add --scope user resume-editor APP mcp
```

**Claude Desktop, Cursor, Windsurf and most other clients** use the same JSON
format. Add it to the client's MCP config file:

| Client         | Config file                                                       |
| -------------- | ----------------------------------------------------------------- |
| Claude Desktop | Settings → Developer → Edit Config (`claude_desktop_config.json`) |
| Cursor         | `~/.cursor/mcp.json`                                              |
| Windsurf       | `~/.codeium/windsurf/mcp_config.json`                             |

```json
{
  "mcpServers": {
    "resume-editor": {
      "command": "APP",
      "args": ["mcp"]
    }
  }
}
```

**VS Code** (GitHub Copilot agent mode): run *MCP: Open User Configuration*
from the command palette and add:

```json
{
  "servers": {
    "resume-editor": { "type": "stdio", "command": "APP", "args": ["mcp"] }
  }
}
```

Any other MCP client works too: it just needs to launch `APP mcp` over stdio.
Add `--data-dir <path>` after `mcp` if you keep your resumes in a custom
folder.

| Tool | What it does |
| --- | --- |
| `resume_format` | Explains the resume JSON and rich-text syntax |
| `list_resumes`, `get_resume`, `list_templates` | Read your resumes and templates |
| `create_resume`, `duplicate_resume`, `delete_resume` | Manage resumes |
| `update_resume` | Apply a JSON Merge Patch, e.g. change a job title |
| `set_photo`, `remove_photo` | Manage the profile photo |
| `preview_resume` | Render a page as an image so the assistant can check the layout |
| `export_pdf` | Save a PDF (Downloads folder by default) |

Try: *"Duplicate my resume, tailor it for this job posting, and export a PDF."*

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
resume-editor mcp                   # MCP server on stdin/stdout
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
  resume-editor/      HTTP API, file storage, MCP server and the CLI
    web/              editor UI (vanilla JS, no build step)
  resume-desktop/     Tauri desktop app wrapping the editor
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

## Releasing

Bump `version` in `Cargo.toml`, then push a tag:

```sh
git tag v0.2.0 && git push origin v0.2.0
```

GitHub Actions builds the installers for every platform and attaches them to a
draft release, ready to review and publish.

## Roadmap

- Cover letters sharing the resume's header and style
- More templates
- Rich text editing without markdown markers
- Per-job tailoring helpers
- Code-signed and notarized installers

## License

MIT. Bundled fonts are licensed under the SIL Open Font License (see
`crates/resume-core/fonts`).
