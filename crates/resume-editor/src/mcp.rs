//! A [Model Context Protocol](https://modelcontextprotocol.io) server over
//! stdio, so AI assistants can read, edit and export resumes stored by the
//! app. It works on the same data directory as the editor; edits show up live
//! in an open editor window.
//!
//! Messages are newline-delimited JSON-RPC 2.0. Only the `tools` capability is
//! implemented.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
use resume_core::{templates, Resume};
use serde_json::{json, Map, Value};

use crate::store::Store;

/// Newest first; we answer with the client's version when we support it.
const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Manage the user's resumes stored locally by Resume Editor. \
Call `resume_format` once before creating or editing so you know the JSON shape and the \
rich-text syntax. Prefer `update_resume` with a small merge patch over rewriting whole \
resumes. Use `preview_resume` to look at the rendered result and `export_pdf` to save a PDF. \
Changes appear immediately in the Resume Editor app if it is open.";

const FORMAT_GUIDE: &str = include_str!("mcp_format.md");

/// Run the server on stdin/stdout until stdin closes.
pub fn run_stdio(store: Store) -> Result<()> {
    let server = Server::new(store);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_line(&line) {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

pub struct Server {
    store: Store,
}

struct RpcError {
    code: i64,
    message: String,
}

impl RpcError {
    fn method_not_found(method: &str) -> Self {
        Self { code: -32601, message: format!("method not found: {method}") }
    }
    fn invalid_params(message: impl Into<String>) -> Self {
        Self { code: -32602, message: message.into() }
    }
}

impl Server {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Handle one line of input; returns the line to write back, if any.
    pub fn handle_line(&self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(error_response(Value::Null, -32700, &format!("parse error: {e}")).to_string())
            }
        };
        let response = match message {
            // Batches were dropped from the spec in 2025-06-18 but cost nothing to support.
            Value::Array(batch) => {
                let responses: Vec<Value> = batch.into_iter().filter_map(|m| self.handle(m)).collect();
                (!responses.is_empty()).then(|| Value::Array(responses))
            }
            message => self.handle(message),
        };
        response.map(|r| r.to_string())
    }

    fn handle(&self, message: Value) -> Option<Value> {
        let method = message.get("method").and_then(Value::as_str)?.to_string();
        // Requests carry an id; notifications don't and get no response.
        let id = message.get("id").cloned()?;
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        let result = match method.as_str() {
            "initialize" => Ok(self.initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => self.call_tool(&params),
            other => Err(RpcError::method_not_found(other)),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(e) => error_response(id, e.code, &e.message),
        })
    }

    fn initialize(&self, params: &Value) -> Value {
        let requested = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
        let version =
            PROTOCOL_VERSIONS.iter().find(|v| **v == requested).copied().unwrap_or(PROTOCOL_VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": {
                "name": "resume-editor",
                "title": "Resume Editor",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": INSTRUCTIONS,
        })
    }

    fn call_tool(&self, params: &Value) -> Result<Value, RpcError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::invalid_params("missing tool name"))?;
        if !tool_definitions().iter().any(|t| t["name"] == name) {
            return Err(RpcError::invalid_params(format!("unknown tool: {name}")));
        }
        let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
        // Tool failures are reported in the result so the model can react to them.
        Ok(match self.run_tool(name, &args) {
            Ok(content) => json!({ "content": content, "isError": false }),
            Err(e) => json!({ "content": [text(format!("Error: {e:#}"))], "isError": true }),
        })
    }

    fn run_tool(&self, name: &str, args: &Value) -> Result<Vec<Value>> {
        let store = &self.store;
        match name {
            "resume_format" => Ok(vec![text(FORMAT_GUIDE)]),
            "list_templates" => {
                let list: Vec<Value> = templates::TEMPLATES
                    .iter()
                    .map(|t| json!({ "id": t.id, "name": t.name, "description": t.description }))
                    .collect();
                Ok(vec![json_text(&list)])
            }
            "list_resumes" => Ok(vec![json_text(&store.list()?)]),
            "get_resume" => Ok(vec![json_text(&store.get(str_arg(args, "id")?)?)]),
            "create_resume" => {
                let mut resume = match args.get("resume") {
                    Some(v) if !v.is_null() => resume_from_value(v.clone())?,
                    _ => Resume::default(),
                };
                if let Some(name) = opt_str(args, "name") {
                    resume.name = name.to_string();
                }
                let created = store.create(resume)?;
                Ok(vec![text(format!("Created resume {}.", created.id)), json_text(&created)])
            }
            "update_resume" => {
                let id = str_arg(args, "id")?;
                let patch = args.get("patch").ok_or_else(|| anyhow!("missing `patch`"))?;
                if !patch.is_object() {
                    bail!("`patch` must be a JSON object (a JSON Merge Patch)");
                }
                let current = store.get(id)?;
                let mut value = serde_json::to_value(&current)?;
                let mut patch = patch.clone();
                for managed in ["id", "updated_at", "schema"] {
                    patch.as_object_mut().expect("checked above").remove(managed);
                }
                if let Some(personal) = patch.get_mut("personal").and_then(Value::as_object_mut) {
                    personal.remove("photo"); // managed through set_photo
                }
                merge_patch(&mut value, &patch);
                let mut updated = resume_from_value(value)?;
                updated.id = current.id;
                let saved = store.save(updated)?;
                Ok(vec![text(format!("Saved. Version {}.", saved.updated_at)), json_text(&saved)])
            }
            "duplicate_resume" => {
                let id = str_arg(args, "id")?;
                let mut copy = store.duplicate(id)?;
                if let Some(name) = opt_str(args, "name") {
                    copy.name = name.to_string();
                    copy = store.save(copy)?;
                }
                Ok(vec![text(format!("Created copy {} (\"{}\").", copy.id, copy.name))])
            }
            "delete_resume" => {
                let id = str_arg(args, "id")?;
                let resume = store.get(id)?;
                store.delete(id)?;
                Ok(vec![text(format!("Deleted \"{}\" ({id}).", resume.name))])
            }
            "set_photo" => {
                let id = str_arg(args, "id")?;
                let path = expand_home(str_arg(args, "path")?);
                let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
                store.set_photo(id, &bytes)?;
                Ok(vec![text("Photo updated.")])
            }
            "remove_photo" => {
                store.remove_photo(str_arg(args, "id")?)?;
                Ok(vec![text("Photo removed.")])
            }
            "preview_resume" => {
                let id = str_arg(args, "id")?;
                let resume = store.get(id)?;
                let photo = store.photo(id)?;
                let doc = resume_core::compile(&resume, photo.as_ref())?;
                let count = doc.page_count();
                let page = args.get("page").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
                if page > count {
                    bail!("the resume has {count} page(s)");
                }
                let mut pages = doc.png_pages(1.5)?;
                let png = pages.swap_remove(page - 1);
                Ok(vec![
                    text(format!("Page {page} of {count}.")),
                    json!({
                        "type": "image",
                        "mimeType": "image/png",
                        "data": base64::engine::general_purpose::STANDARD.encode(png),
                    }),
                ])
            }
            "export_pdf" => {
                let id = str_arg(args, "id")?;
                let (resume, pdf) = crate::render_pdf(store, id)?;
                let path = output_path(opt_str(args, "path"), &crate::file_stem(&resume))?;
                if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, pdf).with_context(|| format!("writing {}", path.display()))?;
                Ok(vec![text(format!("Saved PDF to {}", path.display()))])
            }
            _ => unreachable!("checked against tool_definitions"),
        }
    }
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text(s: impl Into<String>) -> Value {
    json!({ "type": "text", "text": s.into() })
}

