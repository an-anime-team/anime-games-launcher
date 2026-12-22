# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [v2.4.0] - 22.12.2026

### Added

- Added Crypto API to the runtime with block cipher encryption/decryption
  (`crypto.encrypt`, `crypto.decrypt`) and digital signature support
  (`crypto.private_key`, `crypto.public_key`, `crypto.shared_secret`,
  `crypto.sign`, `crypto.verify`). Supported block ciphers include AES-128/192/256
  in GCM, SIV, GCM-SIV, CBC and CTR modes; digital signatures support RSA,
  P-256, P-384, K-256 (including ECDH shared secrets) and Ed25519.
- Added `hash.hmac` and `hash.hkdf` runtime APIs.
- Added `fs.symlink` runtime API to create symbolic links.
- Added `none` value for `general.network.proxy` config option to explicitly
  disable all proxies, including system proxy.
- Added native tar archives support for some compression algorithms.

### Fixed

- Fixed `Promise.finished` returning inverted value; promises now release their
  lock while invoking callbacks or blocking operations, and restore pending
  state when an error occurs.
- Fixed path normalization and permission checks in the runtime: paths are
  normalized before access checks, parent-prefix check fixed, `..` and symlinked
  parents handled, and `path.join` splits separators.
- Fixed Filesystem API bugs: `fs.copy` and `fs.move` now preserve symlinks,
  `fs.metadata` uses symlink metadata, `fs.close` flushes only writable handles,
  and source path access error message corrected.
- Fixed Archive API extracting while holding the handle lock, busy-spinning
  while draining progress, and not joining the worker when the progress
  callback errors.
- Fixed Downloader API holding task locks during callbacks/waiting and not
  aborting downloads when `on_update` errors.
- Fixed HTTP API leaking handles for failed requests and holding the global
  lock during blocking reads.
- Fixed Protobuf API map encoding (key/value kinds and message values),
  field-number lookup, and unknown enum values now fall back to integers.
- Fixed SQLite API leaking connection handles when `PRAGMA optimize` or
  `cache_flush` errors.
- Fixed `str.decode` rejecting unpadded input for `base64/nopad` and
  `base64/urlsafe-nopad`.
- Fixed Process API not reaping child processes after `kill`.
- Fixed Torrent API not enforcing read permissions for local torrent paths
  (now resolved under module directory) and not passing trackers when creating
  torrents.
- Fixed `bytes` read/read_to_end/read_exact/seek overflow issues and Lua buffer
  allocation bounds.
- Fixed game settings toggle groups shrinking in the launcher UI.

### Changed

- `hash.digitize_file` runtime API now reads files in 64 KiB chunks instead of
  8 KiB.

### Removed

- Removed shake hash support from sha3 hashes family.

## [v2.3.1] - 09.12.2026

### Added

- Allow users to alias host environment variables inside of game sandbox using
  `$VAR_NAME` syntax (e.g., `HOME=$HOME`).

### Fixed

- Mount `/dev/ntsync`, `/dev/nvidia0` and other proprietary nvidia driver
  devices in bwrap sandbox.
- Do not create empty files in `agl-runtime`'s `Downloader` struct before making
  HTTP request.
- Do not lazy load broken zero bytes images in launcher UI.
- Add missing `--unshare-X` flags for bwrap sandbox.
- Preserve game's CWD inside of bwrap sandbox.

## [v2.3.0] - 05.12.2026

### Added

- Added games sandboxing system currently powered by external bwrap binary.

### Fixed

- Fixed a bug in `archive.extract` runtime API progress reporting.

## [v2.2.1] - 21.10.2026

### Added

- Added "Stop" button to stop currently running actions pipeline. This button
  *will not* kill spawned processes, so pipelines for games that rely on
  external downloader binaries will not be stopped correctly. This can change in
  future updates.
- Added different blake2s and blake2b hash variants support to hashes API.
- Added multiple crc16/crc32/crc64 hashes variants to hashes API.
- Added `urlencoding` to `str.encode` and `str.decode` APIs.

### Changed

- Breaking: reworked hashes API. Instead of big endian all hashes are now using
  little endian encoding. Previously used big endian encoding was factually
  incorrect, introduced in earlier stages of development, and survived through
  multiple refactors of the runtime. Affected algorithms: all xxh and crc
  variants, 64 bit siphash variants and seahash.

## [v2.2.0] - 04.07.2026

### Added

- Games manifests got optional `manifest.game.name` field. It is used to
  deduplicate games from mirrored games integrations repositories.
- Added `free-to-play` and `adult-content` game manifest tags.
- Launcher will now show unstandard game manifest tags on the store page.
- Added Secrets API as universal solution to keep secret information that
  persists between module updates.
