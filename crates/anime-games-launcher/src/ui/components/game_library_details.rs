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

use std::sync::Arc;

use relm4::prelude::*;
use adw::prelude::*;

use agl_games::manifest::GameManifest;
use agl_games::api::{
    GameVariant, ActionsPipeline, GameIntegration, GameLaunchInfo,
    GameLaunchStatus, GameComponentsGroup, GameSettingsGroup, ToolButton
};

use crate::{consts, config, i18n};
use crate::ui::dialogs;

use super::lazy_picture::{
    LazyPictureComponent, LazyPictureComponentMsg, ImagePath
};
use super::card::{CardComponent, CardComponentInput};
use super::game_tools_buttons::{
    GameToolButtonFactory, GameToolButtonInit, GameToolButtonOutput
};

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum GameLibraryDetailsInput {
    Clear,

    SetGame {
        /// Unique game name. A game package lock filename is expected be used.
        name: String,

        /// Game manifest (static info).
        manifest: GameManifest,

        /// Game integration object.
        integration: Arc<GameIntegration>,

        /// Selected game variant info.
        variant: GameVariant,

        /// If true, launcher failed to update game package at startup, and
        /// older package was loaded.
        outdated: bool
    },

    UpdateGameInfo {
        launch_info: bool,
        actions_pipeline: bool,
        components_layout: bool,
        tools_layout: bool,
        settings_layout: bool
    },

    ScheduleGameActionsPipeline,
    OpenGameComponentsWindow,
    CallToolButton(usize),
    OpenGameSettingsWindow,
    OpenGameSandboxWindow,
    LaunchGame
}

#[derive(Debug, Clone)]
pub enum GameLibraryDetailsOutput {
    ScheduleGameActionsPipeline {
        game_name: String,
        game_title: String,
        actions_pipeline: Arc<ActionsPipeline>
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
        variant: GameVariant
    },

    LaunchGame {
        game_name: String,
        game_title: String,
        game_launch_info: GameLaunchInfo
    }
}

#[derive(Debug)]
pub struct GameLibraryDetails {
    card: AsyncController<CardComponent>,
    background: AsyncController<LazyPictureComponent>,

    game_tools_buttons_factory: AsyncFactoryVecDeque<GameToolButtonFactory>,

    game_banner_message: Option<String>,

    game_name: Option<String>,
    game_title: Option<String>,
    game_developer: Option<String>,
    game_publisher: Option<String>,

    game_integration: Option<Arc<GameIntegration>>,
    game_variant: Option<GameVariant>,

    game_launch_info: Option<GameLaunchInfo>,
    game_actions_pipeline: Option<Arc<ActionsPipeline>>,
    game_components_layout: Option<Box<[GameComponentsGroup]>>,
    game_tools_buttons: Vec<ToolButton>,
    game_settings_layout: Option<Box<[GameSettingsGroup]>>
}

#[relm4::component(pub, async)]
impl SimpleAsyncComponent for GameLibraryDetails {
    type Init = ();
    type Input = GameLibraryDetailsInput;
    type Output = GameLibraryDetailsOutput;

