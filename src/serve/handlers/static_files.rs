use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, HeaderValue, Response},
    response::IntoResponse,
};
use jiff::{Timestamp, tz::Offset};
use minijinja::context;
use reqwest::header::CONTENT_TYPE;
use tokio::fs;

use crate::{
    serve::{compute_basepath_from_headers, handlers::ZomApiResult, state::AppState},
    utils::{SafeJoin, list_dir},
};

static ZED_CLOUD_ADDR: &str = "https://cloud.zed.dev";

pub async fn serve_installation_script(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> ZomApiResult<impl IntoResponse> {
    let zed_install_script_content =
        fs::read_to_string(state.dir.static_files_dir().safe_join("install.sh")?).await?;

    let base_url: String = state.base_url.as_ref().map_or_else(
        || compute_basepath_from_headers(&headers),
        std::string::ToString::to_string,
    );

    // We need to replace upstream Zed domain name by ours to ensure that the script will load correctly.
    Ok(Response::new(Body::new(
        zed_install_script_content.replace(ZED_CLOUD_ADDR, &base_url),
    )))
}

pub async fn serve_index(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> ZomApiResult<impl IntoResponse> {
    let base_url = state.base_url.as_ref().map_or_else(
        || compute_basepath_from_headers(&headers),
        std::borrow::ToOwned::to_owned,
    );

    let nb_extensions = count_dir(state.dir.extensions_dir()).await;
    let nb_releases = count_dir(state.dir.releases_dir()).await;
    let metadata = state.dir.read_metadata().await;

    let last_sync = format_timestamp(metadata.as_ref().map(|m| m.last_sync), "unknown");
    let last_success = format_timestamp(metadata.as_ref().map(|m| m.last_success), "never");

    let html = state
        .index_template
        .get_template("index.html")?
        .render(context! {
            base_url,
            nb_extensions,
            nb_releases,
            last_sync,
            last_success,
        })?;

    Ok(axum::response::Html(html))
}

/// Count the entries of a directory, returning `0` when it cannot be read
async fn count_dir(path: &std::path::Path) -> usize {
    match list_dir(path).await {
        Ok(entries) => entries.len(),
        Err(e) => {
            log::error!("could not list directory '{}': {e}", path.display());
            0
        }
    }
}

/// Format a Unix timestamp (seconds) as an UTC date for display, or `fallback`
/// when the timestamp is absent or out of range.
fn format_timestamp(secs: Option<u64>, fallback: &str) -> String {
    let formatted = || -> Option<String> {
        let secs = i64::try_from(secs?).ok()?;
        let ts = Timestamp::from_second(secs).ok()?;
        Some(ts.display_with_offset(Offset::UTC).to_string())
    }();

    formatted.unwrap_or_else(|| fallback.to_string())
}

pub async fn serve_css() -> ZomApiResult<impl IntoResponse> {
    let stylesheet = include_str!("../static/style.css");

    let mut response = Response::new(stylesheet.to_string());
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("text/css"));

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_template_renders() {
        let mut env = minijinja::Environment::new();
        // Insert values raw (no HTML escaping), matching the pre-templating
        // behavior. The default HTML escape mode would also escape `/`, which
        // would corrupt the `install.sh` URLs shown in the page.
        env.set_auto_escape_callback(|_| minijinja::AutoEscape::None);
        env.add_template("index.html", include_str!("../static/index.html.j2"))
            .expect("invalid index template");

        let html = env
            .get_template("index.html")
            .expect("index template not registered")
            .render(context! {
                base_url => "http://example.test",
                nb_extensions => 3usize,
                nb_releases => 2usize,
                last_sync => "2025-08-14 15:18 UTC",
                last_success => "never",
            })
            .expect("rendering the index template failed");

        assert!(html.contains("http://example.test/install.sh"));
        assert!(html.contains(">3</td>"));
        assert!(html.contains(">2</td>"));
        assert!(html.contains("2025-08-14 15:18 UTC"));
        assert!(html.contains("never"));
        // No unsubstituted Jinja placeholders should remain.
        assert!(!html.contains("{{"));
    }
}
