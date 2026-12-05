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

use relm4::prelude::*;
use adw::prelude::*;

use agl_core::tasks;

use crate::{consts, i18n};
use crate::utils::{move_dir, MoveOptions, FileConflictPolicy};
use crate::ui::dialogs;

#[derive(Debug)]
pub enum SandboxMoveFilesWindowInput {
    /// Set the files source directory. Called when the window is about to be
    /// displayed.
    SetData {
        from: PathBuf
    },

    SelectFolder,
    FolderSelected(PathBuf),

    SetKeepFiles(bool),
    SetConflict(FileConflictPolicy),

    /// Start the move/copy process.
    StartMove,

    /// Update the progress bar value.
    SetProgress {
        text: String,
        fraction: f64
    },

    /// Move/copy process is finished.
    Finished(Result<PathBuf, String>)
}

#[derive(Debug, Clone)]
pub enum SandboxMoveFilesWindowOutput {
    /// Files were successfully moved, and the game data directory should be
    /// updated to the given path.
    Moved {
        data_dir: PathBuf
    }
}

#[derive(Debug, Clone)]
pub struct SandboxMoveFilesWindow {
    window: adw::PreferencesDialog,

    from_path: Option<PathBuf>,
    to_path: Option<PathBuf>,

    keep_files: bool,
    conflict: FileConflictPolicy,

    is_moving: bool,
    progress_text: String,
    progress_fraction: f64
}

impl SandboxMoveFilesWindow {
    /// Text representation of the files source directory shown in the UI.
    fn current_text(&self) -> String {
        self.from_path.as_ref()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    /// Text representation of the destination directory shown in the UI.
    fn destination_text(&self) -> String {
        self.to_path.as_ref()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                i18n!("game_sandbox_move_files_to_path_missing")
                    .unwrap_or("Not specified")
                    .to_string()
            })
    }
}

#[relm4::component(pub, async)]
impl SimpleAsyncComponent for SandboxMoveFilesWindow {
    type Init = ();
    type Input = SandboxMoveFilesWindowInput;
    type Output = SandboxMoveFilesWindowOutput;