    view! {
        gtk::Box {
            set_vexpand: true,
            set_hexpand: true,

            set_orientation: gtk::Orientation::Vertical,

            adw::StatusPage {
                set_vexpand: true,
                set_hexpand: true,

                set_icon_name: Some(consts::APP_ID),

                set_title: i18n!("no_library_game_selected")
                    .unwrap_or("No game selected"),

                #[watch]
                set_visible: model.game_title.is_none()
            },

            adw::Banner {
                #[watch]
                set_revealed: model.game_banner_message.is_some(),

                #[watch]
                set_title?: model.game_banner_message.as_deref()
            },

            adw::Clamp {
                set_vexpand: true,
                set_hexpand: true,

                #[watch]
                set_visible: model.game_title.is_some(),

                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,

                    set_margin_top: 16,
                    set_spacing: 16,

                    gtk::Label {
                        set_halign: gtk::Align::Start,
                        set_ellipsize: gtk::pango::EllipsizeMode::End,

                        add_css_class: "title-1",

                        set_selectable: true,
                        set_focusable: false,

                        #[watch]
                        set_label?: model.game_title.as_deref()
                    },

                    model.background.widget() {
                        add_css_class: "card"
                    },

                    gtk::Box {
                        set_orientation: gtk::Orientation::Horizontal,

                        set_spacing: 12,

                        // Launch game button.
                        gtk::Button {
                            #[watch]
                            set_visible: model.game_launch_info.is_some(),

                            #[watch]
                            set_css_classes?: model.game_launch_info.as_ref()
                                .map(|info| {
                                    match info.status {
                                        GameLaunchStatus::Normal  => &["pill", "suggested-action"],
                                        GameLaunchStatus::Warning => &["pill", "warning-action"],
                                        GameLaunchStatus::Danger  => &["pill", "destructive-action"]
                                    }
                                }),

                            #[watch]
                            set_tooltip?: model.game_launch_info.as_ref()
                                .map(|info| info.hint.as_ref())
                                .and_then(|hint| {
                                    hint.as_ref()
                                        .map(|hint| {
                                            // FIXME: IO-heavy thing (there's around 6 update calls each time)
                                            let config = agl_core::tasks::block_on(config::get());

                                            match config.language() {
                                                Ok(lang) => hint.translate(&lang),
                                                Err(_) => hint.default_translation()
                                            }
                                        })
                                }),

                            adw::ButtonContent {
                                set_icon_name: "media-playback-start-symbolic",

                                set_label: i18n!("game_play")
                                    .unwrap_or("Play")
                            },

                            connect_clicked => GameLibraryDetailsInput::LaunchGame
                        },

                        // Execute actions pipeline button.
                        gtk::Button {
                            #[watch]
                            set_visible: model.game_actions_pipeline.is_some(),

                            // If game can be launched AND pipeline is available
                            // then make pipeline button grey, otherwise - blue.
                            #[watch]
                            set_css_classes: if model.game_launch_info.is_some() {
                                &["pill"]
                            } else {
                                &["pill", "suggested-action"]
                            },

                            adw::ButtonContent {
                                set_icon_name: "document-save-symbolic",

                                #[watch]
                                set_label?: model.game_actions_pipeline.as_ref()
                                    .map(|pipeline| {
                                        // FIXME: IO-heavy thing (there's around 6 update calls each time)
                                        let config = agl_core::tasks::block_on(config::get());

                                        match config.language() {
                                            Ok(lang) => pipeline.title().translate(&lang),
                                            Err(_) => pipeline.title().default_translation()
                                        }
                                    }),

                                #[watch]
                                set_tooltip?: model.game_actions_pipeline.as_ref()
                                    .and_then(|pipeline| pipeline.description())
                                    .map(|description| {
                                        // FIXME: IO-heavy thing (there's around 6 update calls each time)
                                        let config = agl_core::tasks::block_on(config::get());

                                        match config.language() {
                                            Ok(lang) => description.translate(&lang),
                                            Err(_) => description.default_translation()
                                        }
                                    }),
                            },

                            connect_clicked => GameLibraryDetailsInput::ScheduleGameActionsPipeline
                        },

                        gtk::Button {
                            add_css_class: "pill",

                            #[watch]
                            set_visible: model.game_components_layout.is_some(),

                            adw::ButtonContent {
                                set_icon_name: "application-x-addon-symbolic",

                                set_label: i18n!("components")
                                    .unwrap_or("Components")
                            },

                            connect_clicked => GameLibraryDetailsInput::OpenGameComponentsWindow
                        },

                        gtk::Button {
                            add_css_class: "pill",

                            #[watch]
                            set_visible: model.game_settings_layout.is_some(),

                            adw::ButtonContent {
                                set_icon_name: "settings-symbolic",

                                set_label: i18n!("settings")
                                    .unwrap_or("Settings")
                            },

                            connect_clicked => GameLibraryDetailsInput::OpenGameSettingsWindow
                        },

                        gtk::Button {
                            add_css_class: "pill",

                            // TODO: support other sandboxing engines in future.
                            set_visible: agl_games::sandbox::BWRAP_BINARY.is_some(),

                            adw::ButtonContent {
                                set_icon_name: "flatpak-symbolic",

                                set_label: i18n!("sandbox")
                                    .unwrap_or("Sandbox")
                            },

                            connect_clicked => GameLibraryDetailsInput::OpenGameSandboxWindow
                        }
                    },

                    model.game_tools_buttons_factory.widget() -> &gtk::FlowBox {
                        set_halign: gtk::Align::Start,

                        set_column_spacing: 4,
                        set_row_spacing: 8,

                        set_selection_mode: gtk::SelectionMode::None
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
            card: CardComponent::builder()
                .launch(CardComponent::medium())
                .detach(),

            background: LazyPictureComponent::builder()
                .launch(LazyPictureComponent::default())
                .detach(),

            game_tools_buttons_factory: AsyncFactoryVecDeque::builder()
                .launch_default()
                .forward(sender.input_sender(), |msg| {
                    match msg {
                        GameToolButtonOutput::Clicked(index)
                            => GameLibraryDetailsInput::CallToolButton(index.current_index())
                    }
                }),

            game_banner_message: None,

            game_name: None,
            game_title: None,
            game_developer: None,
            game_publisher: None,

            game_integration: None,
            game_variant: None,

            game_launch_info: None,
            game_actions_pipeline: None,
            game_components_layout: None,
            game_tools_buttons: vec![],
            game_settings_layout: None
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
            GameLibraryDetailsInput::Clear => {
                self.game_tools_buttons_factory.guard().clear();

                self.game_name = None;
                self.game_title = None;
                self.game_developer = None;
                self.game_publisher = None;

                self.game_integration = None;
                self.game_variant = None;

                self.game_launch_info = None;
                self.game_actions_pipeline = None;
                self.game_components_layout = None;
                self.game_tools_buttons = vec![];
                self.game_settings_layout = None;
            }

            GameLibraryDetailsInput::SetGame {
                name,
                manifest,
                integration,
                variant,
                outdated
            } => {
                self.card.emit(CardComponentInput::SetImage(Some(
                    ImagePath::lazy_load_card(&manifest.game.images.poster)
                )));

                // Little trolling. I think you can sorry me.
                let date = time::OffsetDateTime::now_utc();

                let background_image = if date.month() == time::Month::April && date.day() == 1 {
                    ImagePath::resource("images/april-fools.jpg")
                } else {
                    ImagePath::lazy_load_background(&manifest.game.images.background)
                };

                self.background.emit(LazyPictureComponentMsg::SetImage(Some(background_image)));

                let config = config::get().await;

                let lang = config.language().ok();

                let title = match &lang {
                    Some(lang) => manifest.game.title.translate(lang),
                    None => manifest.game.title.default_translation()
                };

                let developer = match &lang {
                    Some(lang) => manifest.game.developer.translate(lang),
                    None => manifest.game.developer.default_translation()
                };

                let publisher = match &lang {
                    Some(lang) => manifest.game.publisher.translate(lang),
                    None => manifest.game.publisher.default_translation()
                };

                self.game_banner_message = if outdated {
                    Some(i18n!("game_outdated_package_loaded_title")
                        .unwrap_or("Outdated game package was loaded")
                        .to_string())
                } else {
                    None
                };

                self.game_name = Some(name);
                self.game_title = Some(title.to_string());
                self.game_developer = Some(developer.to_string());
                self.game_publisher = Some(publisher.to_string());

                self.game_integration = Some(integration);
                self.game_variant = Some(variant);

                sender.input(GameLibraryDetailsInput::UpdateGameInfo {
                    launch_info: true,
                    actions_pipeline: true,
                    components_layout: true,
                    tools_layout: true,
                    settings_layout: true
                });
            }

            GameLibraryDetailsInput::UpdateGameInfo {
                launch_info,
                actions_pipeline,
                components_layout,
                tools_layout,
                settings_layout
            } => {
                if let Some(integration) = &self.game_integration
                    && let Some(variant) = &self.game_variant
                {
                    if launch_info {
                        match integration.get_launch_info(variant) {
                            Ok(launch_info) => self.game_launch_info = launch_info,

                            Err(err) => {
                                self.game_launch_info = None;

                                tracing::error!(?err, "failed to request game launch info");

                                dialogs::error(
                                    i18n!("failed_request_game_launch_info")
                                        .unwrap_or("Failed to request game launch info"),
                                    err.to_string()
                                );
                            }
                        }
                    }

                    if actions_pipeline {
                        match integration.get_actions_pipeline(variant) {
                            Ok(pipeline) => self.game_actions_pipeline = pipeline.map(Arc::from),

                            Err(err) => {
                                self.game_actions_pipeline = None;

                                tracing::error!(?err, "failed to request game actions pipeline");

                                dialogs::error(
                                    i18n!("failed_request_game_actions_pipeline")
                                        .unwrap_or("Failed to request game actions pipeline"),
                                    err.to_string()
                                );
                            }
                        }
                    }

                    if components_layout {
                        match integration.get_components_layout(variant) {
                            Ok(layout) => self.game_components_layout = layout,

                            Err(err) => {
                                self.game_components_layout = None;

                                tracing::error!(?err, "failed to request game components layout");

                                dialogs::error(
                                    i18n!("failed_request_game_components_layout")
                                        .unwrap_or("Failed to request game components layout"),
                                    err.to_string()
                                );
                            }
                        }
                    }

                    if tools_layout {
                        match integration.get_tools_buttons(variant) {
                            Ok(Some(buttons)) => {
                                self.game_tools_buttons.clear();

                                let mut guards = self.game_tools_buttons_factory.guard();

                                guards.clear();

                                let config = config::get().await;

                                let lang = config.language().ok();

                                for button in buttons {
                                    let title = match &lang {
                                        Some(lang) => button.title().translate(lang),
                                        None => button.title().default_translation()
                                    };

                                    let description = button.description()
                                        .map(|description| {
                                            match &lang {
                                                Some(lang) => description.translate(lang),
                                                None => description.default_translation()
                                            }
                                        });

                                    guards.push_back(GameToolButtonInit {
                                        title: title.to_string(),
                                        description: description.map(String::from)
                                    });

                                    self.game_tools_buttons.push(button);
                                }
                            }

                            Ok(None) => {
                                self.game_tools_buttons_factory.guard().clear();
                                self.game_tools_buttons.clear();
                            }

                            Err(err) => {
                                self.game_tools_buttons_factory.guard().clear();
                                self.game_tools_buttons.clear();

                                tracing::error!(?err, "failed to request game tools buttons");

                                dialogs::error(
                                    i18n!("failed_request_game_tools_buttons")
                                        .unwrap_or("Failed to request game tools buttons"),
                                    err.to_string()
                                );
                            }
                        }
                    }

                    if settings_layout {
                        match integration.get_settings_layout(variant) {
                            Ok(layout) => self.game_settings_layout = layout,

                            Err(err) => {
                                self.game_settings_layout = None;

                                tracing::error!(?err, "failed to request game settings layout");

                                dialogs::error(
                                    i18n!("failed_request_game_settings_layout")
                                        .unwrap_or("Failed to request game settings layout"),
                                    err.to_string()
                                );
                            }
                        }
                    }
                }
            }

            GameLibraryDetailsInput::ScheduleGameActionsPipeline => {
                if let Some(game_name) = &self.game_name
                    && let Some(game_title) = &self.game_title
                    && let Some(actions_pipeline) = &self.game_actions_pipeline
                {
                    let _ = sender.output(GameLibraryDetailsOutput::ScheduleGameActionsPipeline {
                        game_name: game_name.clone(),
                        game_title: game_title.clone(),
                        actions_pipeline: actions_pipeline.clone()
                    });
                }
            }

            GameLibraryDetailsInput::OpenGameComponentsWindow => {
                if let Some(integration) = &self.game_integration
                    && let Some(variant) = &self.game_variant
                    && let Some(game_name) = &self.game_name
                    && let Some(game_title) = &self.game_title
                    && let Some(layout) = &self.game_components_layout
                {
                    let _ = sender.output(GameLibraryDetailsOutput::OpenGameComponentsWindow {
                        variant: variant.clone(),
                        integration: integration.clone(),
                        game_name: game_name.clone(),
                        game_title: game_title.clone(),
                        layout: layout.clone()
                    });
                }
            }

            GameLibraryDetailsInput::CallToolButton(index) => {
                if let Some(button) = self.game_tools_buttons.get(index) {
                    if let Err(err) = button.call() {
                        tracing::error!(?err, "failed to call game tool button");

                        dialogs::error(
                            i18n!("failed_call_game_tool_button")
                                .unwrap_or("Failed to call game tool button"),
                            err.to_string()
                        );
                    }

                    sender.input(GameLibraryDetailsInput::UpdateGameInfo {
                        launch_info: true,
                        actions_pipeline: true,
                        components_layout: true,
                        tools_layout: true,
                        settings_layout: true
                    });
                }
            }

            GameLibraryDetailsInput::OpenGameSettingsWindow => {
                if let Some(integration) = &self.game_integration
                    && let Some(variant) = &self.game_variant
                    && let Some(layout) = &self.game_settings_layout
                {
                    let _ = sender.output(GameLibraryDetailsOutput::OpenGameSettingsWindow {
                        variant: variant.clone(),
                        integration: integration.clone(),
                        layout: layout.clone()
                    });
                }
            }

            GameLibraryDetailsInput::OpenGameSandboxWindow => {
                if let Some(game_name) = &self.game_name
                    && let Some(integration) = &self.game_integration
                    && let Some(variant) = &self.game_variant
                {
                    let _ = sender.output(GameLibraryDetailsOutput::OpenGameSandboxWindow {
                        game_name: game_name.clone(),
                        variant: variant.clone(),
                        integration: integration.clone()
                    });
                }
            }

            GameLibraryDetailsInput::LaunchGame => {
                if let Some(game_name) = &self.game_name
                    && let Some(game_title) = &self.game_title
                    && let Some(info) = &self.game_launch_info
                {
                    let _ = sender.output(GameLibraryDetailsOutput::LaunchGame {
                        game_name: game_name.clone(),
                        game_title: game_title.clone(),
                        game_launch_info: info.clone()
                    });
                }
            }
        }
    }
}
