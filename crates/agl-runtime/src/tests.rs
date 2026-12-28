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

use std::path::PathBuf;

use mlua::prelude::*;

use agl_core::tasks;
use agl_core::network::downloader::Downloader;
use agl_core::export::network::reqwest;
use agl_locale::string::LocalizableString;

#[cfg(feature = "packages-support")]
use agl_packages::storage::Storage;

#[cfg(feature = "packages-support")]
use crate::scopes_list::ScopesList;

use crate::module::{Module, ModuleScope};
use crate::api::{ApiContext, ApiOptions};
use crate::runtime::{Runtime, RuntimeError, ModulePaths};

#[cfg(feature = "packages-support")]
const TESTS_DIR_URL: &str = "https://github.com/an-anime-team/anime-games-launcher/raw/refs/heads/next/crates/agl-runtime/tests";
// const TESTS_DIR_URL: &str = "http://127.0.0.1:8080";

fn get_test_dir(name: &str) -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir()
        .join(".agl-runtime-test")
        .join(name);

    if path.exists() {
        std::fs::remove_dir_all(&path)?;
    }

    std::fs::create_dir_all(&path)?;

    Ok(path)
}

fn get_runtime() -> Result<Runtime, RuntimeError> {
    fn translate(str: LocalizableString) -> String {
        str.default_translation().to_string()
    }

    let options = ApiOptions {
        lua: Lua::new(),
        reqwest_client: reqwest::Client::new(),

        #[cfg(feature = "torrent-api")]
        torrent_server: None,

        #[cfg(feature = "portal-api")]
        show_toast: Box::new(|_| {}),

        #[cfg(feature = "portal-api")]
        show_notification: Box::new(|_| {}),

        #[cfg(feature = "portal-api")]
        show_dialog: Box::new(|_| {}),

        #[cfg(feature = "secrets-api")]
        secrets_file: std::env::temp_dir()
            .join(".agl-runtime-load-packages-test.db"),

        translate
    };

    Runtime::new(options, ApiContext::default())
}

#[test]
fn simple_module() -> Result<(), RuntimeError> {
    let runtime = get_runtime()?;

    let module = Module {
        path: PathBuf::from("tests/simple_module/module.luau"),
        scope: ModuleScope::default()
    };

    let paths = ModulePaths {
        temp_dir: std::env::temp_dir(),
        modules_dir: std::env::temp_dir(),
        persistent_dir: std::env::temp_dir()
    };

    runtime.load_module("module", module, paths)?;

    let Some(module) = runtime.get_value::<LuaFunction>("module")? else {
        panic!("missing loaded module value");
    };

    runtime.set_value("test_1", "Amogus")?;
    runtime.set_value("test_2", "Sugoma")?;

    runtime.set_named_reference("module", "test_1", "name")?;

    assert_eq!(module.call::<String>(())?, "Hello, Amogus!");

    runtime.set_named_reference("module", "test_2", "name")?;

    assert_eq!(module.call::<String>(())?, "Hello, Sugoma!");

    Ok(())
}

