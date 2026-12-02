//! Resume Editor desktop app.
//!
//! The editor's HTTP server runs inside the app on a random localhost port and
//! a native window shows it. `resume-editor-app mcp` runs the MCP server
//! instead, so AI assistants can use the installed app's executable.

// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;
use resume_editor::{default_data_dir, file_stem, mcp, server, Store};
use tauri::ipc::CapabilityBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

const MAIN_WINDOW: &str = "main";

struct AppState {
    store: Store,
}

fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "resume_editor=info,resume_desktop=info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("mcp") => open_store(data_dir_arg(&args)).and_then(mcp::run_stdio),
        _ => run_app(),
    };
    if let Err(err) = result {
        eprintln!("Error: {err:#}");
        std::process::exit(1);
    }
}

/// `--data-dir <path>` after the subcommand, if given.
fn data_dir_arg(args: &[String]) -> Option<PathBuf> {
    args.iter().position(|a| a == "--data-dir").and_then(|i| args.get(i + 1)).map(PathBuf::from)
}

fn open_store(dir: Option<PathBuf>) -> anyhow::Result<Store> {
    let dir = match dir {
        Some(dir) => dir,
        None => default_data_dir()?,
    };
    Store::open(dir)
}

fn run_app() -> anyhow::Result<()> {
    let store = open_store(None)?;

    // Serve the editor on a random free port from a dedicated runtime.
    let runtime = tokio::runtime::Runtime::new()?;
    let router = server::router(store.clone());
    let (addr, serve) = runtime.block_on(server::bind(router, SocketAddr::from(([127, 0, 0, 1], 0))))?;
    std::thread::Builder::new().name("http".into()).spawn(move || {
        if let Err(err) = runtime.block_on(serve) {
            tracing::error!("editor server stopped: {err}");
        }
    })?;
    let url = format!("http://{addr}/");
    tracing::info!("editor server at {url}");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // A second launch focuses the existing window instead.
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { store })
        .invoke_handler(tauri::generate_handler![save_pdf, save_json])
        .setup(move |app| {
            // Only pages from our own server may call the app's commands.
            app.add_capability(
                CapabilityBuilder::new("local-editor")
                    .remote(format!("{url}*"))
                    .window(MAIN_WINDOW)
                    .permission("allow-save-pdf")
                    .permission("allow-save-json"),
            )?;
            WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::External(url.parse()?))
                .title("Resume Editor")
                .inner_size(1440.0, 920.0)
                .min_inner_size(960.0, 640.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .context("running the app")
}

/// Show a native "Save as" dialog and write `bytes` to the chosen file.
async fn save_with_dialog(
    app: AppHandle,
    file_name: String,
    filter: (&'static str, &'static [&'static str]),
    bytes: Vec<u8>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_file_name(file_name).add_filter(filter.0, filter.1);
        if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
            dialog = dialog.set_parent(&window);
        }
        let Some(choice) = dialog.blocking_save_file() else { return Ok(None) };
        let path = choice.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| format!("writing {}: {e}", path.display()))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_pdf(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    let store = state.store.clone();
    let (resume, pdf) = tauri::async_runtime::spawn_blocking(move || resume_editor::render_pdf(&store, &id))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))?;
    save_with_dialog(app, format!("{}.pdf", file_stem(&resume)), ("PDF", &["pdf"]), pdf).await
}

#[tauri::command]
async fn save_json(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<Option<String>, String> {
    let resume = state.store.get(&id).map_err(|e| format!("{e:#}"))?;
    let json = serde_json::to_vec_pretty(&resume).map_err(|e| e.to_string())?;
    save_with_dialog(app, format!("{}.json", file_stem(&resume)), ("JSON", &["json"]), json).await
}
