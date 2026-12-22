// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-runtime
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
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agl_core::export::network::reqwest::Client;
use agl_core::tasks;
use agl_core::network::downloader::{Downloader, DownloadOptions};

use super::*;

pub const DOWNLOADER_WAIT_UPDATE_INTERVAL: Duration = Duration::from_millis(50);

pub struct DownloaderApi {
    lua: Lua,

    downloader_create: LuaFunction,
    downloader_download: LuaFunctionBuilder,
    downloader_progress: LuaFunction,
    downloader_wait: LuaFunction,
    downloader_abort: LuaFunction,
    downloader_close: LuaFunction
}

impl DownloaderApi {
    pub fn new(
        lua: Lua,
        api_context: ApiContext,
        client: Client
    ) -> Result<Self, LuaError> {
        let downloader_handles = Arc::new(Mutex::new(HashMap::new()));
        let tasks_handles = Arc::new(Mutex::new(HashMap::new()));

        Ok(Self {
            downloader_create: {
                let downloader_handles = downloader_handles.clone();

                lua.create_function(move |_lua: &Lua, ()| {
                    let downloader = Downloader::from_client(client.clone());

                    let mut handles = downloader_handles.lock()
                        .map_err(|err| {
                            LuaError::external("failed to register downloader handle")
                                .context(err)
                        })?;

                    let mut handle = rand::random::<i32>();

                    while handles.contains_key(&handle) {
                        handle = rand::random::<i32>();
                    }

                    handles.insert(handle, downloader);

                    Ok(handle)
                })?
            },

            downloader_download: {
                let api_context = api_context.clone();
                let downloader_handles = downloader_handles.clone();
                let tasks_handles = tasks_handles.clone();

                Box::new(move |lua: &Lua, module_context: &ModuleContext| {
                    let api_context = api_context.clone();
                    let module_context = module_context.clone();
                    let downloader_handles = downloader_handles.clone();
                    let tasks_handles = tasks_handles.clone();

                    lua.create_function(move |_, (handle, options): (i32, LuaTable)| {
                        let url = options.get::<LuaString>("url")?;
                        let mut output_file = options.get::<PathBuf>("output_file")?;

                        if output_file.is_relative() {
                            output_file = module_context.module_dir.join(output_file);
                        }

                        output_file = normalize_path(output_file, true)
                            .map_err(|err| {
                                LuaError::external(format!("failed to normalize output file path: {err}"))
                            })?;

                        if !api_context.can_access_path(&output_file) {
                            return Err(LuaError::external("output file path cannot be accessed"));
                        }

                        if !module_context.can_write_path(&output_file) {
                            return Err(LuaError::external("no output file path write permissions"));
                        }

                        if let Some(parent) = output_file.parent() && !parent.is_dir() {
                            std::fs::create_dir_all(parent)?;
                        }

                        let mut download_options = DownloadOptions {
                            continue_download: true,
                            on_update: None,
                            on_finish: None
                        };

                        if let Ok(value) = options.get("continue_download") {
                            download_options.continue_download = value;
                        }

                        // If we make a rust callback in downloader options -
                        // there will be a deadlock because the lua engine is
                        // blocked by the `downloader.wait` function.
                        let on_update = options.get::<LuaFunction>("on_update").ok();
                        let on_finish = options.get::<LuaFunction>("on_finish").ok();

                        let downloader_handles = downloader_handles.lock()
                            .map_err(|err| {
                                LuaError::external("failed to register downloader handle")
                                    .context(err)
                            })?;

                        let Some(downloader) = downloader_handles.get(&handle) else {
                            return Err(LuaError::external("invalid downloader handle"));
                        };

                        let mut tasks_handles = tasks_handles.lock()
                            .map_err(|err| {
                                LuaError::external("failed to register downloader task handle")
                                    .context(err)
                            })?;

                        let task = downloader.download_with_options(
                            url.to_string_lossy(),
                            output_file,
                            download_options
                        );

                        let mut handle = rand::random::<i32>();

                        while tasks_handles.contains_key(&handle) {
                            handle = rand::random::<i32>();
                        }

                        tasks_handles.insert(handle, (task, on_update, on_finish));

                        Ok(handle)
                    })
                })
            },

            downloader_progress: {
                let tasks_handles = tasks_handles.clone();

                lua.create_function(move |lua: &Lua, handle: i32| {
                    let (current, total, fraction, finished, on_update) = {
                        let handles = tasks_handles.lock()
                            .map_err(|err| {
                                LuaError::external("failed to read downloader handle")
                                    .context(err)
                            })?;

                        let Some((task, on_update, _)) = handles.get(&handle) else {
                            return Err(LuaError::external("invalid download task handle"));
                        };

                        (
                            task.current(),
                            task.total(),
                            task.fraction(),
                            task.is_finished(),
                            on_update.clone()
                        )
                    };

                    let progress = lua.create_table_with_capacity(0, 4)?;

                    progress.raw_set("current", current)?;
                    progress.raw_set("total", total)?;
                    progress.raw_set("fraction", fraction)?;
                    progress.raw_set("finished", finished)?;

                    if let Some(on_update) = on_update {
                        on_update.call::<()>((current, total))?;
                    }

                    Ok(progress)
                })?
            },

            downloader_wait: {
                let tasks_handles = tasks_handles.clone();

                lua.create_function(move |_lua: &Lua, handle: i32| {
                    let Some((task, on_update, on_finish)) = ({
                        let mut handles = tasks_handles.lock()
                            .map_err(|err| {
                                LuaError::external("failed to read downloader handle")
                                    .context(err)
                            })?;

                        handles.remove(&handle)
                    }) else {
                        return Err(LuaError::external("invalid download task handle"));
                    };

                    while !task.is_finished() {
                        if let Some(on_update) = &on_update {
                            let current = task.current();
                            let total = task.total();

                            if let Err(err) = on_update.call::<()>((current, total)) {
                                task.abort();

                                return Err(err);
                            }
                        }

                        std::thread::sleep(DOWNLOADER_WAIT_UPDATE_INTERVAL);
                    }

                    let result = tasks::block_on(task.wait())
                        .map_err(LuaError::external)?;

                    if let Some(on_finish) = on_finish {
                        on_finish.call::<()>(result)?;
                    }

                    Ok(result)
                })?
            },

            downloader_abort: {
                let tasks_handles = tasks_handles.clone();

                lua.create_function(move |_lua: &Lua, handle: i32| {
                    let mut handles = tasks_handles.lock()
                        .map_err(|err| {
                            LuaError::external("failed to read downloader handle")
                                .context(err)
                        })?;

                    if let Some((task, _, _)) = handles.remove(&handle) {
                        task.abort();
                    }

                    Ok(())
                })?
            },

            downloader_close: {
                let downloader_handles = downloader_handles.clone();

                lua.create_function(move |_lua: &Lua, handle: i32| {
                    downloader_handles.lock()
                        .map_err(|err| {
                            LuaError::external("failed to read downloader handle")
                                .context(err)
                        })?
                        .remove(&handle);

                    Ok(())
                })?
            },

            lua
        })
    }