#[cfg(feature = "packages-support")]
#[test]
fn simple_package() -> Result<(), Box<dyn std::error::Error>> {
    tasks::block_on(async move {
        let downloader = Downloader::default();
        let storage = Storage::open(get_test_dir("simple_package")?)?;

        let lock = storage.install_packages(&downloader, [
            format!("{TESTS_DIR_URL}/simple_package/package.json")
        ]).await?;

        let runtime = get_runtime()?;

        let paths = ModulePaths {
            temp_dir: std::env::temp_dir(),
            modules_dir: std::env::temp_dir(),
            persistent_dir: std::env::temp_dir()
        };

        let scopes_list = ScopesList::default();

        runtime.load_packages(&lock, &storage, &paths, &scopes_list)?;

        // Find some better and standardized way for querying loaded modules.
        let Some(module) = runtime.get_value::<LuaTable>("503c9n53idi9rhfsm7al00gc2f#module")? else {
            panic!("missing loaded module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        assert_eq!(module.call::<String>(())?, "Hello, World!\n");

        Ok(())
    })
}

#[cfg(feature = "packages-support")]
#[test]
fn dependency_module() -> Result<(), Box<dyn std::error::Error>> {
    tasks::block_on(async move {
        let downloader = Downloader::default();
        let storage = Storage::open(get_test_dir("dependency_module")?)?;

        let lock = storage.install_packages(&downloader, [
            format!("{TESTS_DIR_URL}/dependency_module/package.json")
        ]).await?;

        let runtime = get_runtime()?;

        let paths = ModulePaths {
            temp_dir: std::env::temp_dir(),
            modules_dir: std::env::temp_dir(),
            persistent_dir: std::env::temp_dir()
        };

        let scopes_list = ScopesList::default();

        runtime.load_packages(&lock, &storage, &paths, &scopes_list)?;

        // Find some better and standardized way for querying loaded modules.
        let Some(module) = runtime.get_value::<LuaTable>("4hnpqy6q7jjyga41s5vzdmz0yh#module")? else {
            panic!("missing loaded module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        runtime.set_value("test", "World")?;
        runtime.set_named_reference("6vq28ac1yw9dilf7ih4w2h0kdb#module", "test", "name")?;

        assert_eq!(module.call::<String>(())?, "Hello, World!");

        Ok(())
    })
}

#[cfg(feature = "packages-support")]
#[test]
fn nested_package() -> Result<(), Box<dyn std::error::Error>> {
    tasks::block_on(async move {
        let downloader = Downloader::default();
        let storage = Storage::open(get_test_dir("nested_package")?)?;

        let lock = storage.install_packages(&downloader, [
            format!("{TESTS_DIR_URL}/nested_package/package_1.json"),
            format!("{TESTS_DIR_URL}/nested_package/package_2.json")
        ]).await?;

        let runtime = get_runtime()?;

        let paths = ModulePaths {
            temp_dir: std::env::temp_dir(),
            modules_dir: std::env::temp_dir(),
            persistent_dir: std::env::temp_dir()
        };

        let scopes_list = ScopesList::default();

        runtime.load_packages(&lock, &storage, &paths, &scopes_list)?;

        // Find some better and standardized way for querying loaded modules.
        let Some(module) = runtime.get_value::<LuaTable>("0wbfqfvpsd5xfxx4wzkimxx9jb#module")? else {
            panic!("missing loaded module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        assert_eq!(module.call::<String>(())?, "Counter: 1");
        assert_eq!(module.call::<String>(())?, "Counter: 2");
        assert_eq!(module.call::<String>(())?, "Counter: 3");

        Ok(())
    })
}

#[cfg(feature = "packages-support")]
#[test]
fn input_module_no_refs() -> Result<(), Box<dyn std::error::Error>> {
    tasks::block_on(async move {
        let downloader = Downloader::default();
        let storage = Storage::open(get_test_dir("input_module_no_refs")?)?;

        let lock = storage.install_packages(&downloader, [
            format!("{TESTS_DIR_URL}/input_module_no_refs/package.json")
        ]).await?;

        let runtime = get_runtime()?;

        let paths = ModulePaths {
            temp_dir: std::env::temp_dir(),
            modules_dir: std::env::temp_dir(),
            persistent_dir: std::env::temp_dir()
        };

        let scopes_list = ScopesList::default();

        runtime.load_packages(&lock, &storage, &paths, &scopes_list)?;

        let Some(package_info) = lock.packages.values().next() else {
            return Err("missing package info".into());
        };

        let Some(sibling) = package_info.inputs.get("sibling") else {
            return Err("missing sibling input".into());
        };

        let Some(input_module) = package_info.inputs.get("input_module") else {
            return Err("missing input_module input".into());
        };

        let Some(output_module) = package_info.outputs.get("output_module") else {
            return Err("missing output_module output".into());
        };

        let Some(module) = runtime.get_value::<LuaTable>(
            format!("{}#module", input_module.hash.to_base32())
        )? else {
            panic!("missing loaded input module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        assert!(module.call::<LuaValue>(())?.is_nil());

        let Some(module) = runtime.get_value::<LuaTable>(
            format!("{}#module", output_module.hash.to_base32())
        )? else {
            panic!("missing loaded output module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        assert_eq!(
            module.call::<String>(())?,
            format!("{}:{}", sibling.hash.to_base32(), input_module.hash.to_base32())
        );

        Ok(())
    })
}

#[cfg(feature = "packages-support")]
#[test]
fn import_package_output() -> Result<(), Box<dyn std::error::Error>> {
    tasks::block_on(async move {
        let downloader = Downloader::default();
        let storage = Storage::open(get_test_dir("import_package_output")?)?;

        let lock = storage.install_packages(&downloader, [
            format!("{TESTS_DIR_URL}/import_package_output/package.json")
        ]).await?;

        let runtime = get_runtime()?;

        let paths = ModulePaths {
            temp_dir: std::env::temp_dir(),
            modules_dir: std::env::temp_dir(),
            persistent_dir: std::env::temp_dir()
        };

        let scopes_list = ScopesList::default();

        runtime.load_packages(&lock, &storage, &paths, &scopes_list)?;

        let Some(root) = lock.root.iter().next() else {
            return Err("missing root package".into());
        };

        let Some(package_info) = lock.packages.get(root) else {
            return Err("missing root package info".into());
        };

        let Some(main_module) = package_info.outputs.get("main") else {
            return Err("missing main output".into());
        };

        let Some(module) = runtime.get_value::<LuaTable>(
            format!("{}#module", main_module.hash.to_base32())
        )? else {
            panic!("missing loaded module value");
        };

        let module = module.raw_get::<LuaFunction>("value")?;

        assert_eq!(
            module.call::<String>(())?,
            "nested data:nested module:nested module"
        );

        Ok(())
    })
}
