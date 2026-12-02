//! HTTP API and the embedded web editor.

use std::future::{Future, IntoFuture};
use std::net::SocketAddr;
use std::path::PathBuf;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use resume_core::{templates, Resume};
use rust_embed::Embed;
use serde::Serialize;
use serde_json::json;

use crate::file_stem;
use crate::store::{SaveError, Store, MAX_PHOTO_BYTES};

/// Header carrying the `updated_at` the client's copy is based on. Saves
/// based on an older version are rejected so edits made elsewhere (another
/// window, the MCP server) are never silently overwritten.
pub const BASE_VERSION_HEADER: &str = "x-base-version";

#[derive(Embed)]
#[folder = "web/"]
struct Assets;

/// How an MCP client should launch this program's MCP server.
#[derive(Debug, Clone, Serialize)]
pub struct McpLaunch {
    pub command: PathBuf,
    pub args: Vec<String>,
}

impl McpLaunch {
    /// `<this executable> mcp [--data-dir <dir>]`.
    pub fn current_exe(store: &Store) -> Option<Self> {
        let command = std::env::current_exe().ok()?;
        let mut args = vec!["mcp".to_string()];
        if crate::default_data_dir().ok().as_deref() != Some(store.root()) {
            args.push("--data-dir".into());
            args.push(store.root().display().to_string());
        }
        Some(Self { command, args })
    }
}

#[derive(Clone)]
struct AppState {
    store: Store,
    mcp: Option<McpLaunch>,
}

pub fn router(store: Store) -> Router {
    let mcp = McpLaunch::current_exe(&store);
    router_with(store, mcp)
}

pub fn router_with(store: Store, mcp: Option<McpLaunch>) -> Router {
    Router::new()
        .route("/api/mcp", get(mcp_info))
        .route("/api/templates", get(list_templates))
        .route("/api/resumes", get(list_resumes).post(create_resume))
        .route("/api/resumes/{id}", get(get_resume).put(save_resume).delete(delete_resume))
        .route("/api/resumes/{id}/version", get(resume_version))
        .route("/api/resumes/{id}/duplicate", post(duplicate_resume))
        .route(
            "/api/resumes/{id}/photo",
            get(get_photo).put(upload_photo).delete(delete_photo),
        )
        .route("/api/resumes/{id}/preview", post(preview))
        .route("/api/resumes/{id}/pdf", get(download_pdf))
        .route("/api/resumes/{id}/thumbnail.png", get(thumbnail))
        .route("/api/resumes/{id}/export.json", get(export_json))
        .fallback(static_asset)
        .layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES + 1024 * 1024))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(AppState { store, mcp })
}

/// Bind `addr` (use port 0 for a random free port) and return the bound
/// address with a future that serves requests until it is dropped.
pub async fn bind(
    router: Router,
    addr: SocketAddr,
) -> anyhow::Result<(SocketAddr, impl Future<Output = std::io::Result<()>>)> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    Ok((local, axum::serve(listener, router).into_future()))
}

pub async fn serve(store: Store, addr: SocketAddr, open_browser: bool) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let url = format!("http://{}", listener.local_addr()?);
    println!("Resume editor running at {url}");
    println!("Data directory: {}", store.root().display());
    if open_browser {
        let _ = open::that(&url);
    }
    axum::serve(listener, router(store))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

// ── Errors ──────────────────────────────────────────────────────────────

struct ApiError(StatusCode, String);

impl ApiError {
    fn not_found() -> Self {
        Self(StatusCode::NOT_FOUND, "resume not found".into())
    }
    fn bad_request(err: impl std::fmt::Display) -> Self {
        Self(StatusCode::BAD_REQUEST, err.to_string())
    }
    fn render(err: impl std::fmt::Display) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, err.to_string())
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        tracing::error!("{err:#}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

impl AppState {
    fn require(&self, id: &str) -> ApiResult<()> {
        if self.store.exists(id) { Ok(()) } else { Err(ApiError::not_found()) }
    }

    /// Run a blocking store/render job off the async runtime.
    async fn blocking<T: Send + 'static>(
        &self,
        f: impl FnOnce(Store) -> ApiResult<T> + Send + 'static,
    ) -> ApiResult<T> {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || f(store))
            .await
            .map_err(|e| ApiError::from(anyhow::anyhow!("worker panicked: {e}")))?
    }
}

// ── Handlers ────────────────────────────────────────────────────────────

async fn list_templates() -> impl IntoResponse {
    Json(templates::TEMPLATES)
}

async fn list_resumes(State(app): State<AppState>) -> ApiResult<impl IntoResponse> {
    Ok(Json(app.blocking(|s| Ok(s.list()?)).await?))
}

