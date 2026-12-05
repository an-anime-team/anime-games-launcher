// SPDX-License-Identifier: GPL-3.0-or-later
//
// anime-games-launcher
// Copyright (C) 2026  Nikita Podvirnyi <krypt0nn@dawn.wine>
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
use std::path::PathBuf;
use std::sync::Arc;

use relm4::prelude::*;
use adw::prelude::*;

use agl_games::api::{GameVariant, GameIntegration};

use crate::{consts, i18n};
use crate::games::GameSandboxLock;
use crate::ui::dialogs;

use super::sandbox_move_files::{
    SandboxMoveFilesWindow,
    SandboxMoveFilesWindowInput,
    SandboxMoveFilesWindowOutput
};

#[derive(Debug)]
pub enum GameSandboxWindowInput {
    SetGame {
        game_name: String,
        integration: Arc<GameIntegration>,
        variant: GameVariant,
        sandbox: GameSandboxLock
    },

    /// Select new game data directory, or move existing files to it.
    EmitMoveFiles,

    /// New game data directory was selected.
    SetDataDir(PathBuf),

    /// Add new environment variable from the current key and value entries.
    EmitAddEnvironmentVariable,

    /// Remove environment variable with the given name.
    EmitRemoveEnvironmentVariable(String),

    /// Sandbox window was closed.
    Closed
}

#[derive(Debug, Clone)]
pub enum GameSandboxWindowOutput {
    /// Game sandbox settings were changed.
    SandboxChanged {
        /// Unique game name. A game package lock filename is expected be used.
        game_name: String,

        sandbox: GameSandboxLock
    },

    /// Game sandbox window was closed and the game integration should be
    /// reloaded with the new sandbox settings.
    ReloadGameInfo
}

#[derive(Debug)]
pub struct GameSandboxWindow {
    window: adw::PreferencesDialog,

    move_files_window: AsyncController<SandboxMoveFilesWindow>,

    env_group: adw::PreferencesGroup,
    env_rows: HashMap<String, adw::ActionRow>,

    env_key_row: adw::EntryRow,
    env_value_row: adw::EntryRow,

    game_name: Option<String>,
    game_integration: Option<Arc<GameIntegration>>,
    game_variant: Option<GameVariant>,

    sandbox: Option<GameSandboxLock>
}

impl GameSandboxWindow {
    /// Text representation of the game data directory shown in the UI.
    fn data_dir_text(&self) -> String {
        match &self.sandbox {
            Some(sandbox) => sandbox.data_dir.to_string_lossy().to_string(),

            None => i18n!("game_sandbox_data_dir_missing")
                .unwrap_or("Not specified")
                .to_string()
        }
    }

    /// Create a new action row displaying the given environment variable.
    fn create_env_row(
        sender: AsyncComponentSender<Self>,
        name: String,
        value: &str
    ) -> adw::ActionRow {
        let row = adw::ActionRow::builder()
            .title(&name)
            .subtitle(value)
            .build();

        let remove_button = gtk::Button::from_icon_name("user-trash-symbolic");

        remove_button.add_css_class("flat");
        remove_button.add_css_class("destructive-action");

        remove_button.set_valign(gtk::Align::Center);

        remove_button.connect_clicked(move |_| {
            sender.input(GameSandboxWindowInput::EmitRemoveEnvironmentVariable(
                name.clone()
            ));
        });

        row.add_suffix(&remove_button);

        row
    }
}

#[relm4::component(pub, async)]
impl SimpleAsyncComponent for GameSandboxWindow {
    type Init = ();
    type Input = GameSandboxWindowInput;
    type Output = GameSandboxWindowOutput;

    view! {
        #[root]
        adw::PreferencesDialog {
            set_title: i18n!("game_sandbox_title")
                .unwrap_or("Game sandbox"),

            set_content_width: 800,
            set_content_height: 600,
            set_search_enabled: true,

            add_css_class?: consts::APP_DEBUG.then_some("devel"),

            add = &adw::PreferencesPage {
                set_description: i18n!("game_sandbox_description")
                    .unwrap_or(""),

                adw::PreferencesGroup {
                    adw::ActionRow {
                        set_activatable: true,

                        set_title: i18n!("game_sandbox_data_dir_title")
                            .unwrap_or("Data directory"),

                        #[watch]
                        set_subtitle: &model.data_dir_text(),

                        set_tooltip?: i18n!("game_sandbox_data_dir_description"),

                        add_suffix = &gtk::Image {
                            set_icon_name: Some("folder-open-symbolic")
                        },

                        connect_activated => GameSandboxWindowInput::EmitMoveFiles
                    }
                },

                adw::PreferencesGroup {
                    set_title: i18n!("game_sandbox_env_title")
                        .unwrap_or("Environment variables"),

                    #[wrap(Some)]
                    set_header_suffix = &gtk::Button {
                        add_css_class: "flat",

                        adw::ButtonContent {
                            set_icon_name: "list-add-symbolic",

                            set_label: i18n!("game_sandbox_env_add")
                                .unwrap_or("Add")
                        },

                        connect_clicked => GameSandboxWindowInput::EmitAddEnvironmentVariable
                    },

                    #[local_ref]
                    env_key_row -> adw::EntryRow {
                        set_title: i18n!("game_sandbox_env_key_title")
                            .unwrap_or("Key")
                    },

                    #[local_ref]
                    env_value_row -> adw::EntryRow {
                        set_title: i18n!("game_sandbox_env_value_title")
                            .unwrap_or("Value")
                    }
                },

                #[local_ref]
                env_group -> adw::PreferencesGroup,
            }
        }
    }

