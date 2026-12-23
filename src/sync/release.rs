use std::num::NonZeroUsize;
use std::path;
use std::str;
use std::sync::Arc;

use anyhow::{Context, Result};
use futures::StreamExt;
use serde::Deserialize;
use tempfile::TempDir;
use tokio::fs;

use crate::model::Asset;
use crate::utils::SafeJoin;
use crate::utils::cleanup_staging_leftovers;
use crate::utils::download_to_file;

pub struct SyncReleaseOptions {
    pub upstream_url: String,
    pub release_dir: path::PathBuf,
    pub max_parallel_releases_downloads: NonZeroUsize,
}

pub async fn sync_release(assets: Vec<Asset>, opts: SyncReleaseOptions) -> Result<()> {
    let http_client = reqwest::Client::new();
    let opts = Arc::new(opts);

    log::info!(
        "starting release sync with max parallel count {}",
        opts.max_parallel_releases_downloads
    );

    cleanup_staging_leftovers(&opts.release_dir).await;

    let mut releases_downloads = futures::stream::iter(assets)
        .map(|asset| {
            let http_client = http_client.clone();
            let opts = Arc::clone(&opts);
            let asset_string = asset.to_string();

            async move {
                fetch_single_asset(asset, http_client, opts)
                    .await
                    .with_context(|| asset_string)
            }
        })
        .buffer_unordered(opts.max_parallel_releases_downloads.get());

    let mut error_count = 0;
    while let Some(res) = releases_downloads.next().await {
        if let Err(e) = res {
            error_count += 1;
            log::error!("error downloading {e}: {}", e.root_cause());
        }
    }

    log::info!("release sync complete ({error_count} errors)");

    Ok(())
}

#[derive(Deserialize)]
struct ReleaseAssetResponse {
    version: String,
    url: String,
}

async fn fetch_single_asset(
    asset: Asset,
    http_client: reqwest::Client,
    opts: Arc<SyncReleaseOptions>,
) -> Result<Asset> {
    let res = http_client
        .get(format!(
            "{}/releases/stable/latest/asset",
            opts.upstream_url
        ))
        .query(&[
            ("asset", &asset.name),
            ("os", &asset.os),
            ("arch", &asset.arch),
        ])
        .send()
        .await?
        .error_for_status()?;
    let raw_json_body = res.bytes().await?;

    let manifest: ReleaseAssetResponse = serde_json::from_slice(&raw_json_body)?;

    let version_dir = opts.release_dir.safe_join(&manifest.version)?;
    fs::create_dir_all(&version_dir).await?;

    let target_file = version_dir.safe_join(asset.filename())?;
    if fs::try_exists(&target_file).await? {
        log::debug!("skipping {asset}: already downloaded");
        return Ok(asset);
    }
    log::info!("downloading {asset} version {}", manifest.version);

    let staging = TempDir::with_prefix_in(format!("{}.tmp", asset.name), &version_dir)?;
    let staged_file = staging.path().join(asset.filename());

    download_to_file(http_client.get(manifest.url), &staged_file).await?;

    fs::rename(&staged_file, &target_file).await?;

    log::info!("download complete {asset} version {}", manifest.version);
    Ok::<Asset, anyhow::Error>(asset)
}
