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

use std::io::Read;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use adw::prelude::*;

use relm4::prelude::*;
use relm4::actions::*;

use serde_json::Value as Json;
use anyhow::Context;

use agl_core::tasks;
use agl_core::network::is_remote;
use agl_core::network::downloader::{Downloader, DownloadOptions};
use agl_locale::string::LocalizableString;
use agl_packages::hash::Hash;
use agl_packages::storage::Storage;
use agl_runtime::mlua::prelude::*;
use agl_runtime::scopes_list::ScopesList;
use agl_runtime::api::{ApiOptions, ApiContext};
use agl_runtime::api::bytes::Bytes;

#[cfg(feature = "torrent-api")]
use agl_runtime::api::torrent_api::{TorrentServer, TorrentServerOptions};

#[cfg(feature = "portal-api")]
use agl_runtime::api::portal_api::{
    ToastOptions, NotificationOptions, DialogOptions, DialogButtonStatus
};

use agl_runtime::runtime::{Runtime, ModulePaths};
use agl_games::manifest::{GamesRegistryManifest, GameManifest};
use agl_games::api::{
    GameVariant, GameIntegration, ActionsPipeline, GameLaunchInfo,
    GameComponentsGroup, GameSettingsGroup
};
use agl_games::sandbox::{SandboxOptions, SandboxMountOption};

use crate::{consts, config, cache, games, i18n};
use crate::games::{GameLock, GameSandboxLock};
use crate::ui::dialogs;
use crate::ui::windows::about::AboutWindow;
use crate::ui::windows::game_components::{
    GameComponentsWindow,
    GameComponentsWindowInput,
    GameComponentsWindowOutput
};
use crate::ui::windows::game_apply_components::{
    GameApplyComponentsWindow,
    GameApplyComponentsWindowInput,
    GameApplyComponentsWindowOutput,
    ApplyComponentInfo
};
use crate::ui::windows::game_settings::{
    GameSettingsWindow,
    GameSettingsWindowInput,
    GameSettingsWindowOutput
};
use crate::ui::windows::game_sandbox::{
    GameSandboxWindow,
    GameSandboxWindowInput,
    GameSandboxWindowOutput
};
use crate::ui::windows::game_actions_pipeline::{
    GameActionsPipelineWindow,
    GameActionsPipelineWindowInput,
    GameActionsPipelineWindowOutput
};
use crate::ui::windows::game_running::{GameRunningWindow, GameRunningWindowMsg};

pub mod store_page;
pub mod library_page;

use store_page::{StorePage, StorePageInput, StorePageOutput};
use library_page::{LibraryPage, LibraryPageInput, LibraryPageOutput};

relm4::new_action_group!(WindowActionGroup, "win");

// relm4::new_stateless_action!(LauncherFolder, WindowActionGroup, "launcher_folder");
// relm4::new_stateless_action!(GameFolder, WindowActionGroup, "game_folder");
// relm4::new_stateless_action!(ConfigFile, WindowActionGroup, "config_file");
// relm4::new_stateless_action!(DebugFile, WindowActionGroup, "debug_file");

relm4::new_stateless_action!(About, WindowActionGroup, "about");

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum MainWindowMsg {
    OpenAboutWindow,

    SetLoadingStatus(Option<String>),

    AddScopesList(ScopesList),

    AddStorePageGame {
        /// Unique game name.
        name: String,

        /// URL to the game's manifest file.
        manifest_url: String,

        /// Game static info.
        manifest: GameManifest
    },

    AddLibraryPageGame {
        /// Unique game name.
        name: String,

        /// Game package lock.
        lock: GameLock,

        /// If true, launcher failed to update game package at startup.
        outdated: bool
    },

    /// Delete game package for the given game name.
    DeleteGamePackage(String),

    #[cfg(feature = "portal-api")]
    ShowToast(ToastOptions),

    #[cfg(feature = "portal-api")]
    ShowNotification(NotificationOptions),

    #[cfg(feature = "portal-api")]
    ShowDialog(DialogOptions),

    SetShowBackButton(bool),
    GoBackButtonClicked,

    ShowLibraryGameWithUrl(String),

    ScheduleGameActionsPipeline {
        game_name: String,
        game_title: String,
        actions_pipeline: Arc<ActionsPipeline>
    },

    ScheduleApplyGameComponents {
        game_integration: Arc<GameIntegration>,
        game_variant: GameVariant,

        game_name: String,
        game_title: String,

        install_components: Box<[ApplyComponentInfo]>,
        uninstall_components: Box<[ApplyComponentInfo]>,

        /// Delete game package after applying these components.
        delete_game_package: bool
    },

    OpenGameComponentsWindow {
        integration: Arc<GameIntegration>,
        variant: GameVariant,
        game_name: String,
        game_title: String,
        layout: Box<[GameComponentsGroup]>
    },

    OpenGameSettingsWindow {
        integration: Arc<GameIntegration>,
        variant: GameVariant,
        layout: Box<[GameSettingsGroup]>
    },

    OpenGameSandboxWindow {
        game_name: String,
        integration: Arc<GameIntegration>,
        variant: GameVariant,
        sandbox: GameSandboxLock
    },

    /// Save new game sandbox settings to the game lock file.
    SetGameSandbox {
        game_name: String,
        sandbox: GameSandboxLock
    },

    LaunchGame {
        game_title: String,
        game_launch_info: GameLaunchInfo,
        sandbox: GameSandboxLock
    },

    ReloadSelectedLibraryGameInfo {
        launch_info: bool,
        actions_pipeline: bool,
        components_layout: bool,
        tools_layout: bool,
        settings_layout: bool
    }
}

pub struct MainWindow {
    about_window: AsyncController<AboutWindow>,
    store_page: AsyncController<StorePage>,
    library_page: AsyncController<LibraryPage>,
    game_components_window: AsyncController<GameComponentsWindow>,
    game_apply_components_window: AsyncController<GameApplyComponentsWindow>,
    game_settings_window: AsyncController<GameSettingsWindow>,
    game_sandbox_window: AsyncController<GameSandboxWindow>,
    game_actions_pipeline_window: AsyncController<GameActionsPipelineWindow>,
    game_running_window: AsyncController<GameRunningWindow>,

    window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    view_stack: adw::ViewStack,

    loading_status: Option<String>,

    show_back_button: bool,

    storage: Storage,
    runtime: Runtime,
    scopes_list: ScopesList,

    /// Module keys of the loaded game integrations by game name.
    game_modules: HashMap<String, Vec<String>>
}

