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

use std::str::FromStr;

/// | Family | Key | Mode    | Name              |
/// | ------ | --- | ------- | ----------------- |
/// | AES    | 128 | GCM     | `aes-128/gcm`     |
/// | AES    | 192 | GCM     | `aes-192/gcm`     |
/// | AES    | 256 | GCM     | `aes-256/gcm`     |
/// | AES    | 128 | SIV     | `aes-128/siv`     |
/// | AES    | 256 | SIV     | `aes-256/siv`     |
/// | AES    | 128 | GCM-SIV | `aes-128/gcm-siv` |
/// | AES    | 192 | GCM-SIV | `aes-192/gcm-siv` |
/// | AES    | 256 | GCM-SIV | `aes-256/gcm-siv` |
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockCipherAlgorithm {
    #[cfg(feature = "crypto-aes-gcm")]
    Aes128Gcm,

    #[cfg(feature = "crypto-aes-gcm")]
    Aes192Gcm,

    #[cfg(feature = "crypto-aes-gcm")]
    Aes256Gcm,

    #[cfg(feature = "crypto-aes-siv")]
    Aes128Siv,

    #[cfg(feature = "crypto-aes-siv")]
    Aes256Siv,

    #[cfg(feature = "crypto-aes-gcm-siv")]
    Aes128GcmSiv,

    #[cfg(feature = "crypto-aes-gcm-siv")]
    Aes192GcmSiv,

    #[cfg(feature = "crypto-aes-gcm-siv")]
    Aes256GcmSiv
}

impl BlockCipherAlgorithm {
    pub const fn name(&self) -> &'static str {
        match self {
            #[cfg(feature = "crypto-aes-gcm")]
            Self::Aes128Gcm => "aes-128/gcm",

            #[cfg(feature = "crypto-aes-gcm")]
            Self::Aes192Gcm => "aes-192/gcm",

            #[cfg(feature = "crypto-aes-gcm")]
            Self::Aes256Gcm => "aes-256/gcm",

            #[cfg(feature = "crypto-aes-siv")]
            Self::Aes128Siv => "aes-128/siv",

            #[cfg(feature = "crypto-aes-siv")]
            Self::Aes256Siv => "aes-256/siv",

            #[cfg(feature = "crypto-aes-gcm-siv")]
            Self::Aes128GcmSiv => "aes-128/gcm-siv",

            #[cfg(feature = "crypto-aes-gcm-siv")]
            Self::Aes192GcmSiv => "aes-192/gcm-siv",

            #[cfg(feature = "crypto-aes-gcm-siv")]
            Self::Aes256GcmSiv => "aes-256/gcm-siv"
        }
    }
}

impl FromStr for BlockCipherAlgorithm {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            #[cfg(feature = "crypto-aes-gcm")]
            "aes-128/gcm" => Ok(Self::Aes128Gcm),

            #[cfg(feature = "crypto-aes-gcm")]
            "aes-192/gcm" => Ok(Self::Aes192Gcm),

            #[cfg(feature = "crypto-aes-gcm")]
            "aes-256/gcm" => Ok(Self::Aes256Gcm),

            #[cfg(feature = "crypto-aes-siv")]
            "aes-128/siv" => Ok(Self::Aes128Siv),

            #[cfg(feature = "crypto-aes-siv")]
            "aes-256/siv" => Ok(Self::Aes256Siv),

            #[cfg(feature = "crypto-aes-gcm-siv")]
            "aes-128/gcm-siv" => Ok(Self::Aes128GcmSiv),

            #[cfg(feature = "crypto-aes-gcm-siv")]
            "aes-192/gcm-siv" => Ok(Self::Aes192GcmSiv),

            #[cfg(feature = "crypto-aes-gcm-siv")]
            "aes-256/gcm-siv" => Ok(Self::Aes256GcmSiv),

            _ => Err(format!("unsupported block cipher algorithm: {s}"))
        }
    }
}

impl std::fmt::Display for BlockCipherAlgorithm {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl AsRef<BlockCipherAlgorithm> for BlockCipherAlgorithm {
    #[inline(always)]
    fn as_ref(&self) -> &BlockCipherAlgorithm {
        self
    }
}