    async fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: AsyncComponentSender<Self>
    ) -> AsyncComponentParts<Self> {
        let model = Self {
            window: root.clone(),

            move_files_window: SandboxMoveFilesWindow::builder()
                .launch(())
                .forward(sender.input_sender(), |msg| {
                    match msg {
                        SandboxMoveFilesWindowOutput::Moved { data_dir }
                            => GameSandboxWindowInput::SetDataDir(data_dir)
                    }
                }),

            env_group: adw::PreferencesGroup::new(),
            env_rows: HashMap::new(),

            env_key_row: adw::EntryRow::new(),
            env_value_row: adw::EntryRow::new(),

            game_name: None,
            game_integration: None,
            game_variant: None,

            sandbox: None
        };

        let env_group = &model.env_group;
        let env_key_row = &model.env_key_row;
        let env_value_row = &model.env_value_row;

        let widgets = view_output!();

        model.window.connect_closed({
            let sender = sender.clone();

            move |_| {
                sender.input(GameSandboxWindowInput::Closed);
            }
        });

        AsyncComponentParts { model, widgets }
    }

    async fn update(
        &mut self,
        msg: Self::Input,
        sender: AsyncComponentSender<Self>
    ) {
        match msg {
            GameSandboxWindowInput::SetGame {
                game_name,
                integration,
                variant,
                sandbox
            } => {
                self.game_name = Some(game_name);
                self.game_integration = Some(integration);
                self.game_variant = Some(variant);
                self.sandbox = Some(sandbox);

                self.env_key_row.set_text("");
                self.env_value_row.set_text("");

                for (_, row) in self.env_rows.drain() {
                    self.env_group.remove(&row);
                }

                let mut env = self.sandbox.as_ref()
                    .map(|sandbox| {
                        sandbox.env.iter()
                            .map(|(name, value)| {
                                (name.clone(), value.clone())
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();

                env.sort_by(|a, b| a.0.cmp(&b.0));

                for (name, value) in env {
                    let row = Self::create_env_row(
                        sender.clone(),
                        name.clone(),
                        &value
                    );

                    self.env_group.add(&row);
                    self.env_rows.insert(name, row);
                }
            }

            GameSandboxWindowInput::EmitMoveFiles => {
                // If the game data directory is set and still exists, then ask
                // user where to move the existing files. Otherwise there are
                // no files to move, and we can simply ask user to select a new
                // data directory.
                let from = self.sandbox.as_ref()
                    .map(|sandbox| sandbox.data_dir.clone())
                    .filter(|data_dir| data_dir.is_dir());

                match from {
                    Some(from) => {
                        self.move_files_window.emit(
                            SandboxMoveFilesWindowInput::SetData {
                                from
                            }
                        );
                    }

                    None => {
                        let Some(parent) = self.window.root()
                            .and_downcast::<gtk::Window>()
                        else {
                            return;
                        };

                        let sender = sender.clone();

                        dialogs::select_folder(
                            &parent,
                            i18n!("game_sandbox_data_dir_select_title")
                                .unwrap_or("Select game data directory"),
                            move |path| {
                                sender.input(GameSandboxWindowInput::SetDataDir(path));
                            }
                        );
                    }
                }
            }

            GameSandboxWindowInput::SetDataDir(data_dir) => {
                let Some(game_name) = &self.game_name else {
                    return;
                };

                let Some(sandbox) = &mut self.sandbox else {
                    return;
                };

                sandbox.data_dir = data_dir;

                let sandbox = sandbox.clone();

                let _ = sender.output(GameSandboxWindowOutput::SandboxChanged {
                    game_name: game_name.clone(),
                    sandbox
                });

                self.window.close();
            }

            GameSandboxWindowInput::EmitAddEnvironmentVariable => {
                let key = self.env_key_row.text().to_string();
                let value = self.env_value_row.text().to_string();

                if key.is_empty() || value.is_empty() {
                    return;
                }

                let Some(sandbox) = &mut self.sandbox else {
                    return;
                };

                sandbox.env.insert(key.clone(), value.clone());

                let row = Self::create_env_row(
                    sender.clone(),
                    key.clone(),
                    &value
                );

                self.env_group.add(&row);
                self.env_rows.insert(key, row);

                self.env_key_row.set_text("");
                self.env_value_row.set_text("");
            }

            GameSandboxWindowInput::EmitRemoveEnvironmentVariable(name) => {
                let Some(sandbox) = &mut self.sandbox else {
                    return;
                };

                sandbox.env.remove(&name);

                if let Some(row) = self.env_rows.remove(&name) {
                    self.env_group.remove(&row);
                }
            }

            GameSandboxWindowInput::Closed => {
                let Some(game_name) = &self.game_name else {
                    return;
                };

                let Some(integration) = &self.game_integration else {
                    return;
                };

                let Some(sandbox) = self.sandbox.clone() else {
                    return;
                };

                let _ = sender.output(GameSandboxWindowOutput::SandboxChanged {
                    game_name: game_name.clone(),
                    sandbox: sandbox.clone()
                });

                let sandbox = sandbox.into();

                if let Err(err) = integration.set_sandbox_info(&sandbox) {
                    tracing::error!(
                        ?err,
                        sandbox = ?sandbox,
                        "failed to set game sandbox info"
                    );

                    dialogs::error(
                        i18n!("failed_apply_game_sandbox")
                            .unwrap_or("Failed to apply game sandbox settings"),
                        err.to_string()
                    );

                    return;
                }

                let _ = sender.output(GameSandboxWindowOutput::ReloadGameInfo);
            }
        }
    }
}
