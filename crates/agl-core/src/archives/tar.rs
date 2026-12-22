// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-core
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

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};

use ::tar::Archive as TarArchive;

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TarCompression {
    None,
    Gzip,
    Bzip2,
    Lz4,
    Deflate,
    Zlib,
    Zstd,
    External
}

fn detect_compression(path: &Path) -> TarCompression {
    let name = path.to_string_lossy();

    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        return TarCompression::Gzip;
    }

    if name.ends_with(".tar.bz")
        || name.ends_with(".tar.bz2")
        || name.ends_with(".tbz")
        || name.ends_with(".tbz2")
    {
        return TarCompression::Bzip2;
    }

    if name.ends_with(".tar.lz4") || name.ends_with(".tlz4") {
        return TarCompression::Lz4;
    }

    if name.ends_with(".tar.deflate") || name.ends_with(".tdeflate") {
        return TarCompression::Deflate;
    }

    if name.ends_with(".tar.zlib") || name.ends_with(".tzlib") {
        return TarCompression::Zlib;
    }

    if name.ends_with(".tar.zst")
        || name.ends_with(".tar.zstd")
        || name.ends_with(".tzst")
        || name.ends_with(".tzstd")
    {
        return TarCompression::Zstd;
    }

    if name.ends_with(".tar") {
        return TarCompression::None;
    }

    // Unsupported compression methods are delegated to the external tar
    // binary.
    TarCompression::External
}

fn open_native_reader(
    path: &Path,
    compression: TarCompression
) -> Result<Box<dyn Read>, ArchiveError> {
    let file = File::open(path)?;

    let reader: Box<dyn Read> = match compression {
        TarCompression::Gzip => Box::new(
            flate2::read::MultiGzDecoder::new(file)
        ),

        TarCompression::Bzip2 => Box::new(
            bzip2::read::MultiBzDecoder::new(file)
        ),

        TarCompression::Lz4 => Box::new(
            lz4_flex::frame::FrameDecoder::new(file)
        ),

        TarCompression::Deflate => Box::new(
            flate2::read::DeflateDecoder::new(file)
        ),

        TarCompression::Zlib => Box::new(
            flate2::read::ZlibDecoder::new(file)
        ),

        TarCompression::Zstd => Box::new(
            zstd::Decoder::new(file)?
        ),

        TarCompression::None | TarCompression::External => Box::new(
            BufReader::new(file)
        )
    };

    Ok(reader)
}

fn get_entries_native(
    path: &Path,
    compression: TarCompression
) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let mut archive = TarArchive::new(open_native_reader(path, compression)?);
    let mut entries = Vec::new();

    for entry in archive.entries()? {
        let entry = entry?;

        entries.push(ArchiveEntry {
            path: entry.path()?.into_owned(),
            size: entry.size()
        });
    }

    Ok(entries)
}

fn extract_native(
    archive: &Path,
    folder: &Path,
    compression: TarCompression,
    mut progress: impl FnMut(u64, u64, u64) + Send + 'static
) -> Result<ArchiveExtractor, ArchiveError> {
    // Create output directory because tar doesn't do it automatically.
    if !folder.is_dir() {
        std::fs::create_dir_all(folder)?;
    }

    let total = get_entries_native(archive, compression)?
        .into_iter()
        .map(|entry| entry.size)
        .sum::<u64>();

    let current = Arc::new(AtomicU64::new(0));

    let worker = {
        let archive = archive.to_path_buf();
        let folder = folder.to_path_buf();
        let current = current.clone();

        std::thread::spawn(move || -> Result<(), ArchiveError> {
            let mut archive = TarArchive::new(
                open_native_reader(&archive, compression)?
            );

            for entry in archive.entries()? {
                let mut entry = entry?;
                let size = entry.size();

                if !entry.unpack_in(&folder)? {
                    return Err(ArchiveError::ExtractionError(
                        "entry path is outside of the destination directory"
                    ));
                }

                let prev = current.fetch_add(size, Ordering::Relaxed);

                progress(prev + size, total, size);
            }

            Ok(())
        })
    };

    Ok(ArchiveExtractor {
        worker,
        current,
        total
    })
}

pub fn get_entries(
    path: impl AsRef<Path>
) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let path = path.as_ref();

    match detect_compression(path) {
        TarCompression::External => get_entries_external(path),
        compression => get_entries_native(path, compression)
    }
}

fn get_entries_external(
    path: &Path
) -> Result<Vec<ArchiveEntry>, ArchiveError> {
    let output = Command::new("tar")
        .arg("-tvf")
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()?;

    let output = String::from_utf8_lossy(&output.stdout);

    let entries = output
        .trim()
        .split('\n')
        .take_while(|line| !line.starts_with("---------"))
        .map(|line| {
            let line = line.split_once(" -> ")
                .map(|(path, _)| path)
                .unwrap_or(line);

            line.split(' ').filter_map(|word| {
                let word = word.trim();

                if word.is_empty() { None } else { Some(word) }
            })
        })
        .flat_map(|mut words| {
            words.next();

            let size = words.nth(1).map(|size| size.parse());
            let path = words.next_back().map(PathBuf::from);

            if let (Some(path), Some(Ok(size))) = (path, size) {
                Some(ArchiveEntry {
                    path,
                    size
                })
            } else {
                None
            }
        })
        .collect::<Vec<_>>();

    Ok(entries)
}

pub fn extract(
    archive: impl AsRef<Path>,
    folder: impl AsRef<Path>,
    progress: impl FnMut(u64, u64, u64) + Send + 'static
) -> Result<ArchiveExtractor, ArchiveError> {
    let archive = archive.as_ref();
    let folder = folder.as_ref();

    match detect_compression(archive) {
        TarCompression::External => extract_external(archive, folder, progress),
        compression => extract_native(archive, folder, compression, progress)
    }
}

fn extract_external(
    archive: &Path,
    folder: &Path,
    mut progress: impl FnMut(u64, u64, u64) + Send + 'static
) -> Result<ArchiveExtractor, ArchiveError> {
    // Create output directory because tar doesn't do it automatically.
    if !folder.is_dir() {
        std::fs::create_dir_all(folder)?;
    }

    let files = get_entries_external(archive)?
        .into_iter()
        .map(|entry| (entry.path.to_string_lossy().to_string(), entry.size))
        .collect::<HashMap<String, u64>>();

    let child = Command::new("tar")
        .stdout(Stdio::piped())
        .arg("-xhvf")
        .arg(archive)
        .arg("-C")
        .arg(folder)
        .spawn()?;

    let current = Arc::new(AtomicU64::new(0));
    let total = files.values().sum::<u64>();

    let worker = {
        let current = current.clone();

        std::thread::spawn(move || -> Result<(), ArchiveError> {
            if let Some(stdout) = child.stdout {
                let stdout = BufReader::new(stdout);

                for line in stdout.lines() {
                    let Ok(line) = line else {
                        // TODO: throw the error to the context.
                        break;
                    };

                    // If we have this file listed in the entries
                    // sum its size with the current counter.
                    if let Some(size) = files.get(&line).copied() {
                        let prev = current.fetch_add(size, Ordering::Relaxed);

                        progress(prev + size, total, size);
                    }
                }
            }

            Ok(())
        })
    };

    Ok(ArchiveExtractor {
        worker,
        current,
        total
    })
}
