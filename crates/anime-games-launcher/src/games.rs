// SPDX-License-Identifier: GPL-3.0-or-later
//
// anime-games-launcher
// Copyright (C) 2025 - 2026  Nikita Podvirnyi <krypt0nn@dawn.wine>
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde_json::{json, Value as Json};

use agl_core::export::hashes::seahash;
use agl_core::tasks;
use agl_core::network::is_remote;
use agl_core::network::downloader::{Downloader, DownloadOptions};
use agl_packages::hash::Hash;
use agl_packages::storage::Storage;
use agl_packages::lock::Lock as PackageLock;
use agl_runtime::module::ModuleScope;
use agl_games::manifest::GameManifest;
use agl_games::api::GameSandboxInfo;

use crate::config;
use crate::cache;

/// Get sanitized game name from optional manifest's `name` field and manifest
/// downloading URL.
pub fn get_name(name: Option<&str>, manifest_url: &str) -> String {
    match name {
        Some(name) => {
            let hash = seahash::hash(name.as_bytes());

            let name = name.chars()
                .map(|char| {
                    if char.is_ascii_alphanumeric() {
                        char
                    } else {
                        '_'
                    }
                })
                .collect::<String>();

            let name = name.trim_matches('_')
                .replace("__", "_");

            if name.is_empty() {
                format!("{hash:x}")
            } else {
                format!("{hash:x}-{name}")
            }
        }

        None => Hash::digitize(manifest_url.as_bytes()).to_base32()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSandboxLock {
    /// Path to the game data directory.
    pub data_dir: PathBuf,

    /// Environment variables applied to the game process when it's launched
    /// inside the sandbox.
    pub env: HashMap<String, String>
}

impl From<GameSandboxLock> for GameSandboxInfo {
    #[inline]
    fn from(value: GameSandboxLock) -> Self {
        Self {
            data_dir: value.data_dir
        }
    }
}

/// Lock file for a game package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLock {
    /// URL to the game manifest.
    pub url: String,

    /// Manifest of the locked game.
    pub manifest: GameManifest,

    /// Lock of the game package.
    pub lock: PackageLock,

    /// Optional agl-runtime sandbox scope applied to all the runtime modules
    /// used by the game integration.
    pub scope: Option<ModuleScope>,

    /// agl-games sandbox settings applied to the game binary.
    pub sandbox: GameSandboxLock
}

/// Resolve relative path to absolute path.
pub fn resolve_path(base: &str, path: &mut String) -> anyhow::Result<()> {
    if is_remote(path) {
        return Ok(());
    }

    anyhow::ensure!(!path.is_empty(), "invalid local path: {path}");

    if Path::new(path).is_relative() {
        let parent = Path::new(base).parent().context("missing source directory")?;
        *path = parent.join(&*path).to_string_lossy().into_owned();
    }

    Ok(())
}

pub async fn read_manifest(url: &str, path: &Path) -> anyhow::Result<GameManifest> {
    let bytes = tasks::fs::read(path).await?;
    let json = serde_json::from_slice::<Json>(&bytes)
        .context("failed to decode json file with game manifest")?;
    let mut manifest = GameManifest::from_json(&json)
        .context("failed to deserialize game manifest")?;

    let images = &mut manifest.game.images;
    resolve_path(url, &mut images.icon)?;
    resolve_path(url, &mut images.poster)?;
    resolve_path(url, &mut images.background)?;
    for slide in &mut images.slides {
        resolve_path(url, slide)?;
    }
    resolve_path(url, &mut manifest.package.url)?;

    Ok(manifest)
}

impl GameLock {
    pub fn to_json(&self) -> Json {
        json!({
            "format": 1,
            "url": self.url,
            "manifest": self.manifest.to_json(),
            "lock": self.lock.to_json(),
            "scope": self.scope.as_ref()
                .map(ModuleScope::to_json),
            "sandbox": {
                "data_dir": self.sandbox.data_dir,
                "env": self.sandbox.env
            }
        })
    }

    pub fn from_json(
        value: &Json,
        persistent_dir: &Path
    ) -> anyhow::Result<Self> {
        if value.get("format").and_then(Json::as_u64) != Some(1)
            && value.get("version").and_then(Json::as_u64) != Some(1)
        {
            anyhow::bail!("unsupported game lock file format");
        }

        let url = value.get("url")
            .and_then(Json::as_str)
            .map(String::from)
            .ok_or_else(|| anyhow::anyhow!("missing 'url' field in game lock"))?;

        let manifest = value.get("manifest")
            .ok_or_else(|| anyhow::anyhow!("missing 'manifest' field in game lock"))
            .and_then(|game| {
                GameManifest::from_json(game)
                    .map_err(|err| anyhow::anyhow!(err))
            })?;

        let lock = value.get("lock")
            .ok_or_else(|| anyhow::anyhow!("missing 'lock' field in game lock"))
            .and_then(|game| {
                PackageLock::from_json(game)
                    .ok_or_else(|| anyhow::anyhow!("invalid 'lock' field value in game lock"))
            })?;

        let sandbox = value.get("sandbox");

        // If the game data directory is not specified, then use the default
        // one derived from the game name and the persistent files directory.
        let data_dir = sandbox
            .and_then(|sandbox| sandbox.get("data_dir"))
            .and_then(Json::as_str)
            .filter(|data_dir| !data_dir.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                persistent_dir.join(get_name(
                    manifest.game.name.as_deref(),
                    &url
                ))
            });

        let env = sandbox
            .and_then(|sandbox| sandbox.get("env"))
            .and_then(Json::as_object)
            .map(|env| {
                env.iter()
                    .filter_map(|(key, value)| {
                        value.as_str()
                            .map(|value| (key.clone(), value.to_string()))
                    })
                    .collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();

        Ok(Self {
            url,
            manifest,
            lock,

            scope: value.get("scope")
                .and_then(|scope| {
                    if scope.is_null() {
                        None
                    } else {
                        Some(ModuleScope::from_json(scope))
                    }
                }),

            sandbox: GameSandboxLock {
                data_dir,
                env
            }
        })
    }

    /// Read a game lock file from the launcher's games directory.
    pub async fn load(game_name: &str) -> anyhow::Result<Self> {
        let config = config::get().await;

        let path = config.games_path.join(game_name);

        let bytes = tasks::fs::read(&path).await
            .with_context(|| {
                format!("failed to read game lock file {}", path.display())
            })?;

        let value = serde_json::from_slice::<Json>(&bytes)
            .with_context(|| {
                format!("failed to decode game lock file {}", path.display())
            })?;

        let lock = Self::from_json(&value, &config.packages_persistent_path)
            .with_context(|| {
                format!("failed to deserialize game lock file {}", path.display())
            })?;

        Ok(lock)
    }

    /// Write a game lock file to the launcher's games directory.
    pub async fn save(&self, game_name: &str) -> anyhow::Result<()> {
        let config = config::get().await;

        let path = config.games_path.join(game_name);

        tasks::fs::write(
            &path,
            serde_json::to_vec_pretty(&self.to_json())?
        ).await.with_context(|| {
            format!("failed to write game lock file {}", path.display())
        })
    }

    /// Get sanitized game name derived from either game manifest's `name` field
    /// or the manifest's download URL.
    #[inline]
    pub fn name(&self) -> String {
        get_name(self.manifest.game.name.as_deref(), self.url.as_str())
    }

    /// Download game package and manifest files and lock them.
    pub async fn download(
        manifest_url: impl ToString,
        storage: &Storage
    ) -> anyhow::Result<Self> {
        // Prepare files downloader.
        let config = config::get().await;

        let client = config.client_builder()?
            .build()?;

        let downloader = Downloader::from_client(client);

        // Check if manifest is already downloaded or download it.
        let manifest_url = manifest_url.to_string();

        let remote = is_remote(&manifest_url);
        let manifest_path = if remote {
            cache::get_path(&manifest_url)
        } else {
            PathBuf::from(&manifest_url)
        };

        if remote && cache::is_expired(
            &manifest_path,
            config.cache_game_manifests_duration
        ).await? {
            let task = downloader.download_with_options(
                &manifest_url,
                &manifest_path,
                DownloadOptions {
                    continue_download: false,
                    on_update: None,
                    on_finish: None
                }
            );

            task.wait().await
                .context("failed to download game manifest")?;
        }

        // Read manifest file.
        let manifest = read_manifest(&manifest_url, &manifest_path).await?;

        // Install game package.
        let result = storage.install_packages(&downloader, [
            manifest.package.url.clone()
        ]).await;

        let lock = match result {
            Ok(lock) => lock,
            Err(err) => {
                return Err(anyhow::anyhow!(err)
                    .context("failed to install game package"));
            }
        };

        let data_dir = config.packages_persistent_path.join(get_name(
            manifest.game.name.as_deref(),
            &manifest_url
        ));

        Ok(Self {
            url: manifest_url,
            manifest,
            lock,
            scope: None,
            sandbox: GameSandboxLock {
                data_dir,
                env: HashMap::new()
            }
        })
    }
}
