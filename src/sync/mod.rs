mod changelog;
mod extensions;
mod opts;
mod release;
mod static_files;

use anyhow::Result;
use std::time::{SystemTime, UNIX_EPOCH};

pub use opts::SyncOpts;

use crate::mirror::MirrorDirectory;
use crate::model::MirrorMetadata;
use crate::sync::changelog::{SyncChangelogOptions, sync_changelogs};
use crate::sync::extensions::{SyncExtensionsOptions, sync_extensions};
use crate::sync::release::{SyncReleaseOptions, sync_release};
use crate::sync::static_files::{SyncStaticFilesOptions, sync_static_files};

pub async fn zom_sync(opts: SyncOpts) -> Result<()> {
    log::debug!("running sync with options {opts:?}");
    log::info!("syncing directory '{}'", opts.mirror_directory.display());

    let dir = MirrorDirectory::new(&opts.mirror_directory);
    dir.create_dir()?;
    dir.check_valid()?;

    let last_sync = now_secs()?;
    let previous_last_success = dir
        .read_metadata()
        .await
        .map_or(0, |metadata| metadata.last_success);

    if let Err(e) = dir
        .write_metadata(&MirrorMetadata {
            last_sync,
            last_success: previous_last_success,
        })
        .await
    {
        log::warn!("could not record sync start in metadata: {e}");
    }

    sync_release(
        opts.assets,
        SyncReleaseOptions {
            release_dir: dir.releases_dir().to_path_buf(),
            upstream_url: opts.upstream_cloud_url,
            max_parallel_releases_downloads: opts.max_parallel_releases_downloads,
        },
    )
    .await?;

    sync_changelogs(SyncChangelogOptions {
        upstream_url: opts.upstream_zed_url.clone(),
        release_dir: dir.releases_dir().to_path_buf(),
    })
    .await?;

    sync_extensions(SyncExtensionsOptions {
        extension_dir: dir.extensions_dir().to_path_buf(),
        max_parallel_extensions_downloads: opts.max_parallel_extensions_downloads,
        max_schema_version: opts.max_schema_version,
        max_wasm_api_version: opts.max_wasm_api_version,
        min_schema_version: opts.min_schema_version,
        min_wasm_api_version: opts.min_wasm_api_version,
        upstream_url: opts.upstream_api_url,
    })
    .await?;

    sync_static_files(SyncStaticFilesOptions {
        static_files_dir: dir.static_files_dir().to_path_buf(),
        upstream_zed_url: opts.upstream_zed_url,
    })
    .await?;

    // Sync completed: record the success (best-effort).
    if let Err(e) = dir
        .write_metadata(&MirrorMetadata {
            last_sync,
            last_success: now_secs()?,
        })
        .await
    {
        log::warn!("could not record sync success in metadata: {e}");
    }

    Ok(())
}

fn now_secs() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| anyhow::anyhow!("system clock is before unix epoch: {e}"))?
        .as_secs())
}
