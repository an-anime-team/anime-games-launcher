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

use std::sync::Arc;

use relm4::prelude::*;
use adw::prelude::*;

use agl_games::api::{GameVariant, GameIntegration};

use crate::{consts, config, i18n};
use crate::ui::dialogs;

#[derive(Debug)]
pub enum GameSandboxWindowInput {
    SetGame {
        integration: Arc<GameIntegration>,
        variant: GameVariant
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSandboxWindowOutput {
    ReloadGameInfo
}

#[derive(Debug, Clone)]
pub struct GameSandboxWindow {
    window: adw::PreferencesDialog,

    game_integration: Option<Arc<GameIntegration>>,
    game_variant: Option<GameVariant>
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

                        set_subtitle: i18n!("game_sandbox_data_dir_missing")
                            .unwrap_or("Not specified"),

                        set_tooltip?: i18n!("game_sandbox_data_dir_description"),

                        add_suffix = &gtk::Button {
                            set_valign: gtk::Align::Center,

                            add_css_class: "flat",

                            adw::ButtonContent {
                                set_icon_name: "folder-open-symbolic",

                                set_label: i18n!("game_sandbox_data_dir_move_title")
                                    .unwrap_or("Move"),

                                set_tooltip?: i18n!("game_sandbox_data_dir_move_description")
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
        _sender: AsyncComponentSender<Self>
    ) -> AsyncComponentParts<Self> {
        let model = Self {
            window: root.clone(),

            game_variant: None,
            game_integration: None
        };

        let widgets = view_output!();

        AsyncComponentParts { model, widgets }
    }

    async fn update(
        &mut self,
        msg: Self::Input,
        sender: AsyncComponentSender<Self>
    ) {
        match msg {
            GameSandboxWindowInput::SetGame { integration, variant } => {
                self.game_integration = Some(integration);
                self.game_variant = Some(variant);
            }
        }
    }
}
