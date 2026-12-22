// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-core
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

mod algorithm;
mod hasher;

#[cfg(test)]
mod tests;

pub use algorithm::HashAlgorithm;
pub use hasher::Hasher;

/// Calculate Hash-based Message Authentication Code (HMAC).
pub fn hmac(
    algorithm: impl Into<HashAlgorithm>,
    key: &[u8],
    message: &[u8]
) -> Option<Box<[u8]>> {
    let algorithm: HashAlgorithm = algorithm.into();
    let block_size = algorithm.block_size();

    let mut key = if key.len() > block_size {
        Hasher::new(algorithm)
            .hash(key).ok()?
            .into_vec()
    } else {
        key.to_vec()
    };

    key.resize(block_size, 0);

    let mut inner = Vec::with_capacity(block_size + message.len());

    inner.extend(key.iter().map(|byte| byte ^ 0x36));
    inner.extend_from_slice(message);

    let inner_hash = Hasher::new(algorithm)
        .hash(inner).ok()?;

    let mut outer = Vec::with_capacity(block_size + inner_hash.len());

    outer.extend(key.iter().map(|byte| byte ^ 0x5c));
    outer.extend_from_slice(&inner_hash);

    Hasher::new(algorithm)
        .hash(outer).ok()
}

/// Derive key material using HKDF (RFC 5869).
///
/// This function should be used to create crypto algorithms keys of desired
/// length from high entropy variable length inputs.
///
/// - `salt`: optional non-secret salt. If `None`, defaults to a zeroed salt of
///   the digest length as specified by RFC 5869.
/// - `ikm`: input keying material, for example an ECDH shared secret.
/// - `info`: application/context-specific info mixed into the expanded key;
///   may be empty.
/// - `output_len`: desired length of the derived key in bytes. Must not exceed
///   `255 * digest_len`; zero returns an empty buffer.
///
/// Returns `None` if the request exceeds the maximum HKDF output length or if
/// the underlying HMAC calculation fails.
pub fn hkdf(
    algorithm: impl Into<HashAlgorithm>,
    salt: Option<&[u8]>,
    ikm: &[u8],
    info: &[u8],
    output_len: usize
) -> Option<Box<[u8]>> {
    let algorithm: HashAlgorithm = algorithm.into();

    let prk = hmac(algorithm, salt.unwrap_or(&[]), ikm)?;

    let hash_len = prk.len();
    let blocks = output_len.div_ceil(hash_len);

    if blocks > 255 {
        return None;
    }

    let mut output = Vec::with_capacity(output_len);
    let mut block = Vec::new();

    for counter in 1..=blocks {
        let mut message = Vec::with_capacity(block.len() + info.len() + 1);

        message.extend_from_slice(&block);
        message.extend_from_slice(info);

        message.push(counter as u8);

        block = hmac(algorithm, &prk, &message)?.into_vec();

        let take = (output_len - output.len()).min(block.len());

        output.extend_from_slice(&block[..take]);
    }

    Some(output.into_boxed_slice())
}
