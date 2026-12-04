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

use std::path::PathBuf;
use std::sync::Arc;

use relm4::prelude::*;
use adw::prelude::*;

use agl_games::api::{GameVariant, GameIntegration, GameSandboxInfo};

use crate::{consts, i18n};
use crate::ui::dialogs;

use super::sandbox_move_files::{
    SandboxMoveFilesWindow,
    SandboxMoveFilesWindowInput,
    SandboxMoveFilesWindowOutput
};

#[derive(Debug)]
pub enum GameSandboxWindowInput {
    SetGame {
        /// Unique game name. A game package lock filename is expected be used.
        game_name: String,

        integration: Arc<GameIntegration>,
        variant: GameVariant,

        /// Sandbox settings currently stored in the game lock file.
        sandbox: GameSandboxInfo
    },

    /// Select new game data directory, or move existing files to it.
    EmitMoveFiles,

    /// New game data directory was selected.
    SetDataDir(PathBuf),

    /// Sandbox window was closed.
    Closed
}

#[derive(Debug, Clone)]
pub enum GameSandboxWindowOutput {
    /// Game sandbox settings were changed.
    SandboxChanged {
        /// Unique game name. A game package lock filename is expected be used.
        game_name: String,

        sandbox: GameSandboxInfo
    },

    /// Game sandbox window was closed and the game integration should be
    /// reloaded with the new sandbox settings.
    ReloadGameInfo
}

#[derive(Debug)]
pub struct GameSandboxWindow {
    window: adw::PreferencesDialog,

    move_files_window: AsyncController<SandboxMoveFilesWindow>,

    game_name: Option<String>,
    game_integration: Option<Arc<GameIntegration>>,
    game_variant: Option<GameVariant>,

    sandbox: Option<GameSandboxInfo>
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
                        set_title: i18n!("game_sandbox_data_dir_title")
                            .unwrap_or("Data directory"),

                        #[watch]
                        set_subtitle: &model.data_dir_text(),

                        set_tooltip?: i18n!("game_sandbox_data_dir_description"),

                        add_suffix = &gtk::Button {
                            set_valign: gtk::Align::Center,

                            add_css_class: "flat",

                            adw::ButtonContent {
                                set_icon_name: "folder-open-symbolic",

                                set_label: i18n!("game_sandbox_data_dir_move_title")
                                    .unwrap_or("Move"),

                                set_tooltip?: i18n!("game_sandbox_data_dir_move_description")
                            },

                            connect_clicked => GameSandboxWindowInput::EmitMoveFiles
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

            game_name: None,
            game_integration: None,
            game_variant: None,

            sandbox: None
        };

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

                let sandbox = GameSandboxInfo {
                    data_dir
                };

                self.sandbox = Some(sandbox.clone());

                let _ = sender.output(GameSandboxWindowOutput::SandboxChanged {
                    game_name: game_name.clone(),
                    sandbox
                });

                self.window.close();
            }

            GameSandboxWindowInput::Closed => {
                let Some(integration) = &self.game_integration else {
                    return;
                };

                let Some(sandbox) = &self.sandbox else {
                    return;
                };

                if let Err(err) = integration.set_sandbox_info(sandbox) {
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
