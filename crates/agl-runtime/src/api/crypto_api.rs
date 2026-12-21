// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-runtime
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

use std::str::FromStr;

use agl_core::crypto::block_cipher::{BlockCipherAlgorithm, encrypt, decrypt};

use super::bytes::Bytes;
use super::*;

pub struct CryptoApi {
    lua: Lua,

    crypto_encrypt: LuaFunction,
    crypto_decrypt: LuaFunction
}

impl CryptoApi {
    pub fn new(lua: Lua) -> Result<Self, LuaError> {
        Ok(Self {
            crypto_encrypt: lua.create_function(move |lua: &Lua, (algorithm, message, key, nonce): (LuaString, Bytes, Bytes, Option<Bytes>)| {
                let algorithm = BlockCipherAlgorithm::from_str(&algorithm.to_string_lossy())
                    .map_err(LuaError::external)?;

                let message = encrypt(algorithm, &message, &key, nonce.as_ref().map(|nonce| nonce.as_slice()))
                    .ok_or_else(|| LuaError::external("failed to encrypt message"))?;

                Bytes::new(message)
                    .into_lua(lua)
            })?,

            crypto_decrypt: lua.create_function(move |lua: &Lua, (algorithm, message, key, nonce): (LuaString, Bytes, Bytes, Option<Bytes>)| {
                let algorithm = BlockCipherAlgorithm::from_str(&algorithm.to_string_lossy())
                    .map_err(LuaError::external)?;

                let message = decrypt(algorithm, &message, &key, nonce.as_ref().map(|nonce| nonce.as_slice()))
                    .ok_or_else(|| LuaError::external("failed to encrypt message"))?;

                Bytes::new(message)
                    .into_lua(lua)
            })?,

            lua
        })
    }

    /// Create new lua table with API functions.
    pub fn create_env(&self) -> Result<LuaTable, LuaError> {
        let env = self.lua.create_table_with_capacity(0, 2)?;

        env.raw_set("encrypt", &self.crypto_encrypt)?;
        env.raw_set("decrypt", &self.crypto_decrypt)?;

        Ok(env)
    }
}
