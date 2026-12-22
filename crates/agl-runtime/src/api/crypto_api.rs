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
use agl_core::crypto::sign::{SignAlgorithm, SignPrivateKey, SignPublicKey};

use super::bytes::Bytes;
use super::*;

pub struct CryptoApi {
    lua: Lua,

    crypto_encrypt: LuaFunction,
    crypto_decrypt: LuaFunction,
    crypto_private_key: LuaFunction,
    crypto_public_key: LuaFunction,
    crypto_shared_secret: LuaFunction,
    crypto_sign: LuaFunction,
    crypto_verify: LuaFunction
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

            crypto_private_key: lua.create_function(move |lua: &Lua, algorithm: LuaString| {
                let algorithm = SignAlgorithm::from_str(&algorithm.to_string_lossy())
                    .map_err(LuaError::external)?;

                let private_key = SignPrivateKey::rand(
                    algorithm,
                    &mut rand::rng()
                );

                let private_key = private_key.to_bytes()
                    .ok_or_else(|| LuaError::external("failed to serialize private key"))?;

                Bytes::new(private_key)
                    .into_lua(lua)
            })?,

            crypto_public_key: lua.create_function(move |lua: &Lua, (private_key, algorithm): (Bytes, Option<LuaString>)| {
                let algorithm = algorithm.map(|algorithm| {
                    SignAlgorithm::from_str(&algorithm.to_string_lossy())
                        .map_err(LuaError::external)
                }).transpose()?;

                let private_key = SignPrivateKey::from_bytes(
                    algorithm,
                    &private_key
                ).ok_or_else(|| {
                    LuaError::external("failed to deserialize private key")
                })?;

                let public_key = private_key.public_key()
                    .to_bytes()
                    .ok_or_else(|| LuaError::external("failed to serialize public key"))?;

                Bytes::new(public_key)
                    .into_lua(lua)
            })?,

            crypto_shared_secret: lua.create_function(move |lua: &Lua, (private_key, public_key, algorithm): (Bytes, Bytes, Option<LuaString>)| {
                let algorithm = algorithm.map(|algorithm| {
                    SignAlgorithm::from_str(&algorithm.to_string_lossy())
                        .map_err(LuaError::external)
                }).transpose()?;

                let private_key = SignPrivateKey::from_bytes(
                    algorithm,
                    &private_key
                ).ok_or_else(|| {
                    LuaError::external("failed to deserialize private key")
                })?;

                let public_key = SignPublicKey::from_bytes(
                    algorithm,
                    &public_key
                ).ok_or_else(|| {
                    LuaError::external("failed to deserialize private key")
                })?;

                match private_key.shared_secret(&public_key) {
                    Some(shared_secret) => Bytes::new(shared_secret)
                        .into_lua(lua),

                    None => Ok(LuaValue::Nil)
                }
            })?,

            crypto_sign: lua.create_function(move |lua: &Lua, (private_key, message, algorithm): (Bytes, Bytes, Option<LuaString>)| {
                let algorithm = algorithm.map(|algorithm| {
                    SignAlgorithm::from_str(&algorithm.to_string_lossy())
                        .map_err(LuaError::external)
                }).transpose()?;

                let private_key = SignPrivateKey::from_bytes(algorithm, &private_key)
                    .ok_or_else(|| LuaError::external("invalid private key bytes"))?;

                let sign = private_key.sign(&message)
                    .ok_or_else(|| LuaError::external("failed to sign message"))?;

                Bytes::new(sign)
                    .into_lua(lua)
            })?,

            crypto_verify: lua.create_function(move |_lua: &Lua, (public_key, message, sign, algorithm): (Bytes, Bytes, Bytes, Option<LuaString>)| {
                let algorithm = algorithm.map(|algorithm| {
                    SignAlgorithm::from_str(&algorithm.to_string_lossy())
                        .map_err(LuaError::external)
                }).transpose()?;

                let public_key = SignPublicKey::from_bytes(algorithm, &public_key)
                    .ok_or_else(|| LuaError::external("invalid public key bytes"))?;

                Ok(public_key.verify(&message, &sign))
            })?,

            lua
        })
    }

    /// Create new lua table with API functions.
    pub fn create_env(&self) -> Result<LuaTable, LuaError> {
        let env = self.lua.create_table_with_capacity(0, 7)?;

        env.raw_set("encrypt", &self.crypto_encrypt)?;
        env.raw_set("decrypt", &self.crypto_decrypt)?;
        env.raw_set("private_key", &self.crypto_private_key)?;
        env.raw_set("public_key", &self.crypto_public_key)?;
        env.raw_set("shared_secret", &self.crypto_shared_secret)?;
        env.raw_set("sign", &self.crypto_sign)?;
        env.raw_set("verify", &self.crypto_verify)?;

        Ok(env)
    }
}
