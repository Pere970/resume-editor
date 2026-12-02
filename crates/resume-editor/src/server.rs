//! HTTP API and the embedded web editor.

use std::net::SocketAddr;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use resume_core::{templates, Resume};
use rust_embed::Embed;
use serde_json::json;

use crate::store::{Store, MAX_PHOTO_BYTES};

#[derive(Embed)]
#[folder = "web/"]
struct Assets;

#[derive(Clone)]
struct AppState {
    store: Store,
}

pub fn router(store: Store) -> Router {
    Router::new()
        .route("/api/templates", get(list_templates))
        .route("/api/resumes", get(list_resumes).post(create_resume))
        .route("/api/resumes/{id}", get(get_resume).put(save_resume).delete(delete_resume))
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
        .with_state(AppState { store })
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
    Json(mut resume): Json<Resume>,
) -> ApiResult<impl IntoResponse> {
    app.require(&id)?;
    resume.id = id;
    Ok(Json(app.blocking(move |s| Ok(s.save(resume)?)).await?))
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
            let resume = s.get(&id)?;
            let photo = s.photo(&id)?;
            let doc = resume_core::compile(&resume, photo.as_ref()).map_err(ApiError::render)?;
            Ok((file_stem(&resume), doc.pdf().map_err(ApiError::render)?))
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

/// A safe download file name such as `Jane_Doe_CV`.
fn file_stem(resume: &Resume) -> String {
    let base = if resume.full_name().is_empty() { resume.name.clone() } else { resume.full_name() };
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if cleaned.is_empty() { "resume".into() } else { format!("{cleaned}_CV") }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_stems() {
        let mut r = Resume::default();
        r.personal.first_name = "Pere Joan".into();
        r.personal.last_name = "Palou-Pons".into();
        assert_eq!(file_stem(&r), "Pere_Joan_Palou_Pons_CV");
        assert_eq!(file_stem(&Resume { name: "".into(), ..Default::default() }), "resume");
    }
}