impl std::fmt::Debug for MainWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MainWindow")
            .field("about_window", &self.about_window)
            .field("store_page", &self.store_page)
            .field("library_page", &self.library_page)
            .field("game_components_window", &self.game_components_window)
            .field("game_apply_components_window", &self.game_apply_components_window)
            .field("game_settings_window", &self.game_settings_window)
            .field("game_actions_pipeline_window", &self.game_actions_pipeline_window)
            .field("game_running_window", &self.game_running_window)
            .field("window", &self.window)
            .field("toast_overlay", &self.toast_overlay)
            .field("view_stack", &self.view_stack)
            .field("loading_status", &self.loading_status)
            .field("show_back_button", &self.show_back_button)
            .field("storage", &self.storage)
            .field("runtime", &"Runtime")
            .field("scopes_list", &self.scopes_list)
            .field("game_modules", &self.game_modules)
            .finish()
    }
}

#[relm4::component(pub, async)]
impl SimpleAsyncComponent for MainWindow {
    type Init = ();
    type Input = MainWindowMsg;
    type Output = ();

    menu! {
        main_menu: {
            section! {
                #[allow(unused_braces)]
                (i18n!("about_launcher").unwrap_or("About")) => About
            }
        }
    }

    view! {
        #[root]
        adw::ApplicationWindow {
            set_title: Some("Anime Games Launcher"),
            set_size_request: (1200, 800),

            add_css_class?: consts::APP_DEBUG.then_some("devel"),

            #[local_ref]
            _toast_overlay -> adw::ToastOverlay {
                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,

                        #[watch]
                        set_visible: model.loading_status.is_some(),

                        adw::HeaderBar {
                            add_css_class: "flat"
                        },

                        adw::StatusPage {
                            set_vexpand: true,
                            set_hexpand: true,

                            set_icon_name: Some(consts::APP_ID),

                            set_title: i18n!("loading").unwrap_or("Loading"),

                            #[watch]
                            set_description: model.loading_status.as_deref()
                        }
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,

                        #[watch]
                        set_visible: model.loading_status.is_none(),

                        adw::HeaderBar {
                            pack_start = &gtk::Button {
                                set_icon_name: "go-previous-symbolic",
                                add_css_class: "flat",

                                #[watch]
                                set_visible: model.show_back_button,

                                connect_clicked => MainWindowMsg::GoBackButtonClicked
                            },

                            pack_end = &gtk::MenuButton {
                                set_icon_name: "open-menu-symbolic",
                                set_menu_model: Some(&main_menu)
                            },

                            #[wrap(Some)]
                            set_title_widget = &adw::ViewSwitcher {
                                set_policy: adw::ViewSwitcherPolicy::Wide,

                                set_stack: Some(_view_stack)
                            }
                        },

                        #[local_ref]
                        _view_stack -> adw::ViewStack {
                            add = &gtk::Box {
                                set_vexpand: true,
                                set_hexpand: true,

                                model.store_page.widget(),
                            } -> {
                                set_title: Some(i18n!("games_store")
                                    .unwrap_or("Store")),

                                set_name: Some("store"),
                                set_icon_name: Some("shopping-cart-symbolic")
                            },

                            add = &gtk::Box {
                                set_vexpand: true,
                                set_hexpand: true,

                                model.library_page.widget(),
                            } -> {
                                set_title: Some(i18n!("games_library")
                                    .unwrap_or("Library")),

                                set_name: Some("library"),
                                set_icon_name: Some("applications-games-symbolic")
                            }
                        }
                    }
                }
            }
        }
    }

    async fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: AsyncComponentSender<Self>
    ) -> AsyncComponentParts<Self> {
        let config = config::startup();

        let lua = Lua::new();

        // Set runtime memory limit.
        if config.runtime_memory_limit > 0 {
            lua.set_memory_limit(config.runtime_memory_limit)
                .expect("failed to set packages runtime memory limit");
        }

        let reqwest_client = config.client_builder()
            .and_then(|client| {
                client.build()
                    .map_err(|err| anyhow::anyhow!(err))
            })
            .expect("failed to build network client");

        let storage = Storage::open(&config.packages_resources_path)
            .expect("failed to open packages storage");

        #[cfg(feature = "torrent-api")]
        let torrent_server = config.runtime_torrent_enable.then(|| {
            TorrentServer::start(TorrentServerOptions {
                default_folder: config.packages_temporary_path.clone(),

                socks_proxy: match config.general_network_proxy.clone() {
                    Some(proxy) if proxy.starts_with("socks") => Some(proxy),
                    _ => None
                },

                trackers: config.runtime_torrent_trackers.iter()
                    .cloned()
                    .collect(),

                blocklist_url: config.runtime_torrent_blocklist_url.clone(),
                enable_dht: config.runtime_torrent_enable_dht
            })
        });

        fn translate(str: LocalizableString) -> String {
            let config = tasks::block_on(config::get());

            let str = match config.language() {
                Ok(lang) => str.translate(&lang),
                Err(_) => str.default_translation()
            };

            str.to_string()
        }

        let options = ApiOptions {
            lua,
            reqwest_client,

            #[cfg(feature = "torrent-api")]
            torrent_server,

            #[cfg(feature = "portal-api")]
            show_toast: {
                let sender = sender.clone();

                Box::new(move |options| {
                    sender.input(MainWindowMsg::ShowToast(options));
                })
            },

            #[cfg(feature = "portal-api")]
            show_notification: {
                let sender = sender.clone();

                Box::new(move |options| {
                    sender.input(MainWindowMsg::ShowNotification(options));
                })
            },

            #[cfg(feature = "portal-api")]
            show_dialog: {
                let sender = sender.clone();

                Box::new(move |options| {
                    sender.input(MainWindowMsg::ShowDialog(options));
                })
            },

            #[cfg(feature = "secrets-api")]
            secrets_file: config.runtime_secrets_path.clone(),

            translate
        };

        let context = ApiContext::default();

        if let Ok(mut private_paths) = context.private_paths.write() {
            private_paths.extend(config.runtime_private_paths.clone());
        }

        let runtime = Runtime::new(options, context)
            .expect("failed to initialize packages runtime");

        let model = Self {
            about_window: AboutWindow::builder()
                .launch(())
                .detach(),

            store_page: StorePage::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    StorePageOutput::SetShowBack(show)
                        => MainWindowMsg::SetShowBackButton(show),

                    StorePageOutput::AddLibraryPageGame { name, lock }
                        => MainWindowMsg::AddLibraryPageGame { name, lock, outdated: false },

                    StorePageOutput::ShowLibraryGameWithUrl(url)
                        => MainWindowMsg::ShowLibraryGameWithUrl(url)
                }),

            library_page: LibraryPage::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    LibraryPageOutput::ScheduleGameActionsPipeline { game_name, game_title, actions_pipeline }
                        => MainWindowMsg::ScheduleGameActionsPipeline { game_name, game_title, actions_pipeline },

                    LibraryPageOutput::OpenGameComponentsWindow { integration, variant, game_name, game_title, layout }
                        => MainWindowMsg::OpenGameComponentsWindow { integration, variant, game_name, game_title, layout },

                    LibraryPageOutput::OpenGameSettingsWindow { integration, variant, layout }
                        => MainWindowMsg::OpenGameSettingsWindow { integration, variant, layout },

                    LibraryPageOutput::OpenGameSandboxWindow { game_name, integration, variant, sandbox }
                        => MainWindowMsg::OpenGameSandboxWindow { game_name, integration, variant, sandbox },

                    LibraryPageOutput::LaunchGame { game_title, game_launch_info, sandbox }
                        => MainWindowMsg::LaunchGame { game_title, game_launch_info, sandbox }
                }),

            game_components_window: GameComponentsWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    GameComponentsWindowOutput::ApplyChanges {
                        game_integration,
                        game_variant,
                        game_name,
                        game_title,
                        install_components,
                        uninstall_components,
                        delete_game_package
                    } => MainWindowMsg::ScheduleApplyGameComponents {
                        game_variant,
                        game_integration,
                        game_name,
                        game_title,
                        install_components,
                        uninstall_components,
                        delete_game_package
                    }
                }),

            game_apply_components_window: GameApplyComponentsWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    // FIXME: this is a hack
                    GameApplyComponentsWindowOutput::UpdateGameInfo(_)
                        => MainWindowMsg::ReloadSelectedLibraryGameInfo {
                            launch_info: true,
                            actions_pipeline: true,
                            components_layout: true,
                            tools_layout: true,
                            settings_layout: true
                        },

                    GameApplyComponentsWindowOutput::DeleteGamePackage(name)
                        => MainWindowMsg::DeleteGamePackage(name)
                }),

            game_settings_window: GameSettingsWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    GameSettingsWindowOutput::ReloadGameInfo {
                        launch_info,
                        actions_pipeline,
                        components_layout,
                        tools_layout,
                        settings_layout
                    } => MainWindowMsg::ReloadSelectedLibraryGameInfo {
                        launch_info,
                        actions_pipeline,
                        components_layout,
                        tools_layout,
                        settings_layout
                    }
                }),

            game_sandbox_window: GameSandboxWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    GameSandboxWindowOutput::SandboxChanged { game_name, sandbox }
                        => MainWindowMsg::SetGameSandbox { game_name, sandbox },

                    GameSandboxWindowOutput::ReloadGameInfo
                        => MainWindowMsg::ReloadSelectedLibraryGameInfo {
                            launch_info: true,
                            actions_pipeline: true,
                            components_layout: true,
                            tools_layout: true,
                            settings_layout: true
                        }
                }),

            game_actions_pipeline_window: GameActionsPipelineWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| match msg {
                    // FIXME: this is a hack
                    GameActionsPipelineWindowOutput::UpdateGameInfo(_)
                        => MainWindowMsg::ReloadSelectedLibraryGameInfo {
                            launch_info: true,
                            actions_pipeline: true,
                            components_layout: true,
                            tools_layout: true,
                            settings_layout: true
                        }
                }),

            game_running_window: GameRunningWindow::builder()
                .launch(())
                .detach(),

            window: root.clone(),
            toast_overlay: adw::ToastOverlay::new(),
            view_stack: adw::ViewStack::new(),

            loading_status: Some(String::new()),

            show_back_button: false,

            storage,
            runtime,

            scopes_list: ScopesList::default(),

            game_modules: HashMap::new()
        };

        // Named like this to supress relm4 view macro warning.
        let _toast_overlay = &model.toast_overlay;
        let _view_stack = &model.view_stack;

        let widgets = view_output!();

        // Connect hamburger menu buttons.
        let mut group = RelmActionGroup::<WindowActionGroup>::new();

        {
            let sender = sender.clone();

            group.add_action::<About>(RelmAction::new_stateless(move |_| {
                sender.input(MainWindowMsg::OpenAboutWindow);
            }));
        }

        model.window.insert_action_group(
            "win",
            Some(&group.into_action_group())
        );

        // Spawn startup task.
        let task = tasks::spawn(async move {
            // Check sandboxing engine availability.

            // TODO: support other sandboxing engines in future.
            if agl_games::sandbox::BWRAP_BINARY.is_none() {
                tracing::warn!("bubblewrap binary is not available; games will be launched without sandboxing");
            }

            // Create default folders.

            tracing::debug!("creating default folders");

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("creating_default_folders")
                    .unwrap_or("Creating default folders")
                    .to_string()
            )));

            tasks::fs::create_dir_all(consts::DATA_DIR.as_path()).await?;
            tasks::fs::create_dir_all(consts::CONFIG_DIR.as_path()).await?;
            tasks::fs::create_dir_all(consts::CACHE_DIR.as_path()).await?;

            tasks::fs::create_dir_all(&config::startup().packages_resources_path).await?;
            tasks::fs::create_dir_all(&config::startup().packages_modules_path).await?;
            tasks::fs::create_dir_all(&config::startup().packages_persistent_path).await?;
            tasks::fs::create_dir_all(&config::startup().packages_temporary_path).await?;
            tasks::fs::create_dir_all(&config::startup().games_path).await?;

            // Update the config file to create it if it didn't exist before.
            // Do it after creating all the folders, including the config one.
            config::set(config::startup()).await?;

            let config = config::startup();
            let lang = config.language();

            // Create network client from config file.
            let client = config::startup()
                .client_builder()
                .context("failed to create network client from the config values")?
                .build()
                .context("failed to build network client")?;

            // Prepare downloader and files cache.
            let downloader = Downloader::from_client(client);

            // Fetch modules scopes lists.

            tracing::debug!(
                scopes_lists = ?config.packages_scopes_lists,
                "fetching modules scopes lists"
            );

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("fetching_modules_scopes_lists")
                    .unwrap_or("Fetching modules scopes lists")
                    .to_string()
            )));

            let mut tasks = Vec::with_capacity(config.packages_scopes_lists.len());
            let mut paths = Vec::with_capacity(config.packages_scopes_lists.len());

            let mut cache_hits = HashSet::new();

            // Either fetch package scopes list or use cached one.
            for url in &config.packages_scopes_lists {
                if !is_remote(url) {
                    anyhow::ensure!(Path::new(url).is_absolute(), "expected an absolute scopes list path: {url}");
                    paths.push(PathBuf::from(url));
                    continue;
                }

                let cache_path = cache::get_path(url);

                cache_hits.insert(cache_path.clone());

                tracing::trace!(?url, ?cache_path, "fetching modules scopes list");

                // If cache for this scopes list is expired - request the list
                // again.
                if cache::is_expired(
                    &cache_path,
                    config.cache_modules_scopes_lists_duration
                ).await? {
                    tracing::trace!(?url, ?cache_path, "modules scopes list cache is expired");

                    let task = downloader.download_with_options(
                        url,
                        &cache_path,
                        DownloadOptions {
                            continue_download: false,
                            on_update: None,
                            on_finish: None
                        }
                    );

                    tasks.push((url, cache_path, task));
                }

                // Otherwise add the cached path.
                else {
                    paths.push(cache_path);
                }
            }

            // Wait for all the modules scopes lists to be downloaded.
            for (url, path, task) in tasks {
                tracing::trace!(?url, ?path, "awaiting modules scopes list downloading");

                match task.wait().await {
                    Ok(_) => {
                        paths.push(path);
                    }

                    Err(err) => {
                        tracing::error!(?url, ?err, "failed to download modules scopes list");

                        // Remove half-downloaded/broken file.
                        let _ = tasks::fs::remove_file(path).await;
                    }
                }
            }

            for path in paths {
                tracing::trace!(?path, "reading modules scopes list");

                let scopes_list = tasks::fs::read(path).await?;

                let scopes_list = serde_json::from_slice::<Json>(&scopes_list)
                    .context("failed to decode json file with modules scopes list")?;

                let scopes_list = ScopesList::from_json(&scopes_list)
                    .context("failed to deserialize modules scopes list")?;

                sender.input(MainWindowMsg::AddScopesList(scopes_list));
            }

            // Fetch game registries.

            tracing::debug!(
                registries = ?config.games_registries,
                "fetching games registries"
            );

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("fetching_games_registries")
                    .unwrap_or("Fetching games registries")
                    .to_string()
            )));

            let mut tasks = Vec::with_capacity(config.games_registries.len());
            let mut paths = Vec::with_capacity(config.games_registries.len());

            // Either fetch game registry manifest or use cached one.
            for (i, url) in config.games_registries.iter().enumerate() {
                // Push directly if the registry is a local path.
                if !is_remote(url) {
                    anyhow::ensure!(Path::new(url).is_absolute(), "expected an absolute registry path: {url}");
                    paths.push((i, PathBuf::from(url)));
                    continue;
                }

                let cache_path = cache::get_path(url);

                cache_hits.insert(cache_path.clone());

                tracing::trace!(?url, ?cache_path, "fetching game registry");

                // If cache for this registry is expired - request the registry
                // value again.
                if cache::is_expired(
                    &cache_path,
                    config.cache_game_registries_duration
                ).await? {
                    tracing::trace!(?url, ?cache_path, "game registry cache is expired");

                    let task = downloader.download_with_options(
                        url,
                        &cache_path,
                        DownloadOptions {
                            continue_download: false,
                            on_update: None,
                            on_finish: None
                        }
                    );

                    tasks.push((url, cache_path, task, i));
                }

                // Otherwise add the cached path.
                else {
                    paths.push((i, cache_path));
                }
            }

            // Wait for all the game registries to be downloaded.
            for (url, path, task, i) in tasks {
                tracing::trace!(?url, ?path, "awaiting game registry downloading");

                match task.wait().await {
                    Ok(_) => {
                        paths.push((i, path));
                    }

                    Err(err) => {
                        tracing::error!(?url, ?err, "failed to download games registries");

                        // Remove half-downloaded/broken file.
                        let _ = tasks::fs::remove_file(path).await;
                    }
                }
            }

            // Restore original games registries order.
            paths.sort_by_key(|(i, _)| *i);

            let mut games_manifests = Vec::with_capacity(paths.len());

            for (i, path) in paths {
                tracing::trace!(?path, "reading game registry");

                let registry = tasks::fs::read(path).await?;

                let registry = serde_json::from_slice::<Json>(&registry)
                    .context("failed to decode json file with games registry")?;

                let registry = GamesRegistryManifest::from_json(&registry)
                    .context("failed to deserialize games registry")?;

                // List all the games manifests' URLs and whether they're
                // featured.
                for mut game in registry.games {
                    games::resolve_path(&config.games_registries[i], &mut game.url)?;

                    match games_manifests.iter_mut().find(|(url, _)| url == &game.url) {
                        Some((_, featured)) => *featured |= game.featured,
                        None => games_manifests.push((game.url, game.featured))
                    }
                }
            }

            // Fetch game manifests.

            tracing::debug!(
                manifests = ?games_manifests,
                "fetching games manifests"
            );

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("fetching_games_manifests")
                    .unwrap_or("Fetching games manifests")
                    .to_string()
            )));

            let mut tasks = Vec::with_capacity(games_manifests.len());
            let mut paths = Vec::with_capacity(games_manifests.len());

            // Iterate over the list of game manifests URLs.
            for (i, (url, is_featured)) in games_manifests.into_iter().enumerate() {
                // Push directly if the manifest is a local path.
                if !is_remote(&url) {
                    let path = PathBuf::from(&url);
                    paths.push((i, url, path, is_featured));
                    continue;
                }

                let cache_path = cache::get_path(&url);

                cache_hits.insert(cache_path.clone());

                tracing::trace!(?url, ?cache_path, "fetching game manifest");

                // If cache for this game manifest is expired - request the
                // manifest again.
                if cache::is_expired(
                    &cache_path,
                    config.cache_game_manifests_duration
                ).await? {
                    tracing::trace!(?url, ?cache_path, "game manifest cache is expired");

                    let task = downloader.download_with_options(
                        &url,
                        &cache_path,
                        DownloadOptions {
                            continue_download: false,
                            on_update: None,
                            on_finish: None
                        }
                    );

                    tasks.push((
                        i,
                        url,
                        is_featured,
                        cache_path,
                        task
                    ));
                }

                // Otherwise add the cached path and info.
                else {
                    paths.push((i, url, cache_path, is_featured));
                }
            }

            // Wait for all the game manifests to be downloaded.
            for (i, url, is_featured, path, task) in tasks {
                tracing::trace!(?url, ?path, "awaiting game manifest downloading");

                match task.wait().await {
                    Ok(_) => {
                        paths.push((i, url, path, is_featured));
                    }

                    Err(err) => {
                        tracing::error!(?url, ?err, "failed to download game manifest");

                        // Remove half-downloaded/broken file.
                        let _ = tasks::fs::remove_file(path).await;
                    }
                }
            }

            // Restore original games manifests order.
            paths.sort_by_key(|(i, _, _, _)| *i);

            // Clear cache.

            tracing::debug!("clear cache");

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("clearing_cache")
                    .unwrap_or("Clearing cache")
                    .to_string()
            )));

            let mut entries = tasks::fs::read_dir(consts::CACHE_DIR.as_path()).await?;

            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();

                if cache_hits.contains(&path) {
                    continue;
                }

                let metadata = entry.metadata().await?;

                if let Ok(timestamp) = metadata.modified()
                    .or_else(|_| metadata.created())
                    && timestamp.elapsed()
                        .map(|elapsed| elapsed > config.cache_collect_garbage_after)
                        .unwrap_or(true)
                {
                    tracing::trace!(?path, "remove expired cache entry");

                    if metadata.is_dir() {
                        tasks::fs::remove_dir_all(path).await?;
                    } else {
                        tasks::fs::remove_file(path).await?;
                    }
                }
            }

            // Add store page games.

            tracing::debug!(?paths, "adding store page games");

            let mut games = Vec::with_capacity(paths.len());

            // Read games manifests.
            for (_, url, path, is_featured) in paths {
                tracing::trace!(?url, ?path, "reading game manifest");

                let manifest = games::read_manifest(&url, &path).await?;

                let name = games::get_name(
                    manifest.game.name.as_deref(),
                    url.as_str()
                );

                // If there's yet no game with the same name then add it.
                if !games.iter().any(|(game_name, _, _, _)| game_name == &name) {
                    games.push((name, url, is_featured, manifest));
                }

                else {
                    tracing::warn!(
                        ?url,
                        ?name,
                        title = manifest.game.title.default_translation(),
                        "a game with the same name has already been added to the store page"
                    );
                }
            }

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("adding_store_page_games")
                    .unwrap_or("Adding store page games")
                    .to_string()
            )));

            // Load added game packages locks.

            tracing::debug!("loading added game packages locks");

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("loading_added_games")
                    .unwrap_or("Loading added games")
                    .to_string()
            )));

            let storage = Storage::open(&config::startup().packages_resources_path)
                .context("failed to open packages storage")?;

            let mut resources = HashSet::new();

            let preferred_urls: HashMap<String, String> = games.iter()
                .map(|(name, url, _, _)| (name.clone(), url.clone()))
                .collect();

            for entry in config.games_path.read_dir()? {
                let entry = entry?;

                tracing::trace!(
                    path = ?entry.path(),
                    "loading added game package lock"
                );

                let lock = tasks::fs::read(entry.path()).await?;

                let value = serde_json::from_slice::<Json>(&lock)
                    .context("failed to decode json file with game package lock")?;

                let mut lock = GameLock::from_json(
                    &value,
                    &config.packages_persistent_path
                ).context("failed to deserialize game package lock")?;

                let title = match &lang {
                    Ok(lang) => lock.manifest.game.title.translate(lang),
                    Err(_) => lock.manifest.game.title.default_translation()
                };

                sender.input(MainWindowMsg::SetLoadingStatus(Some(
                    i18n!("loading_game_package", { title => title })
                        .unwrap_or_else(|| format!("Loading {title} game package"))
                )));

                let name = lock.name();
                let expected_path = config.games_path.join(&name);

                // If loaded game name is different from its file name then
                // rename it.
                if expected_path != entry.path() {
                    tracing::warn!(
                        actual_path = ?entry.path(),
                        ?expected_path,
                        "added game is stored under invalid file name; renaming it"
                    );

                    tasks::fs::rename(
                        entry.path(),
                        &expected_path
                    ).await?;
                }

                let mut outdated = false;

                let target_url = preferred_urls.get(&name).unwrap_or(&lock.url);
                let url_changed = target_url != &lock.url;

                // Update game package in case registry changed or cache exprired.
                // Local scripts can change without a change to the manifest URL.
                if url_changed || !is_remote(target_url)
                    || cache::is_expired(&expected_path, config.cache_game_packages_duration).await?
                {
                    tracing::trace!(
                        path = ?entry.path(),
                        ?name,
                        ?title,
                        ?target_url,
                        "updating added game package lock"
                    );

                    sender.input(MainWindowMsg::SetLoadingStatus(Some(
                        i18n!("updating_game_package", { title => title })
                            .unwrap_or_else(|| format!("Updating {title} game package"))
                    )));

                    // Keep package scope and sandbox settings from the current
                    // package lock.
                    let prev_scope = lock.scope.clone();
                    let prev_sandbox = lock.sandbox.clone();

                    // Try to update game package.
                    match GameLock::download(target_url, &storage).await {
                        // If succeeded, then replace old package file by a
                        // new one.
                        Ok(mut new_lock) => {
                            if !url_changed {
                                new_lock.scope = prev_scope;
                                new_lock.sandbox = prev_sandbox;
                            }

                            tasks::fs::write(
                                expected_path,
                                serde_json::to_vec_pretty(&new_lock.to_json())?
                            ).await?;

                            lock = new_lock;
                        }

                        // If failed, then still load the game package but
                        // mark it as outdated.
                        Err(err) => {
                            tracing::error!(
                                ?err,
                                ?name,
                                ?title,
                                "failed to update game package lock"
                            );

                            outdated = true;
                        }
                    }
                }

                resources.extend(lock.lock.resources.keys().copied());

                sender.input(MainWindowMsg::AddLibraryPageGame {
                    name,
                    lock,
                    outdated
                });
            }

            // Collect garbage (unused resources, modules, temporary files).

            tracing::debug!("collecting garbage");

            sender.input(MainWindowMsg::SetLoadingStatus(Some(
                i18n!("collecting_garbage")
                    .unwrap_or("Collecting garbage")
                    .to_string()
            )));

            async fn gc_packages_dir(
                path: &Path,
                resources: &HashSet<Hash>
            ) -> std::io::Result<()> {
                let mut entries = tasks::fs::read_dir(path).await?;

                while let Some(entry) = entries.next_entry().await? {
                    let path = entry.path();

                    // Remove entry if its name is not a valid hash.
                    let Some(hash) = Hash::from_base32(entry.file_name().to_string_lossy()) else {
                        tracing::trace!(?path, "remove resource with invalid hash format");

                        if path.is_dir() {
                            tasks::fs::remove_dir_all(path).await?;
                        } else {
                            tasks::fs::remove_file(path).await?;
                        }

                        continue;
                    };

                    // Remove entry if none of loaded packages needs it.
                    if !resources.contains(&hash) {
                        tracing::trace!(?path, "remove unused resource");

                        if path.is_dir() {
                            tasks::fs::remove_dir_all(path).await?;
                        } else {
                            tasks::fs::remove_file(path).await?;
                        }
                    }
                }

                Ok(())
            }

            // Remove unused resources.
            if config.packages_resources_collect_garbage {
                gc_packages_dir(
                    &config.packages_resources_path,
                    &resources
                ).await?;
            }

            // Remove unused modules directories.
            if config.packages_modules_collect_garbage {
                gc_packages_dir(
                    &config.packages_modules_path,
                    &resources
                ).await?;
            }

            // Re-create temporary directory.
            if config.packages_temporary_collect_garbage
                && config.packages_temporary_path.is_dir()
            {
                tasks::fs::remove_dir_all(&config.packages_temporary_path).await?;
                tasks::fs::create_dir_all(&config.packages_temporary_path).await?;
            }

            // Show featured games first.
            #[allow(clippy::unnecessary_sort_by)]
            games.sort_by(|a, b| b.2.cmp(&a.2));

            for (name, manifest_url, _, manifest) in games {
                sender.input(MainWindowMsg::AddStorePageGame {
                    name,
                    manifest_url,
                    manifest
                });
            }

            // Finish loading.

            tracing::info!("loading finished");

            sender.input(MainWindowMsg::SetLoadingStatus(None));

            Ok::<_, anyhow::Error>(())
        });

        // Handle error from the above task.
        tasks::spawn(async move {
            match task.await {
                Ok(Ok(())) => (),

                Ok(Err(err)) => {
                    tracing::error!(?err, "failed to execute startup task");

                    dialogs::critical_error(
                        i18n!("failed_execute_startup_task")
                            .unwrap_or("Failed to execute startup task"),
                        err
                    );
                }

                Err(err) => {
                    tracing::error!(?err, "failed to execute startup task");

                    dialogs::critical_error(
                        i18n!("failed_execute_startup_task")
                            .unwrap_or("Failed to execute startup task"),
                        err
                    );
                }
            }
        });

        AsyncComponentParts { model, widgets }
    }

    async fn update(
        &mut self,
        message: Self::Input,
        _sender: AsyncComponentSender<Self>
    ) {
        match message {
            MainWindowMsg::OpenAboutWindow => {
                self.about_window.widget().present(Some(&self.window));
            }

            MainWindowMsg::SetLoadingStatus(status) => {
                self.loading_status = status;
            }

            MainWindowMsg::AddScopesList(scopes_list) => {
                self.scopes_list.merge_with(scopes_list);
            }

            MainWindowMsg::AddStorePageGame {
                name,
                manifest_url,
                manifest
            } => {
                self.store_page.emit(StorePageInput::AddGame {
                    name,
                    manifest_url,
                    manifest
                });
            }

            MainWindowMsg::AddLibraryPageGame { name, lock, outdated } => {
                let config = config::get().await;

                let lang = config.language();

                let title = match &lang {
                    Ok(lang) => lock.manifest.game.title.translate(lang),
                    Err(_) => lock.manifest.game.title.default_translation()
                };

                let paths = ModulePaths {
                    temp_dir: config.packages_temporary_path.clone(),
                    modules_dir: config.packages_modules_path.clone(),
                    persistent_dir: config.packages_persistent_path.clone()
                };

                // Add game's scope and the sandbox data directory to all the
                // game integration resources.
                let mut game_scope = lock.scope.clone()
                    .unwrap_or_default();

                game_scope.sandbox_read_paths.push(lock.sandbox.data_dir.clone());
                game_scope.sandbox_write_paths.push(lock.sandbox.data_dir.clone());

                for hash in lock.lock.resources.keys() {
                    self.scopes_list.add_module_scope(*hash, game_scope.clone());
                }

                // Load the game integration.
                let result = self.runtime.load_packages(
                    &lock.lock,
                    &self.storage,
                    &paths,
                    &self.scopes_list
                );

                if let Err(err) = result {
                    tracing::error!(
                        ?err,
                        url = lock.url,
                        ?name,
                        title = lock.manifest.game.title.default_translation(),
                        "failed to load game package"
                    );

                    dialogs::error(
                        i18n!("failed_load_game_package", { title => title })
                            .unwrap_or_else(|| format!("Failed to load {title} game package")),
                        err.to_string()
                    );

                    return;
                }

                fn find_module_key(lock: &GameLock) -> Option<String> {
                    for hash in &lock.lock.root {
                        #[allow(clippy::collapsible_if)]
                        if let Some(package) = lock.lock.packages.get(hash) {
                            if let Some(output) = package.outputs.get(&lock.manifest.package.output) {
                                // TODO: can change in future. Better make some
                                //       universal solution.
                                let module_key = format!("{}#module", output.hash.to_base32());

                                return Some(module_key);
                            }
                        }
                    }

                    None
                }

                let Some(module_key) = find_module_key(&lock) else {
                    tracing::error!(
                        url = lock.url,
                        ?name,
                        title = lock.manifest.game.title.default_translation(),
                        "failed to find game integration module in package lock"
                    );

                    dialogs::error(
                        i18n!("failed_find_locked_game_integration_title")
                            .unwrap_or("Failed to find game integration module in package lock"),

                        i18n!("failed_find_locked_game_integration_description", { title => title })
                            .unwrap_or_else(|| format!("Attempted to find {title} game integration module, but it's missing in the package lock. Perhaps the lock file is broken"))
                    );

                    return;
                };

                // Collect keys of the modules that can be loaded for this game.
                // They're used to update their sandbox scopes at runtime.
                let mut module_keys = lock.lock.resources.keys()
                    .map(|hash| format!("{}#module", hash.to_base32()))
                    .collect::<Vec<_>>();

                module_keys.push(module_key.clone());

                module_keys.sort();
                module_keys.dedup();

                let game_integration = self.runtime.get_value::<LuaTable>(module_key)
                    .transpose()
                    .map(|game_integration| {
                        game_integration.and_then(|game_integration| {
                            game_integration.raw_get::<LuaValue>("value")
                        })
                    });

                let game_integration = match game_integration {
                    Some(Ok(game_integration)) => game_integration,

                    Some(Err(err)) => {
                        tracing::error!(
                            ?err,
                            url = lock.url,
                            ?name,
                            title = lock.manifest.game.title.default_translation(),
                            "failed to read game integration from the runtime"
                        );

                        dialogs::error(
                            i18n!("failed_read_runtime_game_integration", { title => title })
                                .unwrap_or_else(|| format!("Failed to read {title} game integration from the runtime")),
                            err.to_string()
                        );

                        return;
                    }

                    None => {
                        tracing::error!(
                            url = lock.url,
                            ?name,
                            title = lock.manifest.game.title.default_translation(),
                            "game integration module is missing in the runtime"
                        );

                        dialogs::error(
                            i18n!("game_integration_module_missing_title")
                                .unwrap_or("Game integration module is missing in the runtime"),

                            i18n!("game_integration_module_missing_description", { title => title })
                                .unwrap_or_else(|| format!("Attempted to load {title} game integration, but integration module is missing in the packages runtime"))
                        );

                        return;
                    }
                };

                let game_integration = GameIntegration::load(
                    self.runtime.lua().clone(),
                    &game_integration
                );

                let game_integration = match game_integration {
                    Ok(game_integration) => Arc::new(game_integration),

                    Err(err) => {
                        tracing::error!(
                            ?err,
                            url = lock.url,
                            ?name,
                            title = lock.manifest.game.title.default_translation(),
                            "failed to build game integration"
                        );

                        dialogs::error(
                            i18n!("failed_build_game_integration", { title => title })
                                .unwrap_or_else(|| format!("Failed to build {title} game integration")),
                            err.to_string()
                        );

                        return;
                    }
                };

                // Set game sandbox info.
                let sandbox = lock.sandbox.clone();

                if let Err(err) = game_integration.set_sandbox_info(&sandbox.into()) {
                    tracing::error!(
                        ?err,
                        url = lock.url,
                        ?name,
                        title = lock.manifest.game.title.default_translation(),
                        "failed to set game sandbox info"
                    );

                    dialogs::error(
                        i18n!("failed_set_game_sandbox_info", { title => title })
                            .unwrap_or_else(|| format!("Failed to set {title} game sandbox info")),
                        err.to_string()
                    );
                }

                self.game_modules.insert(name.clone(), module_keys);

                self.library_page.emit(LibraryPageInput::AddGame {
                    name,
                    package: lock,
                    integration: game_integration,
                    outdated
                });
            }

            MainWindowMsg::DeleteGamePackage(name) => {
                self.game_modules.remove(&name);

                self.library_page.emit(LibraryPageInput::DeleteGamePackage(name));
            }

            #[cfg(feature = "portal-api")]
            MainWindowMsg::ShowToast(options) => {
                let lang = config::get().await
                    .language();

                let title = match &options {
                    ToastOptions::Simple(title) => title,
                    ToastOptions::Activatable { message, .. } => message
                };

                let title = match &lang {
                    Ok(lang) => title.translate(lang),
                    Err(_) => title.default_translation()
                };

                let toast = adw::Toast::new(title);

                if let ToastOptions::Activatable { label, callback, .. } = options {
                    let label = match &lang {
                        Ok(lang) => label.translate(lang),
                        Err(_) => label.default_translation()
                    };

                    toast.set_button_label(Some(label));

                    toast.connect_button_clicked(move |_| {
                        if let Err(err) = callback.call::<()>(()) {
                            tracing::error!(?err, "failed to execute toast action");

                            dialogs::error(
                                i18n!("failed_execute_toast_action")
                                    .unwrap_or("Failed to execute toast action"),
                                err.to_string()
                            );
                        }
                    });
                }

                self.toast_overlay.add_toast(toast);
            }

            #[cfg(feature = "portal-api")]
            MainWindowMsg::ShowNotification(options) => {
                let lang = config::get().await
                    .language();

                let title = match &lang {
                    Ok(lang) => options.title.translate(lang),
                    Err(_) => options.title.default_translation()
                };

                let mut notification = notify_rust::Notification::new();
                let mut notification = notification.summary(title);

                if let Some(message) = options.message {
                    let message = match &lang {
                        Ok(lang) => message.translate(lang),
                        Err(_) => message.default_translation()
                    };

                    notification = notification.body(message);
                }

                if let Some(icon) = options.icon {
                    notification = notification.icon(&icon);
                }

                if let Err(err) = notification.show() {
                    tracing::error!(?err, "failed to show system notification");

                    dialogs::error(
                        i18n!("failed_show_system_notification")
                            .unwrap_or("Failed to show system notification"),
                        err.to_string()
                    );
                }
            }

            #[cfg(feature = "portal-api")]
            MainWindowMsg::ShowDialog(options) => {
                let lang = config::get().await
                    .language();

                let title = match &lang {
                    Ok(lang) => options.title.translate(lang),
                    Err(_) => options.title.default_translation()
                };

                let message = match &lang {
                    Ok(lang) => options.message.translate(lang),
                    Err(_) => options.message.default_translation()
                };

                let dialog = adw::AlertDialog::new(
                    Some(title),
                    Some(message)
                );

                if options.can_close || options.buttons.is_empty() {
                    dialog.add_response("close", i18n!("close").unwrap_or("Close"));

                    dialog.connect_response(Some("close"), |dialog, _| {
                        dialog.close();
                    });
                }

                for (i, button) in options.buttons.into_iter().enumerate() {
                    let name = format!("response_{i}");

                    let label = match &lang {
                        Ok(lang) => button.label.translate(lang),
                        Err(_) => button.label.default_translation()
                    };

                    dialog.connect_response(Some(&name), move |dialog, _| {
                        if let Err(err) = button.callback.call::<()>(()) {
                            tracing::error!(?err, "failed to execute dialog action");

                            dialogs::error(
                                i18n!("failed_execute_dialog_action")
                                    .unwrap_or("Failed to execute dialog action"),
                                err.to_string()
                            );
                        }

                        dialog.close();
                    });

                    dialog.add_response(&name, label);

                    dialog.set_response_appearance(&name, match button.status {
                        DialogButtonStatus::Normal    => adw::ResponseAppearance::Default,
                        DialogButtonStatus::Suggested => adw::ResponseAppearance::Suggested,
                        DialogButtonStatus::Dangerous => adw::ResponseAppearance::Destructive
                    });
                }

                dialog.present(Some(&self.window));
            }

            MainWindowMsg::SetShowBackButton(show) => self.show_back_button = show,

            MainWindowMsg::GoBackButtonClicked => {
                self.store_page.emit(StorePageInput::CloseGameDetails);
            }

            MainWindowMsg::ShowLibraryGameWithUrl(url) => {
                self.view_stack.set_visible_child_name("library");

                self.library_page.emit(LibraryPageInput::SelectGameWithUrl {
                    game_package_url: url,
                    edition: None
                });
            }

            MainWindowMsg::ScheduleGameActionsPipeline {
                game_name,
                game_title,
                actions_pipeline
            } => {
                self.game_actions_pipeline_window.emit(GameActionsPipelineWindowInput::SetActionsPipeline {
                    game_name,
                    game_title,
                    actions_pipeline
                });

                self.game_actions_pipeline_window.widget()
                    .present(Some(&self.window));
            }

            MainWindowMsg::ScheduleApplyGameComponents {
                game_variant,
                game_integration,
                game_name,
                game_title,
                install_components,
                uninstall_components,
                delete_game_package
            } => {
                self.game_apply_components_window.emit(GameApplyComponentsWindowInput::SetComponents {
                    game_variant,
                    game_integration,
                    game_name,
                    game_title,
                    install_components,
                    uninstall_components,
                    delete_game_package
                });

                self.game_apply_components_window.widget()
                    .present(Some(&self.window));
            }

            MainWindowMsg::OpenGameComponentsWindow {
                integration,
                variant,
                game_name,
                game_title,
                layout
            } => {
                self.game_components_window.emit(GameComponentsWindowInput::SetGame {
                    integration,
                    variant,
                    game_name,
                    game_title,
                    layout
                });

                self.game_components_window.widget()
                    .present(Some(&self.window));
            }

            MainWindowMsg::OpenGameSettingsWindow {
                integration,
                variant,
                layout
            } => {
                self.game_settings_window.emit(GameSettingsWindowInput::SetGame {
                    integration,
                    variant,
                    layout
                });

                self.game_settings_window.widget()
                    .present(Some(&self.window));
            }

            MainWindowMsg::OpenGameSandboxWindow {
                game_name,
                integration,
                variant,
                sandbox
            } => {
                self.game_sandbox_window.emit(GameSandboxWindowInput::SetGame {
                    game_name,
                    integration,
                    variant,
                    sandbox
                });

                self.game_sandbox_window.widget()
                    .present(Some(&self.window));
            }

            MainWindowMsg::SetGameSandbox { game_name, sandbox } => {
                let result = async {
                    let mut lock = GameLock::load(&game_name).await?;

                    let prev_data_dir = lock.sandbox.data_dir.clone();

                    lock.sandbox = sandbox.clone();

                    lock.save(&game_name).await?;

                    Ok::<_, anyhow::Error>(prev_data_dir)
                }.await;

                let prev_data_dir = match result {
                    Ok(prev_data_dir) => prev_data_dir,

                    Err(err) => {
                        tracing::error!(
                            ?err,
                            ?game_name,
                            sandbox = ?sandbox,
                            "failed to save game sandbox settings"
                        );

                        dialogs::error(
                            i18n!("failed_save_game_sandbox")
                                .unwrap_or("Failed to save game sandbox settings"),
                            err.to_string()
                        );

                        return;
                    }
                };

                // Update sandbox scopes of the loaded game modules so the
                // runtime APIs can access the new data directory.
                if prev_data_dir != sandbox.data_dir
                    && let Some(module_keys) = self.game_modules.get(&game_name)
                {
                    let new_data_dir = sandbox.data_dir.clone();

                    for module_key in module_keys {
                        self.runtime.update_module_scope(module_key, |scope| {
                            scope.sandbox_read_paths.retain(|path| path != &prev_data_dir);
                            scope.sandbox_write_paths.retain(|path| path != &prev_data_dir);

                            scope.sandbox_read_paths.push(new_data_dir.clone());
                            scope.sandbox_write_paths.push(new_data_dir.clone());
                        });
                    }
                }

                self.library_page.emit(LibraryPageInput::SetGameSandbox {
                    game_name,
                    sandbox
                });
            }

            MainWindowMsg::LaunchGame {
                game_title,
                game_launch_info,
                sandbox
            } => {
                let mut command = Command::new(&game_launch_info.binary);

                // Prepare game launch command.
                if let Some(args) = &game_launch_info.args {
                    command.args(args);
                }

                if let Some(env) = &game_launch_info.env {
                    command.envs(env);
                }

                // Prepare sandbox mount options.
                let config = config::startup();

                let mut mounts = vec![
                    SandboxMountOption::Bind {
                        host_path: config.packages_persistent_path.clone(),
                        sandbox_path: config.packages_persistent_path.clone(),
                        read_only: false
                    },

                    SandboxMountOption::Bind {
                        host_path: config.packages_modules_path.clone(),
                        sandbox_path: config.packages_modules_path.clone(),
                        read_only: true
                    },

                    SandboxMountOption::Bind {
                        host_path: config.packages_temporary_path.clone(),
                        sandbox_path: config.packages_temporary_path.clone(),
                        read_only: false
                    },

                    SandboxMountOption::Bind {
                        host_path: sandbox.data_dir.clone(),
                        sandbox_path: sandbox.data_dir.clone(),
                        read_only: false
                    }
                ];

                // Mask directories with secrets that must not be visible to
                // the game process.
                for path in &config.runtime_private_paths {
                    let Ok(path) = path.canonicalize() else {
                        continue;
                    };

                    if path.is_dir()
                        && !path.starts_with("/tmp")
                        && !path.starts_with("/dev")
                        && !path.starts_with("/proc")
                    {
                        mounts.push(SandboxMountOption::Tmpfs {
                            sandbox_path: path
                        });
                    }
                }

                let sandbox_options = SandboxOptions {
                    mounts,
                    env: sandbox.env
                };

                // Wrap command to run in sandbox.
                // FIXME: `match` is needed to fight borrow checker only; will
                //        eventually be fixed in future rust releases.
                let mut command = match agl_games::sandbox::wrap(
                    &command,
                    &sandbox_options
                ) {
                    Ok(command) => command,
                    Err(_) => {
                        tracing::warn!("failed to build sandboxed command; game will launch without sandboxing");

                        command
                    }
                };

                // Setup CWD, stdout and stderr handlers.
                if let Some(parent_folder) = game_launch_info.binary.parent()
                    && parent_folder.is_dir()
                {
                    command.current_dir(parent_folder);
                }

                if game_launch_info.stdout.is_some() {
                    command.stdout(Stdio::piped());
                } else {
                    command.stdout(Stdio::inherit());
                }

                if game_launch_info.stderr.is_some() {
                    command.stderr(Stdio::piped());
                } else {
                    command.stderr(Stdio::inherit());
                }

                tracing::info!(?command, "launching game");

                // Launch the game.
                match command.spawn() {
                    Ok(mut child) => {
                        // Stdout handler.
                        if let Some(handler) = game_launch_info.stdout
                            && let Some(mut stdout) = child.stdout.take()
                        {
                            tasks::spawn_blocking(move || {
                                let mut buf = [0; 1024];

                                while let Ok(n) = stdout.read(&mut buf) {
                                    if n == 0 {
                                        break;
                                    }

                                    let bytes = Bytes::new(
                                        buf[..n].to_vec()
                                            .into_boxed_slice()
                                    );

                                    let _ = handler.call::<()>(bytes);
                                }
                            });
                        }

                        // Stderr handler.
                        if let Some(handler) = game_launch_info.stderr
                            && let Some(mut stderr) = child.stderr.take()
                        {
                            tasks::spawn_blocking(move || {
                                let mut buf = [0; 1024];

                                while let Ok(n) = stderr.read(&mut buf) {
                                    if n == 0 {
                                        break;
                                    }

                                    let bytes = Bytes::new(
                                        buf[..n].to_vec()
                                            .into_boxed_slice()
                                    );

                                    let _ = handler.call::<()>(bytes);
                                }
                            });
                        }

                        self.game_running_window.emit(GameRunningWindowMsg::SetChild {
                            game_title,
                            child
                        });

                        self.game_running_window.widget()
                            .present(Some(&self.window));
                    }

                    Err(err) => tracing::error!(?err, "failed to launch game")
                }
            }

            MainWindowMsg::ReloadSelectedLibraryGameInfo {
                launch_info,
                actions_pipeline,
                components_layout,
                tools_layout,
                settings_layout
            } => {
                self.library_page.emit(LibraryPageInput::UpdateSelectedGameInfo {
                    launch_info,
                    actions_pipeline,
                    components_layout,
                    tools_layout,
                    settings_layout
                });
            }
        }
    }
}