    view! {
        #[root]
        adw::PreferencesDialog {
            set_title: i18n!("game_sandbox_move_files_title")
                .unwrap_or("Move files"),

            set_content_width: 600,
            set_content_height: 400,

            #[watch]
            set_can_close: !model.is_moving,

            add_css_class?: consts::APP_DEBUG.then_some("devel"),

            add = &adw::PreferencesPage {
                add = &adw::PreferencesGroup {
                    #[watch]
                    set_visible: !model.is_moving,

                    set_title: i18n!("game_sandbox_move_files_title")
                        .unwrap_or("Move files"),

                    adw::ActionRow {
                        set_title: i18n!("game_sandbox_move_files_from_path_title")
                            .unwrap_or("Current location"),

                        #[watch]
                        set_subtitle: &model.current_text()
                    },

                    adw::ActionRow {
                        set_title: i18n!("game_sandbox_move_files_to_path_title")
                            .unwrap_or("New location"),

                        #[watch]
                        set_subtitle: &model.destination_text(),

                        add_suffix = &gtk::Button {
                            set_valign: gtk::Align::Center,

                            add_css_class: "flat",

                            adw::ButtonContent {
                                set_icon_name: "folder-open-symbolic",

                                set_label: i18n!("game_sandbox_move_files_select_folder_action")
                                    .unwrap_or("Choose")
                            },

                            connect_clicked => SandboxMoveFilesWindowInput::SelectFolder
                        }
                    },

                    adw::SwitchRow {
                        set_title: i18n!("game_sandbox_move_files_keep_files_title")
                            .unwrap_or("Keep original files"),

                        set_subtitle: i18n!("game_sandbox_move_files_keep_files_description")
                            .unwrap_or("Do not delete files from the current location"),

                        #[watch]
                        set_active: model.keep_files,

                        connect_active_notify[sender] => move |row| {
                            sender.input(SandboxMoveFilesWindowInput::SetKeepFiles(
                                row.is_active()
                            ));
                        }
                    },

                    adw::ActionRow {
                        set_title: i18n!("game_sandbox_move_files_on_match_title")
                            .unwrap_or("On file match"),

                        add_suffix = &adw::ToggleGroup {
                            set_valign: gtk::Align::Center,

                            #[watch]
                            set_active: model.conflict.index(),

                            add = adw::Toggle {
                                set_label: Some(
                                    i18n!("game_sandbox_move_files_on_match_skip")
                                        .unwrap_or("Do nothing")
                                )
                            },

                            add = adw::Toggle {
                                set_label: Some(
                                    i18n!("game_sandbox_move_files_on_match_newer")
                                        .unwrap_or("Use newer")
                                )
                            },

                            add = adw::Toggle {
                                set_label: Some(
                                    i18n!("game_sandbox_move_files_on_match_replace")
                                        .unwrap_or("Replace")
                                )
                            },

                            connect_active_notify[sender] => move |group| {
                                sender.input(SandboxMoveFilesWindowInput::SetConflict(
                                    FileConflictPolicy::from_index(group.active())
                                ));
                            }
                        }
                    }
                },

                add = &adw::PreferencesGroup {
                    set_halign: gtk::Align::Start,

                    #[watch]
                    set_visible: !model.is_moving,

                    gtk::Button {
                        set_css_classes: &["suggested-action", "pill"],

                        #[watch]
                        set_sensitive: model.to_path.is_some(),

                        adw::ButtonContent {
                            set_icon_name: "folder-open-symbolic",

                            set_label: i18n!("game_sandbox_data_dir_move_title")
                                .unwrap_or("Move")
                        },

                        connect_clicked => SandboxMoveFilesWindowInput::StartMove
                    }
                },

                add = &adw::PreferencesGroup {
                    #[watch]
                    set_visible: model.is_moving,

                    adw::ActionRow {
                        set_title: i18n!("game_sandbox_move_files_from_path_title")
                            .unwrap_or("Current location"),

                        #[watch]
                        set_subtitle: &model.current_text()
                    },

                    adw::ActionRow {
                        set_title: i18n!("game_sandbox_move_files_to_path_title")
                            .unwrap_or("New location"),

                        #[watch]
                        set_subtitle: &model.destination_text()
                    },

                    adw::ActionRow {
                        set_title: "Moving files",

                        #[watch]
                        set_subtitle: &model.progress_text,

                        add_suffix = &gtk::ProgressBar {
                            set_hexpand: true,
                            set_show_text: true,

                            set_valign: gtk::Align::Center,
                            set_halign: gtk::Align::Fill,

                            #[watch]
                            set_fraction: model.progress_fraction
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

            from_path: None,
            to_path: None,

            keep_files: false,
            conflict: FileConflictPolicy::Replace,

            is_moving: false,
            progress_text: String::new(),
            progress_fraction: 0.0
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
            SandboxMoveFilesWindowInput::SetData { from } => {
                self.from_path = Some(from);
                self.to_path = None;

                self.keep_files = false;
                self.conflict = FileConflictPolicy::Replace;

                self.is_moving = false;
                self.progress_text = String::new();
                self.progress_fraction = 0.0;

                if let Some(window) = relm4::main_adw_application().active_window() {
                    self.window.present(Some(&window));
                } else {
                    self.window.present(None::<&gtk::Widget>);
                }
            }

            SandboxMoveFilesWindowInput::SelectFolder => {
                let sender = sender.clone();

                let Some(parent) = self.window.root()
                    .and_downcast::<gtk::Window>()
                else {
                    return;
                };

                dialogs::select_folder(
                    &parent,
                    i18n!("game_sandbox_move_files_select_folder_title")
                        .unwrap_or("Select destination folder"),
                    move |path| {
                        sender.input(SandboxMoveFilesWindowInput::FolderSelected(path));
                    }
                );
            }

            SandboxMoveFilesWindowInput::FolderSelected(path) => {
                self.to_path = Some(path);
            }

            SandboxMoveFilesWindowInput::SetKeepFiles(keep_files) => {
                self.keep_files = keep_files;
            }

            SandboxMoveFilesWindowInput::SetConflict(conflict) => {
                self.conflict = conflict;
            }

            SandboxMoveFilesWindowInput::StartMove => {
                let (Some(from), Some(to)) = (
                    self.from_path.clone(),
                    self.to_path.clone()
                ) else {
                    return;
                };

                self.is_moving = true;
                self.progress_text = String::new();
                self.progress_fraction = 0.0;

                let options = MoveOptions {
                    keep_source: self.keep_files,
                    conflict: self.conflict
                };

                tasks::spawn_blocking(move || {
                    let result = move_dir(
                        &from,
                        &to,
                        options,
                        |progress| {
                            sender.input(SandboxMoveFilesWindowInput::SetProgress {
                                text: progress.current_file.to_string_lossy().to_string(),
                                fraction: progress.fraction()
                            });
                        }
                    );

                    sender.input(SandboxMoveFilesWindowInput::Finished(
                        match result {
                            Ok(_) => Ok(to),
                            Err(err) => Err(err.to_string())
                        }
                    ));
                });
            }

            SandboxMoveFilesWindowInput::SetProgress { text, fraction } => {
                self.progress_text = text;
                self.progress_fraction = fraction;
            }

            SandboxMoveFilesWindowInput::Finished(result) => {
                self.is_moving = false;

                match result {
                    Ok(data_dir) => {
                        let _ = sender.output(SandboxMoveFilesWindowOutput::Moved {
                            data_dir
                        });

                        self.window.force_close();
                    }

                    Err(err) => {
                        tracing::error!(?err, "failed to move game files");

                        dialogs::error(
                            i18n!("failed_move_game_files")
                                .unwrap_or("Failed to move game files"),
                            err
                        );
                    }
                }
            }
        }
    }
}