- Runtime APIs now accept list of paths that they cannot access. Secrets API
  database is automatically added to this list.
- Added `runtime.private_paths` launcher config property to configure list of
  paths to which runtime APIs will never have access. Process API can still
  access them as an exception. By default launcher will populate this property
  with a couple of chosen paths, including `$HOME/.ssh` and `$HOME/.gnupg`.
- Added [`TRACE`](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Methods/TRACE)
  request method to HTTP API.
- More operations in the launcher were replaced by async alternatives.
- Added `base32/nix` text encoding to `str.encode` and `str.decode` APIs.

### Fixed

- Fixed launcher settings UI updating after `reactivity = none` entries changes.
- Fixed launcher's garbage collector deleting games integrations resources.

### Changed

- Renamed some game manifest tags (old variants kept as aliases):
  - `social` -> `social-features`;
  - `controller` -> `controller-support`;
  - `payments` -> `in-game-purchases`.
- Game tags on the launcher's store page are now sorted.
- `torrent.add` API's `output_folder` option was renamed to `output_directory`.
  Old variant is kept as alias for backward compatibility.
- `portal.open_folder` API was renamed to `portal.open_directory`. Old function
  is kept as alias for backward compatibility.
- Modules allow lists were renamed to scopes lists. Launcher will automatically
  rename the standard game-integrations URL to the new one.
- Reduced Filesystem API's files RAM buffer size from 4 MiB to 64 KiB.
- Some Filesystem API functions now make symlinks only if target of family is
  unix.
- `fs.read_dir` API now uses real async operations instead of blocking function.
- Now launcher will silently ignore games registries and games manifests
  updating during startup.
- Games cards on the store page are now loaded in the order of their appearance
  in the games registries, in the order the registries URLs are listed in the
  launcher's config file. If many games with the same name available, the first
  one will be selected, and other will be ignored with a warning log.
- Games lock files are now stored under `[name_hash]-[sanitized_name]` file
  name, where hash is base16 seahash value, and name is taken from the manifest.
  If it's not avaialble, then the previous naming scheme is used. Old file names
  will automatically be renamed to the new format if possible.
- Launcher will load old game packages, but show a message about game package
  being outdated.
- Changed packages hash format to `nix_base32(blake3_128([...]))`.

### Removed

- Removed some game manifest tags:
  - `performance-issues`;
  - `anti-cheat`;
  - `workarounds`.

## [v2.1.1] - 01.07.2026

### Added

- Games API got new values format for `enum` and `selector` settings entries.
- Added `accessed_at` field to the `fs.metadata` runtime API.
- Added `import` function to the runtime API.
- Added Japanese and Portuguese translations.
- Cache, resources, modules, and temporary directories got garbage collection
  mechanism in the launcher controlled by related config file settings. Now
  launcher will automatically scan these directories at startup and delete old
  (unused) files / directories.
- Launcher now will set parent game binary's directory as the spawned game
  process's current working directory.
- Added `locales.py` script to work with launcher localizations.

### Changed

- All network connections now respect system proxy settings. Used proxy address
  can be overridden in the launcher's config file.
- `fs.metadata` runtime API will set `created_at`, `modified_at` and
  `accessed_at` as `nil` instead of returning an error if user file system
  doesn't support these fields.
- Many internal IO operations were made async.
- `general.network.proxy.url` and `general.network.proxy.mode` launcher settings
  were replaced by `general.network.proxy` string. Previous
  `general.network.proxy.url` value will be moved to the new
  `general.network.proxy` field.
- Network requests user agent string was changed to
  `anime-games-launcher/v<version>` in the launcher, and to `anirun/v<version>`
  in the anirun CLI. Previously application version didn't have `v` letter
  prefix in the user agent string.
- Some environment variables were renamed:
  - `LAUNCHER_DATA_FOLDER` -> `LAUNCHER_DATA_DIR`;
  - `LAUNCHER_CONFIG_FOLDER` -> `LAUNCHER_CONFIG_DIR`;
  - `LAUNCHER_CACHE_FOLDER` -> `LAUNCHER_CACHE_DIR`.

## [v2.1.0] - 16.05.2026

### Added

- Added Italian translations.
- Added game integration agreements.
- When launched in debug mode (`--agl-debug` flag) the launcher will show
  entries names for settings and components as hints.
- Added new settings entry format for secrets (e.g. passwords).
- Added optional game components system which required a big rewrite of the
  launcher's backend code.
- Added Protobuf API to the lua runtime.

### Fixed

- Selectable strings are not highlighted, focused or selected by default
  anymore.
- Game variants are now properly selected and propagated to the lua side.
- Actions in the actions pipeline window now properly render their descriptions.
- Fixed a bug when the game library details window was updated 3 times instead
  of 1.
