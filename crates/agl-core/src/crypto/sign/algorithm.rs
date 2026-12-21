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

/// | Algorithm | Name         |
/// | --------- | ------------ |
/// | RSA       | `rsa-<bits>` |
/// | P-256     | `p256`       |
/// | P-384     | `p384`       |
/// | K-256     | `k256`       |
/// | Ed25519   | `ed25519`    |
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignAlgorithm {
    #[cfg(feature = "crypto-rsa")]
    Rsa(usize),

    #[cfg(feature = "crypto-ec-p256")]
    P256,

    #[cfg(feature = "crypto-ec-p384")]
    P384,

    #[cfg(feature = "crypto-ec-k256")]
    K256,

    #[cfg(feature = "crypto-ec-ed25519")]
    Ed25519
}

impl SignAlgorithm {
    pub fn name(&self) -> String {
        self.to_string()
    }
}

impl FromStr for SignAlgorithm {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lowercase = s.to_ascii_lowercase();

        match lowercase.as_str() {
            #[cfg(feature = "crypto-rsa")]
            "rsa-1024" => Ok(Self::Rsa(1024)),

            #[cfg(feature = "crypto-rsa")]
            "rsa-2048" => Ok(Self::Rsa(2048)),

            #[cfg(feature = "crypto-rsa")]
            "rsa-3072" => Ok(Self::Rsa(3072)),

            #[cfg(feature = "crypto-rsa")]
            "rsa-4096" => Ok(Self::Rsa(4096)),

            #[cfg(feature = "crypto-rsa")]
            s if let Some(bits) = s.strip_prefix("rsa-") => {
                let bits = bits.parse::<usize>()
                    .map_err(|_| format!("invalid RSA key size: {s}"))?;

                if bits < 1024 {
                    return Err(format!("RSA key size must be at least 1024 bits: {s}"));
                }

                Ok(Self::Rsa(bits))
            }

            #[cfg(feature = "crypto-rsa")]
            "rsa-8192" => Ok(Self::Rsa(8192)),

            #[cfg(feature = "crypto-ec-p256")]
            "p256" | "secp256r1" | "prime256v1" => Ok(Self::P256),

            #[cfg(feature = "crypto-ec-p384")]
            "p384" | "secp384r1" => Ok(Self::P384),

            #[cfg(feature = "crypto-ec-k256")]
            "k256" | "secp256k1" => Ok(Self::K256),

            #[cfg(feature = "crypto-ec-ed25519")]
            "ed25519" => Ok(Self::Ed25519),

            _ => Err(format!("unsupported signature algorithm: {s}"))
        }
    }
}

impl std::fmt::Display for SignAlgorithm {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(key_size) => write!(f, "rsa-{key_size}"),

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256 => f.write_str("p256"),

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384 => f.write_str("p384"),

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256 => f.write_str("k256"),

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519 => f.write_str("ed25519")
        }
    }
}

impl AsRef<SignAlgorithm> for SignAlgorithm {
    #[inline(always)]
    fn as_ref(&self) -> &SignAlgorithm {
        self
    }
}
