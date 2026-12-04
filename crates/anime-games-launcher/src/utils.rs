// SPDX-License-Identifier: GPL-3.0-or-later
//
// anime-games-launcher
// Copyright (C) 2025  Nikita Podvirnyi <krypt0nn@dawn.wine>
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

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;

/// Generate pretty time output from given seconds.
///
/// ```
/// assert_eq!(pretty_seconds(1),    "00:00:01");
/// assert_eq!(pretty_seconds(60),   "00:01:00");
/// assert_eq!(pretty_seconds(3600), "01:00:00");
/// ```
pub fn pretty_seconds(mut seconds: u64) -> String {
    let hours = seconds / 3600;

    seconds -= hours * 3600;

    let hours = if hours < 10 {
        format!("0{hours}")
    } else {
        hours.to_string()
    };

    let minutes = seconds / 60;

    seconds -= minutes * 60;

    let minutes = if minutes < 10 {
        format!("0{minutes}")
    } else {
        minutes.to_string()
    };

    let seconds = if seconds < 10 {
        format!("0{seconds}")
    } else {
        seconds.to_string()
    };

    format!("{hours}:{minutes}:{seconds}")
}

/// Copy buffer size.
const COPY_BUFFER_SIZE: usize = 1024 * 1024;

/// Policy applied to files that already exist in the destination directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FileConflictPolicy {
    /// Keep the existing destination file and skip the source one.
    #[default]
    Skip,

    /// Replace the destination file if the source one is newer.
    UseNewer,

    /// Always replace the destination file.
    Replace
}

/// Options of the directory move/copy operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MoveOptions {
    /// Copy files without deleting them from the source directory.
    pub keep_source: bool,

    /// Policy applied to files that already exist in the destination
    /// directory.
    pub conflict: FileConflictPolicy
}

impl FileConflictPolicy {
    /// All available policies, in the order they're displayed in the UI.
    pub const ALL: [Self; 3] = [
        Self::Skip,
        Self::UseNewer,
        Self::Replace
    ];

    /// Index of this policy in the [`FileConflictPolicy::ALL`] array.
    #[inline]
    pub const fn index(self) -> u32 {
        match self {
            Self::Skip     => 0,
            Self::UseNewer => 1,
            Self::Replace  => 2
        }
    }

    /// Get policy by its index in the [`FileConflictPolicy::ALL`] array.
    /// Unknown indexes are mapped to the default policy.
    #[inline]
    pub const fn from_index(index: u32) -> Self {
        match index {
            1 => Self::UseNewer,
            2 => Self::Replace,
            _ => Self::Skip
        }
    }
}

/// Progress of the directory move/copy operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveProgress {
    /// Path of the file being processed, relative to the source directory.
    pub current_file: PathBuf,

    /// Number of bytes processed so far.
    pub done_bytes: u64,

    /// Total number of bytes to process.
    pub total_bytes: u64
}

impl MoveProgress {
    /// Fraction of the processed bytes in range from 0.0 to 1.0.
    #[inline]
    pub fn fraction(&self) -> f64 {
        if self.total_bytes == 0 {
            1.0
        } else {
            self.done_bytes as f64 / self.total_bytes as f64
        }
    }
}

fn collect_entries(
    root: &Path,
    dir: &Path,
    dirs: &mut Vec<PathBuf>,
    files: &mut Vec<PathBuf>,
    links: &mut Vec<PathBuf>
) -> anyhow::Result<()> {
    for entry in fs::read_dir(dir)
        .with_context(|| format!("failed to read directory {}", dir.display()))?
    {
        let entry = entry
            .with_context(|| format!("failed to read directory {} entry", dir.display()))?;

        let path = entry.path();

        let metadata = fs::symlink_metadata(&path)
            .with_context(|| format!("failed to read file metadata {}", path.display()))?;

        let file_type = metadata.file_type();

        let relative = path.strip_prefix(root)
            .with_context(|| {
                format!(
                    "file {} is not inside of the source directory {}",
                    path.display(),
                    root.display()
                )
            })?
            .to_path_buf();

        if file_type.is_symlink() {
            links.push(relative);
        } else if file_type.is_dir() {
            dirs.push(relative);

            collect_entries(root, &path, dirs, files, links)?;
        } else if file_type.is_file() {
            files.push(relative);
        } else {
            tracing::warn!(
                ?path,
                "skipping unsupported file type while moving game files"
            );
        }
    }

    Ok(())
}