- Fixed automatic game selection on the library page if "open in library" button
  on the game store page was clicked.
- Fixed system language identification.

### Changed

- HTTP API headers are now case-insensitive

## [v2.0.0] - 22.03.2026

### Added

- Strings translations engine now respects regional language variants.
- Added Indonesian launcher translations.
- Added `--agl-debug` launcher launch flag to display trace logs in release
  builds.
- Added spinner widget to the actions pipeline window if the current action has
  no progress and no text.

### Fixed

- Fixed `process.exec`'s `Promise` awaiting.
- Fixed rendering of long game titles.
- Fixed empty pipeline action description setting.

### Changed

- Improved actions pipeline chart rendering. Now it uses 5-step WMA over the
  points history.

### Removed

- Removed automatic luau engine garbage collection from the launcher's side.
  It was causing a UI thread blocks.

## [v2.0.0-rc1] - 19.03.2026

### Added

- Added `anirun` binary to test luau runtime packages and modules.
- Added BSON format support in `string.encode`, `string.decode` runtime APIs.
- Added support for functions without output (without `return` statements) in
  `Promise.poll` runtime API.
- Added custom user agent in all the HTTP requests, including downloader runtime
  API: `User-Agent: anime-games-launcher/<version>`. The HTTP runtime API can
  overwrite this value, but downloader API cannot. All the launcher's own
  requests will use this custom user agent too.
- Added standard luau `number` table to support advanced arithmetic functions
  in the luau runtime. Global environment table building was slightly optimized
  too.
- Added `stringify` runtime API to convert lua objects to strings and return
  them back to the lua runtime side.
- Added "No games available" status in store page.
- Added `str.lowercase`, `str.uppercase` and `str.trim` runtime APIs to support
  unicode characters (standard lua functions work only with ASCII).
- Added `selector` and `number` game settings entry formats.
- Added search bar to `enum` game settings entry if there's 10 or more values
  available.
- Added `tools.get_buttons` game integration function. Now integrations can add
  their own buttons to the library details page for different needs, e.g.
  "Delete game files", or "Open wine config". Clicking on these buttons will
  reload game info after the button's callback is executed.
- Added launcher-side luau runtime garbage collection task, and related
  `runtime.collect_garbage_interval` config. While luau engine itself should
  perform garbage collection automatically, launcher will perform full
  collection cycles from time to time. This can be disabled by settings this
  config to `0`.

### Fixed

- Fixed `hash.digitize_file` runtime API stack overflow.
- Fixed `POST` method name in HTTP runtime API.
- Fixed game scope overwriting with default values in added games' manifests.
- Fixed default image rendering in horizontal lazy loadable pictures. Previously
  only vertical pictures (cards) had proper default image scaling and
  positioning.
- Fixed tests and CI workflows.

### Changed

- Disable human panic in debug builds.
- Return `nil` in `compression.read` runtime API if nothing to read.
- Changed `string.encode` and `string.decode` runtime API args order. Now
  in all the similar APIs the algorithm name goes first, arguments go next.
- In game details within the store page, carousel will now hide controls if
  there's only one picture available.
- Featured games are now shown before non-featured games.

## [v2.0.0-beta4] - 03.01.2026

### Added

- `torrent.add` API got `restart` option to restart already added torrents.
- Added launcher localization using in-house `agl-locale` crate;
  English, Russian, German and Portuguese languages are supported now.
- Game integrations now can be returned by a function to support lazy loading.
- Added task API with `Promise` userdata type. If returned from runtime - the
  actual work happens in background and doesn't block lua engine thread.
- Added `await` runtime function to resolve different lua types, including
  functions, coroutines (threads), `Promises` and more.
- Added `Bytes` userdata type to replace tables of numbers used to represent
  bytes on lua side. Most of runtime API methods were reworked to return and
  accept this custom type.
- Added system API to query system-related information, currently local and UTC
  time, environment variables and binaries paths.

### Fixed

- Actions pipeline execution graph now resets on window close.
- Fixed vertical distance between store page game cards.
- Fixed `http.fetch` options parsing.
- Process API now doesn't resolve the binary path and doesn't check for relative
  path.

### Changed

- Force torrent API to add global torrents list to each added torrent.
- Display progress bar in actions pipeline window even if current progress is 0.
- Updated lua engine version; 64 bit numbers should be supported now.
- Changed required GTK4 and libadwaita versions to support older linux distros.
- Add more environment variables to parse system language from.
- Renamed network API to HTTP API.
- Most of runtime API methods were promisified (reworked to return `Promise`)
  and perform actual work in background to not to block lua engine thread.
