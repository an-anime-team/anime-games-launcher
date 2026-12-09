// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-games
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
use std::sync::LazyLock;
use std::process::{Command, Stdio};
use std::path::PathBuf;

pub static BWRAP_BINARY: LazyLock<Option<&'static str>> = LazyLock::new(|| {
    Command::new("bwrap")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok()
        .then_some("bwrap")
});

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct SandboxOptions {
    /// List of filesystem mounts within the sandbox.
    pub mounts: Vec<SandboxMountOption>,

    /// Table of environment variables values available inside of the sandbox.
    /// If value starts with `$`, then host system variable is read.
    ///
    /// Example: `HOME=$HOME` will read host system `HOME` variable.
    pub env: HashMap<String, String>
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SandboxMountOption {
    /// Bind mount a host file or directory into the sandbox.
    Bind {
        /// Original file or directory path.
        host_path: PathBuf,

        /// Path within the sandbox.
        sandbox_path: PathBuf,

        /// Make file or directory read-only.
        read_only: bool
    },

    /// Mount a new empty temporary filesystem, hiding the original content of
    /// the mount point.
    Tmpfs {
        /// Path within the sandbox to mount the filesystem on. This path must
        /// exist.
        sandbox_path: PathBuf
    }
}

/// Wrap existing command with sandbox options. Return `Ok` if command was
/// wrapped, or `Err` if no sandbox utility available.
#[allow(clippy::result_large_err)]
pub fn wrap<'a>(
    command: &'a Command,
    options: &SandboxOptions
) -> Result<Command, &'a Command> {
    let Some(bwrap) = &*BWRAP_BINARY else {
        return Err(command);
    };

    // Build bwrap command.
    let mut sb_command = Command::new(bwrap);

    // Isolate the process ID namespace, so the game can only see and signal
    // its own processes. bwrap runs a trivial PID 1 process which reaps the
    // sandbox's orphans.
    sb_command.arg("--unshare-pid");

    // Isolate System V IPC objects and POSIX message queues from the host.
    sb_command.arg("--unshare-ipc");

    // Isolate the UTS namespace, so the game can't change the hostname seen
    // by the rest of the system.
    sb_command.arg("--unshare-uts");

    // Detach from the controlling terminal, so the game can't inject input
    // into the terminal the launcher was started from (TIOCSTI).
    sb_command.arg("--new-session");

    // Terminate bubblewrap (game) process when launcher closes.
    sb_command.arg("--die-with-parent");

    // Make the whole host filesystem available, but read-only. bwrap 0.12+
    // makes this bind recursive, so nested mounts are read-only as well.
    sb_command.args(["--ro-bind", "/", "/"]);

    // New device filesystem with writable /dev/shm and /dev/pts, plus access
    // to the devices games usually need.
    sb_command.args(["--dev", "/dev"]);

    for path in [
        "/dev/dri",
        "/dev/input",
        "/dev/snd",
        "/dev/random",
        "/dev/urandom",
        "/dev/ntsync",

        // Proprietary NVIDIA driver character devices.
        "/dev/nvidiactl",
        "/dev/nvidia-uvm",
        "/dev/nvidia-uvm-tools",
        "/dev/nvidia-modeset",
        "/dev/nvidia-caps",
        "/dev/nvidia0", "/dev/nvidia1", "/dev/nvidia2",
        "/dev/nvidia3", "/dev/nvidia4", "/dev/nvidia5",
        "/dev/nvidia6", "/dev/nvidia7", "/dev/nvidia8",
        "/dev/nvidia9"
    ] {
        sb_command.args(["--dev-bind-try", path, path]);
    }

    sb_command.args(["--proc", "/proc"]);

    // System temporary directory is the second and last writable location.
    if matches!(std::fs::exists("/tmp"), Ok(true)) {
        sb_command.args(["--bind", "/tmp", "/tmp"]);
    }

    // Add mount options.
    for mount in &options.mounts {
        match mount {
            SandboxMountOption::Bind {
                host_path,
                sandbox_path,
                read_only
            } => {
                if !matches!(std::fs::exists(host_path), Ok(true)) {
                    continue;
                }

                if *read_only {
                    sb_command.arg("--ro-bind");
                } else {
                    sb_command.arg("--bind");
                }

                sb_command.arg(host_path);
                sb_command.arg(sandbox_path);
            }

            SandboxMountOption::Tmpfs { sandbox_path } => {
                // bwrap is not able to create new mount points in the
                // read-only filesystem, so only existing paths can be masked.
                if matches!(std::fs::exists(sandbox_path), Ok(true)) {
                    sb_command.arg("--tmpfs");
                    sb_command.arg(sandbox_path);
                }
            }
        }
    }

    // Copy original command options.
    if let Some(cwd) = command.get_current_dir() {
        sb_command.current_dir(cwd);
    }

    sb_command.arg(command.get_program());
    sb_command.args(command.get_args());

    for (k, v) in command.get_envs()
        .flat_map(|(k, v)| v.map(|v| (k, v)))
    {
        sb_command.env(k, v);
    }

    // Overwrite environment variables from sandbox options.
    for (k, v) in &options.env {
        if let Some(v) = v.strip_prefix('$') {
            if let Ok(v) = std::env::var(v) {
                sb_command.env(k, v);
            }
        } else {
            sb_command.env(k, v);
        }
    }

    Ok(sb_command)
}