fn json_text(value: &impl serde::Serialize) -> Value {
    text(serde_json::to_string_pretty(value).expect("serializable"))
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    opt_str(args, key).ok_or_else(|| anyhow!("missing `{key}`"))
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

fn resume_from_value(value: Value) -> Result<Resume> {
    let mut resume: Resume = serde_json::from_value(value).context("the resume JSON does not match the format")?;
    if !templates::exists(&resume.template) {
        bail!(
            "unknown template `{}`; available: {}",
            resume.template,
            templates::TEMPLATES.iter().map(|t| t.id).collect::<Vec<_>>().join(", ")
        );
    }
    resume.normalize();
    Ok(resume)
}

/// RFC 7386 JSON Merge Patch: objects merge recursively, `null` deletes,
/// anything else (including arrays) replaces.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    let Value::Object(patch) = patch else {
        *target = patch.clone();
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let target = target.as_object_mut().expect("just ensured");
    for (key, value) in patch {
        if value.is_null() {
            target.remove(key);
        } else {
            merge_patch(target.entry(key.clone()).or_insert(Value::Null), value);
        }
    }
}

fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(path)),
        None => PathBuf::from(path),
    }
}

/// Resolve where to write a PDF: a file path, a directory, or the Downloads folder.
fn output_path(requested: Option<&str>, stem: &str) -> Result<PathBuf> {
    let file_name = format!("{stem}.pdf");
    let path = match requested {
        Some(p) => {
            let p = expand_home(p);
            if p.is_dir() || p.to_string_lossy().ends_with(std::path::MAIN_SEPARATOR) {
                p.join(file_name)
            } else if p.extension().is_none() {
                p.with_extension("pdf")
            } else {
                p
            }
        }
        None => dirs::download_dir()
            .or_else(|| std::env::current_dir().ok())
            .context("no output path given and no Downloads folder found")?
            .join(file_name),
    };
    if !path.is_absolute() {
        bail!("`path` must be absolute (got {})", Path::new(&path).display());
    }
    Ok(path)
}