/// Create a resume. An empty body creates a blank one; a JSON body imports it.
async fn create_resume(State(app): State<AppState>, body: Bytes) -> ApiResult<impl IntoResponse> {
    let resume = if body.iter().all(u8::is_ascii_whitespace) {
        Resume::default()
    } else {
        serde_json::from_slice::<Resume>(&body).map_err(ApiError::bad_request)?
    };
    let created = app.blocking(move |s| Ok(s.create(resume)?)).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn get_resume(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    Ok(Json(app.blocking(move |s| Ok(s.get(&id)?)).await?))
}

async fn save_resume(
    State(app): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(mut resume): Json<Resume>,
) -> ApiResult<Response> {
    app.require(&id)?;
    resume.id = id;
    let base = headers
        .get(BASE_VERSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let result = app.blocking(move |s| Ok(s.save_if(resume, base.as_deref()))).await?;
    match result {
        Ok(saved) => Ok(Json(saved).into_response()),
        Err(SaveError::Conflict(current)) => Ok((
            StatusCode::CONFLICT,
            Json(json!({ "error": "resume was changed elsewhere", "current": current })),
        )
            .into_response()),
        Err(SaveError::Other(err)) => Err(err.into()),
    }
}

/// Cheap endpoint the editor polls to notice changes made outside it.
async fn resume_version(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    let updated_at = app.blocking(move |s| Ok(s.version(&id)?)).await?;
    Ok(Json(json!({ "updated_at": updated_at })))
}

async fn mcp_info(State(app): State<AppState>) -> impl IntoResponse {
    Json(json!({ "launch": app.mcp, "data_dir": app.store.root() }))
}

async fn delete_resume(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    app.blocking(move |s| Ok(s.delete(&id)?)).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn duplicate_resume(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    let copy = app.blocking(move |s| Ok(s.duplicate(&id)?)).await?;
    Ok((StatusCode::CREATED, Json(copy)))
}

async fn get_photo(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    app.require(&id)?;
    let photo = app.blocking(move |s| Ok(s.photo(&id)?)).await?.ok_or_else(ApiError::not_found)?;
    let mime = mime_guess::from_ext(&photo.extension).first_or_octet_stream();
    Ok((
        [(header::CONTENT_TYPE, mime.to_string()), (header::CACHE_CONTROL, "no-cache".into())],
        photo.bytes,
    )
        .into_response())
}

async fn upload_photo(
    State(app): State<AppState>,
    Path(id): Path<String>,
    body: Bytes,
) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    let saved = app
        .blocking(move |s| s.set_photo(&id, &body).map_err(ApiError::bad_request))
        .await?;
    Ok(Json(saved))
}

async fn delete_photo(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    Ok(Json(app.blocking(move |s| Ok(s.remove_photo(&id)?)).await?))
}

/// Render the posted (possibly unsaved) resume to one SVG per page.
async fn preview(
    State(app): State<AppState>,
    Path(id): Path<String>,
    Json(mut resume): Json<Resume>,
) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    let pages = app
        .blocking(move |s| {
            resume.id = id.clone();
            resume.normalize();
            let photo = s.photo(&id)?;
            let doc = resume_core::compile(&resume, photo.as_ref()).map_err(ApiError::render)?;
            Ok(doc.svg_pages())
        })
        .await?;
    Ok(Json(json!({ "pages": pages })))
}

async fn download_pdf(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    app.require(&id)?;
    let (name, pdf) = app
        .blocking(move |s| {
            let (resume, pdf) = crate::render_pdf(&s, &id).map_err(ApiError::render)?;
            Ok((file_stem(&resume), pdf))
        })
        .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}.pdf\"")),
        ],
        pdf,
    )
        .into_response())
}

async fn thumbnail(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    app.require(&id)?;
    let png = app
        .blocking(move |s| {
            let resume = s.get(&id)?;
            let photo = s.photo(&id)?;
            let doc = resume_core::compile(&resume, photo.as_ref()).map_err(ApiError::render)?;
            let mut pages = doc.png_pages(1.2).map_err(ApiError::render)?;
            Ok(pages.swap_remove(0))
        })
        .await?;
    Ok(([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "no-cache")], png).into_response())
}

async fn export_json(State(app): State<AppState>, Path(id): Path<String>) -> ApiResult<Response> {
    app.require(&id)?;
    let resume = app.blocking(move |s| Ok(s.get(&id)?)).await?;
    let body = serde_json::to_vec_pretty(&resume).map_err(|e| ApiError::from(anyhow::Error::from(e)))?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/json".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}.json\"", file_stem(&resume))),
        ],
        body,
    )
        .into_response())
}

async fn static_asset(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match Assets::get(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let mut res = (StatusCode::OK, file.data.into_owned()).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_str(mime.as_ref()).unwrap());
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            res
        }
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}