- In-RAM memory buffers for some APIs were increased for better performance.
- Sqlite API now can accept functions, coroutines (threads), `Promise` and
  `Bytes` types as query params (they will be resolved into actual values).

### Removed

- Removed unused `utils` and `i18n` launcher modules.

## [v2.0.0-beta3] - 24.12.2025

### Added

- Added special handling for empty game editions list.
- Added runtime torrent API.
- Added `sleep` runtime function.

### Changed

- Improve actions pipeline graph drawing.

## [v2.0.0-beta2] - 22.12.2025

### Added

- Added separate read and write permissions to sandboxed filesystem paths in
  modules runtime.
- Added modules allow lists. Modules runtime tries to read module's scope from
  it and falls back to default values.
- Add module scope to the game package lock. This scope will be applied to all
  the modules used by the game integration (game-specific sandbox permissions)
- Added portal API.
- Added logging for runtime modules loading.

### Fixed

- Fixed layout of the games store details page.
- Provide most of default lua functions for runtime modules.
- Input resources of a package are now allowed to be read by output modules of
  this package.
- Fixed panic message on application close.
- Fixed game launch info hint being `nil` when unset.

### Changed

- Changed logging filters for stdout and `debug.log` file.
- Game integration pipeline actions now don't need to return any (boolean)
  output from `perform` functions.
- Changed pipeline actions graph update rate to 0.5 seconds.
- In many manifests `format` is expected instead of `version`. For now `version`
  is accepted as fallback field.

## [v2.0.0-beta1] - 20.12.2025

🚀 Complete rework of the app

## [v2.0.0-alpha2] - 23.04.2025

### Added

- Added game description wrapping on the store page.
- Added `fs.seek_rel` and `fs.truncate` methods to the v1 packages standard.
- Added SQLite and Portals APIs for v1 packages standard.
- Automatically resolve relative paths in v1 standard's filesystem API.

### Fixed

- Fixed null values decoding from `json` and other formats in the `str.decode`
  v1 packages standard.
- Fixed total download size detection in v1 standard's Downloader API.

### Changed

- Updated `mlua` to version ^0.10.
- Slightly optimized lua tables creation in many places.
- Disabled low-level network-related logging.
- Updated v1 standard's Downloader API to allow parallel download tasks.
- Changed path returned by the `path.persist_dir` method in the v1 packages
  standard.
- Updated packages loading order in the engine code.
- Made game editions optional in the v1 games integrations standard.
- Enum rows returned from the v1 games integrations standard are now forcely
  sorted.
- Now v1 packages engine's `clone` function preserves metatables.

### Removed

- Removed `update-unavailable` game status from the v1 games integrations
  standard.

## [v2.0.0-alpha1] - 14.04.2025

🚀 Complete rewrite, first public alpha release.

## [v1.0.2] - 21.01.2024

### Changed

- Fixed German.
- Replaced `v1_network_http_get` with more powerful `v1_network_fetch`.

## [v1.0.1] - 20.01.2024

### Added

- Added Chinese.
- Added Portuguese.
- Added German.
- Added outdated games category.
- Added virtual desktop preference.
- Added xxhash support.
- Added `pre_transition` optional API.

### Changed

- Updated `v1_network_http_get` standard.

## [v1.0.0] - 13.01.2024

🚀 Initial release

<br>

[unreleased]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.4.0...next
[v2.4.0]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.3.1...v2.4.0
[v2.3.1]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.3.0...v2.3.1
[v2.3.0]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.2.1...v2.3.0
[v2.2.1]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.2.0...v2.2.1
[v2.2.0]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.1.1...v2.2.0
[v2.1.1]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.1.0...v2.1.1
[v2.1.0]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0...v2.1.0
[v2.0.0]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-rc1...v2.0.0
[v2.0.0-rc1]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-beta4...v2.0.0-rc1
[v2.0.0-beta4]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-beta3...v2.0.0-beta4
[v2.0.0-beta3]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-beta2...v2.0.0-beta3
[v2.0.0-beta2]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-beta1...v2.0.0-beta2
[v2.0.0-beta1]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-alpha2...v2.0.0-beta1
[v2.0.0-alpha2]: https://github.com/an-anime-team/anime-games-launcher/compare/v2.0.0-alpha1...v2.0.0-alpha2
[v2.0.0-alpha1]: https://github.com/an-anime-team/anime-games-launcher/compare/v1.0.2...v2.0.0-alpha1
[v1.0.2]: https://github.com/an-anime-team/anime-games-launcher/compare/v1.0.1...v1.0.2
[v1.0.1]: https://github.com/an-anime-team/anime-games-launcher/compare/v1.0.0...v1.0.1
[v1.0.0]: https://github.com/an-anime-team/anime-games-launcher/releases/tag/v1.0.0