fn tool(name: &str, title: &str, description: &str, schema: Value, read_only: bool, destructive: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": schema,
        "annotations": {
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "openWorldHint": false,
        },
    })
}

fn id_schema(extra: Value) -> Value {
    let mut properties = json!({ "id": { "type": "string", "description": "Resume id from list_resumes." } });
    let mut required = vec![json!("id")];
    if let Value::Object(extra) = extra {
        for (k, v) in extra {
            if v.get("required").and_then(Value::as_bool) == Some(true) {
                required.push(json!(k));
            }
            let mut v = v;
            v.as_object_mut().map(|o| o.remove("required"));
            properties[k] = v;
        }
    }
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn tool_definitions() -> Vec<Value> {
    let empty = json!({ "type": "object", "properties": {}, "additionalProperties": false });
    vec![
        tool(
            "resume_format",
            "Resume JSON format",
            "Explains the resume JSON structure, field meanings, date format and rich-text syntax. Read this before creating or editing resumes.",
            empty.clone(),
            true,
            false,
        ),
        tool("list_templates", "List templates", "Lists the available visual templates.", empty.clone(), true, false),
        tool(
            "list_resumes",
            "List resumes",
            "Lists stored resumes (id, name, person, job title, last update), most recent first.",
            empty,
            true,
            false,
        ),
        tool(
            "get_resume",
            "Get resume",
            "Returns the full JSON of a resume.",
            id_schema(json!({})),
            true,
            false,
        ),
        tool(
            "create_resume",
            "Create resume",
            "Creates a resume. Pass a full or partial resume object (see resume_format); omitted fields get defaults. Returns the new resume with its id.",
            json!({
                "type": "object",
                "properties": {
                    "resume": { "type": "object", "description": "Resume content (see resume_format)." },
                    "name": { "type": "string", "description": "Document name shown in the resume list, e.g. 'Backend - Acme'." }
                },
                "additionalProperties": false
            }),
            false,
            false,
        ),
        tool(
            "update_resume",
            "Update resume",
            "Applies a JSON Merge Patch (RFC 7386) to a resume: objects merge, arrays and values replace, null removes a field. Example: {\"personal\": {\"job_title\": \"Staff Engineer\"}}. To change one job, send the whole `employment` array.",
            id_schema(json!({
                "patch": { "type": "object", "description": "JSON Merge Patch to apply.", "required": true }
            })),
            false,
            false,
        ),
        tool(
            "duplicate_resume",
            "Duplicate resume",
            "Copies a resume (including its photo), e.g. to tailor it for a specific job.",
            id_schema(json!({ "name": { "type": "string", "description": "Name for the copy." } })),
            false,
            false,
        ),
        tool(
            "delete_resume",
            "Delete resume",
            "Permanently deletes a resume and its photo.",
            id_schema(json!({})),
            false,
            true,
        ),
        tool(
            "set_photo",
            "Set photo",
            "Sets the profile photo from a local JPEG, PNG, WebP or GIF file.",
            id_schema(json!({ "path": { "type": "string", "description": "Absolute path to the image.", "required": true } })),
            false,
            false,
        ),
        tool("remove_photo", "Remove photo", "Removes the profile photo.", id_schema(json!({})), false, true),
        tool(
            "preview_resume",
            "Preview resume",
            "Renders one page of the resume as a PNG image so you can check the layout.",
            id_schema(json!({ "page": { "type": "integer", "minimum": 1, "description": "Page number (default 1)." } })),
            true,
            false,
        ),
        tool(
            "export_pdf",
            "Export PDF",
            "Renders the resume to a PDF file. Defaults to the user's Downloads folder.",
            id_schema(json!({
                "path": { "type": "string", "description": "Absolute file or directory path. Optional." }
            })),
            false,
            false,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> (Server, PathBuf) {
        let dir = std::env::temp_dir().join(format!("resume-mcp-{}", uuid::Uuid::new_v4()));
        (Server::new(Store::open(&dir).unwrap()), dir)
    }

    fn call(server: &Server, id: u64, method: &str, params: Value) -> Value {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        serde_json::from_str(&server.handle_line(&msg.to_string()).expect("response")).unwrap()
    }

    fn tool_call(server: &Server, name: &str, args: Value) -> Value {
        call(server, 9, "tools/call", json!({ "name": name, "arguments": args }))["result"].clone()
    }

    #[test]
    fn handshake_and_listing() {
        let (s, dir) = server();
        let init = call(&s, 1, "initialize", json!({ "protocolVersion": "2025-03-26", "capabilities": {} }));
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(init["result"]["capabilities"]["tools"].is_object());

        let unknown = call(&s, 2, "initialize", json!({ "protocolVersion": "1999-01-01" }));
        assert_eq!(unknown["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);

        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());

        let tools = call(&s, 3, "tools/list", json!({}));
        let names: Vec<&str> =
            tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"update_resume") && names.contains(&"export_pdf"));

        assert_eq!(call(&s, 4, "nope", json!({}))["error"]["code"], -32601);
        assert_eq!(call(&s, 5, "tools/call", json!({ "name": "nope" }))["error"]["code"], -32602);
        let parse: Value = serde_json::from_str(&s.handle_line("{not json").unwrap()).unwrap();
        assert_eq!(parse["error"]["code"], -32700);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn create_update_preview_export() {
        let (s, dir) = server();
        let created = tool_call(
            &s,
            "create_resume",
            json!({ "name": "Test", "resume": { "personal": { "first_name": "Ada", "last_name": "Lovelace" } } }),
        );
        assert_eq!(created["isError"], false);
        let id = s.store.list().unwrap()[0].id.clone();

        let updated = tool_call(
            &s,
            "update_resume",
            json!({ "id": id, "patch": {
                "id": "hijack",
                "personal": { "job_title": "Engineer" },
                "skills": [{ "name": "Rust", "level": 5 }]
            }}),
        );
        assert_eq!(updated["isError"], false, "{updated}");
        let stored = s.store.get(&id).unwrap();
        assert_eq!(stored.id, id, "id cannot be patched");
        assert_eq!(stored.personal.first_name, "Ada", "untouched fields survive");
        assert_eq!(stored.personal.job_title, "Engineer");
        assert_eq!(stored.skills[0].name, "Rust");

        let bad = tool_call(&s, "update_resume", json!({ "id": id, "patch": { "template": "nope" } }));
        assert_eq!(bad["isError"], true);

        let preview = tool_call(&s, "preview_resume", json!({ "id": id }));
        assert_eq!(preview["content"][1]["type"], "image");

        let out = dir.join("out");
        let export = tool_call(&s, "export_pdf", json!({ "id": id, "path": format!("{}/", out.display()) }));
        assert_eq!(export["isError"], false, "{export}");
        let pdf = std::fs::read(out.join("Ada_Lovelace_CV.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF"));

        let missing = tool_call(&s, "get_resume", json!({ "id": "does-not-exist" }));
        assert_eq!(missing["isError"], true);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn merge_patch_follows_rfc7386() {
        let mut doc = json!({ "a": "b", "c": { "d": "e", "f": "g" }, "list": [1, 2] });
        merge_patch(&mut doc, &json!({ "a": "z", "c": { "f": null }, "list": [3] }));
        assert_eq!(doc, json!({ "a": "z", "c": { "d": "e" }, "list": [3] }));
    }
}