/// Check if the destination path should be replaced by the source one.
fn should_replace(
    source: &Path,
    destination: &Path,
    policy: FileConflictPolicy
) -> anyhow::Result<bool> {
    let destination_metadata = match fs::symlink_metadata(destination) {
        Ok(metadata) => metadata,

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(true);
        }

        Err(err) => {
            return Err(err).with_context(|| {
                format!("failed to read file metadata {}", destination.display())
            });
        }
    };

    match policy {
        FileConflictPolicy::Skip => Ok(false),
        FileConflictPolicy::Replace => Ok(true),

        FileConflictPolicy::UseNewer => {
            let Ok(source_time) = fs::symlink_metadata(source)
                .and_then(|metadata| metadata.modified())
            else {
                return Ok(true);
            };

            let Ok(destination_time) = destination_metadata.modified() else {
                return Ok(true);
            };

            Ok(source_time > destination_time)
        }
    }
}

/// Copy a single file, reporting amount of copied bytes to the given callback.
fn copy_file(
    source: &Path,
    destination: &Path,
    mut on_copy: impl FnMut(u64)
) -> anyhow::Result<()> {
    let mut reader = fs::File::open(source)
        .with_context(|| format!("failed to open file {}", source.display()))?;

    let mut writer = fs::File::create(destination)
        .with_context(|| format!("failed to create file {}", destination.display()))?;

    let mut buffer = vec![0; COPY_BUFFER_SIZE];

    loop {
        let read = reader.read(&mut buffer)
            .with_context(|| format!("failed to read file {}", source.display()))?;

        if read == 0 {
            break;
        }

        writer.write_all(&buffer[..read])
            .with_context(|| format!("failed to write file {}", destination.display()))?;

        on_copy(read as u64);
    }

    writer.flush()
        .with_context(|| format!("failed to write file {}", destination.display()))?;

    // Preserve original file permissions; game data directories may contain
    // executable files.
    let permissions = fs::metadata(source)
        .with_context(|| format!("failed to read file metadata {}", source.display()))?
        .permissions();

    fs::set_permissions(destination, permissions)
        .with_context(|| format!("failed to set file permissions {}", destination.display()))?;

    Ok(())
}