    /// Create new lua table with API functions.
    pub fn create_env(&self, context: &ModuleContext) -> Result<LuaTable, LuaError> {
        let env = self.lua.create_table_with_capacity(0, 6)?;

        env.raw_set("create", &self.downloader_create)?;
        env.raw_set("download", (self.downloader_download)(&self.lua, context)?)?;
        env.raw_set("progress", &self.downloader_progress)?;
        env.raw_set("wait", &self.downloader_wait)?;
        env.raw_set("abort", &self.downloader_abort)?;
        env.raw_set("close", &self.downloader_close)?;

        Ok(env)
    }
}

// #[cfg(test)]
// mod tests {
//     use super::*;

//     #[test]
//     fn downloader_download() -> anyhow::Result<()> {
//         let lua = Lua::new();
//         let api = DownloaderAPI::new(lua.clone())?;

//         let env = api.create_env(&Context {
//             resource_hash: Hash::rand(),
//             temp_folder: std::env::temp_dir(),
//             module_folder: std::env::temp_dir(),
//             persistent_folder: std::env::temp_dir(),
//             input_resources: vec![],
//             ext_process_api: false,
//             ext_allowed_paths: vec![],
//             local_validator: LocalValidator::open(std::env::temp_dir().join("local_validator.json"))?
//         })?;

//         let path = std::env::temp_dir().join(".agl-v1-downloader-test-dxvk.tar.gz");

//         let downloader = env.call_function::<i64>("create", ())?;

//         let options = lua.create_table()?;

//         options.set("url", "https://github.com/doitsujin/dxvk/releases/download/v2.6.1/dxvk-2.6.1.tar.gz")?;
//         options.set("output_file", path.to_string_lossy().to_string())?;
//         options.set("continue_downloading", false)?;

//         let task = env.call_function::<i64>("download", (downloader, options))?;

//         let mut progress = env.call_function::<LuaTable>("progress", task)?;

//         while progress.get::<u64>("total")? == 0 {
//             progress = env.call_function::<LuaTable>("progress", task)?;
//         }

//         assert!(!progress.get::<bool>("finished")?);

//         let total = env.call_function::<u64>("wait", task)?;

//         assert_eq!(total, progress.get::<u64>("total")?);
//         assert_eq!(Hash::for_entry(path)?, Hash(12012134683777074236));

//         Ok(())
//     }
// }