/// Move (or copy, if `options.keep_source` is set) contents of the `source`
/// directory into the `destination` directory.
///
/// Files are moved with `rename` when possible, which is instantaneous on the
/// same filesystem; otherwise they're copied and the source files are deleted.
/// The given callback is called after each processed file or copied chunk to
/// report the current progress.
pub fn move_dir(
    source: &Path,
    destination: &Path,
    options: MoveOptions,
    mut on_progress: impl FnMut(MoveProgress)
) -> anyhow::Result<()> {
    let source = source.canonicalize()
        .with_context(|| format!("failed to resolve directory {}", source.display()))?;

    if !source.is_dir() {
        anyhow::bail!(
            "source path {} is not a directory",
            source.display()
        );
    }

    if !destination.exists() {
        fs::create_dir_all(destination)
            .with_context(|| format!("failed to create directory {}", destination.display()))?;
    }

    let destination = destination.canonicalize()
        .with_context(|| format!("failed to resolve directory {}", destination.display()))?;

    if source == destination {
        anyhow::bail!(
            "source and destination directories are the same: {}",
            source.display()
        );
    }

    if destination.starts_with(&source) {
        anyhow::bail!(
            "destination directory {} is inside of the source directory {}",
            destination.display(),
            source.display()
        );
    }

    if source.starts_with(&destination) {
        anyhow::bail!(
            "source directory {} is inside of the destination directory {}",
            source.display(),
            destination.display()
        );
    }

    // If we're moving the directory into an empty destination, then try to
    // rename the entire directory tree. This is instantaneous when the source
    // and destination are on the same filesystem.
    if !options.keep_source
        && fs::read_dir(&destination)
            .with_context(|| {
                format!("failed to read directory {}", destination.display())
            })?
            .next()
            .is_none()
        && fs::rename(&source, &destination).is_ok()
    {
        return Ok(());
    }

    let mut dirs = Vec::new();
    let mut files = Vec::new();
    let mut links = Vec::new();

    collect_entries(&source, &source, &mut dirs, &mut files, &mut links)?;

    let mut total_bytes = 0;

    for relative in &files {
        let path = source.join(relative);

        total_bytes += fs::symlink_metadata(&path)
            .with_context(|| format!("failed to read file metadata {}", path.display()))?
            .len();
    }

    for relative in &dirs {
        fs::create_dir_all(destination.join(relative))
            .with_context(|| {
                format!(
                    "failed to create directory {}",
                    destination.join(relative).display()
                )
            })?;
    }

    let mut done_bytes = 0;

    for relative in &files {
        let source_path = source.join(relative);
        let destination_path = destination.join(relative);

        let size = fs::symlink_metadata(&source_path)
            .with_context(|| {
                format!("failed to read file metadata {}", source_path.display())
            })?
            .len();

        let replace = should_replace(
            &source_path,
            &destination_path,
            options.conflict
        )?;

        // Moving files on the same filesystem can be done with a single rename
        // call. If it fails (e.g. the source and destination are on different
        // filesystems), then fall back to copying the file.
        let renamed = replace
            && !options.keep_source
            && fs::rename(&source_path, &destination_path).is_ok();

        if replace && !renamed {
            copy_file(&source_path, &destination_path, |copied| {
                done_bytes += copied;

                on_progress(MoveProgress {
                    current_file: relative.clone(),
                    done_bytes,
                    total_bytes
                });
            })?;
        }

        if renamed || !replace {
            done_bytes += size;

            on_progress(MoveProgress {
                current_file: relative.clone(),
                done_bytes,
                total_bytes
            });
        }

        // Only delete source files after they were fully processed.
        if !options.keep_source && !renamed {
            fs::remove_file(&source_path)
                .with_context(|| {
                    format!("failed to delete file {}", source_path.display())
                })?;
        }
    }

    for relative in &links {
        let source_path = source.join(relative);
        let destination_path = destination.join(relative);

        let target = fs::read_link(&source_path)
            .with_context(|| {
                format!("failed to read symlink {}", source_path.display())
            })?;

        let replace = should_replace(
            &source_path,
            &destination_path,
            options.conflict
        )?;

        let renamed = replace
            && !options.keep_source
            && fs::rename(&source_path, &destination_path).is_ok();

        if replace && !renamed {
            if fs::symlink_metadata(&destination_path).is_ok() {
                fs::remove_file(&destination_path)
                    .with_context(|| {
                        format!("failed to delete file {}", destination_path.display())
                    })?;
            }

            std::os::unix::fs::symlink(&target, &destination_path)
                .with_context(|| {
                    format!("failed to create symlink {}", destination_path.display())
                })?;
        }

        if !options.keep_source && !renamed {
            fs::remove_file(&source_path)
                .with_context(|| {
                    format!("failed to delete symlink {}", source_path.display())
                })?;
        }
    }

    if !options.keep_source {
        fs::remove_dir_all(&source)
            .with_context(|| {
                format!("failed to delete directory {}", source.display())
            })?;
    }

    Ok(())
}
