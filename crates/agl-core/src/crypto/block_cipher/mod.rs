// SPDX-License-Identifier: GPL-3.0-or-later
//
// agl-core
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

mod algorithm;

use super::get_fixed;

pub use algorithm::BlockCipherAlgorithm;

pub fn encrypt(
    algorithm: BlockCipherAlgorithm,
    data: &[u8],
    key: &[u8],
    nonce: Option<&[u8]>
) -> Option<Box<[u8]>> {
    match algorithm {
        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes128Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce};
            use aes_gcm::aead::Aead;

            let key = Key::<aes_gcm::Aes128Gcm>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm::Aes128Gcm::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes192Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce, AesGcm};
            use aes_gcm::aead::Aead;
            use aes_gcm::aes::Aes192;
            use aes_gcm::aes::cipher::consts::U12;

            let key = Key::<AesGcm<Aes192, U12>>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            AesGcm::<Aes192, U12>::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes256Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce};
            use aes_gcm::aead::Aead;

            let key = Key::<aes_gcm::Aes256Gcm>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm::Aes256Gcm::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes128Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::aead::Aead;

            let key = Key::<aes_siv::Aes128SivAead>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_siv::Aes128SivAead::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes192Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::siv::CmacSiv;

            let key = Key::<CmacSiv<aes::Aes192>>::from(get_fixed(key));

            let nonce: Nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            let mut cipher = CmacSiv::<aes::Aes192>::new(&key);

            cipher.encrypt([&[][..], nonce.as_slice()], data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes256Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::aead::Aead;

            let key = Key::<aes_siv::Aes256SivAead>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_siv::Aes256SivAead::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes128GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce};
            use aes_gcm_siv::aead::Aead;

            let key = Key::<aes_gcm_siv::Aes128GcmSiv>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm_siv::Aes128GcmSiv::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes192GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce, AesGcmSiv};
            use aes_gcm_siv::aead::Aead;
            use aes_gcm_siv::aes::Aes192;

            let key = Key::<AesGcmSiv<Aes192>>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            AesGcmSiv::<Aes192>::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes256GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce};
            use aes_gcm_siv::aead::Aead;

            let key = Key::<aes_gcm_siv::Aes256GcmSiv>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm_siv::Aes256GcmSiv::new(&key)
                .encrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes128Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeEncrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<16>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            Some(
                cbc::Encryptor::<aes::Aes128>::new(&key.into(), &iv.into())
                    .encrypt_padded_vec::<Pkcs7>(data)
                    .into_boxed_slice()
            )
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes192Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeEncrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<24>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            Some(
                cbc::Encryptor::<aes::Aes192>::new(&key.into(), &iv.into())
                    .encrypt_padded_vec::<Pkcs7>(data)
                    .into_boxed_slice()
            )
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes256Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeEncrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<32>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            Some(
                cbc::Encryptor::<aes::Aes256>::new(&key.into(), &iv.into())
                    .encrypt_padded_vec::<Pkcs7>(data)
                    .into_boxed_slice()
            )
        }

        #[cfg(feature = "crypto-aes-ctr")]
        BlockCipherAlgorithm::Aes128Ctr => {
            use ctr::cipher::{KeyIvInit, StreamCipher};

            let key = get_fixed::<16>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            let mut data = data.to_vec();

            ctr::Ctr128BE::<aes::Aes128>::new(&key.into(), &iv.into())
                .apply_keystream(&mut data);

            Some(data.into_boxed_slice())
        }

        #[cfg(feature = "crypto-aes-ctr")]
        BlockCipherAlgorithm::Aes192Ctr => {
            use ctr::cipher::{KeyIvInit, StreamCipher};

            let key = get_fixed::<24>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            let mut data = data.to_vec();

            ctr::Ctr128BE::<aes::Aes192>::new(&key.into(), &iv.into())
                    .apply_keystream(&mut data);

            Some(data.into_boxed_slice())
        }

        #[cfg(feature = "crypto-aes-ctr")]
        BlockCipherAlgorithm::Aes256Ctr => {
            use ctr::cipher::{KeyIvInit, StreamCipher};

            let key = get_fixed::<32>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            let mut data = data.to_vec();

            ctr::Ctr128BE::<aes::Aes256>::new(&key.into(), &iv.into())
                    .apply_keystream(&mut data);

            Some(data.into_boxed_slice())
        }
    }
}

pub fn decrypt(
    algorithm: BlockCipherAlgorithm,
    data: &[u8],
    key: &[u8],
    nonce: Option<&[u8]>
) -> Option<Box<[u8]>> {
    match algorithm {
        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes128Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce};
            use aes_gcm::aead::Aead;

            let key = Key::<aes_gcm::Aes128Gcm>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm::Aes128Gcm::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes192Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce, AesGcm};
            use aes_gcm::aead::Aead;
            use aes_gcm::aes::Aes192;
            use aes_gcm::aes::cipher::consts::U12;

            let key = Key::<AesGcm<Aes192, U12>>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            AesGcm::<Aes192, U12>::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm")]
        BlockCipherAlgorithm::Aes256Gcm => {
            use aes_gcm::{KeyInit, Key, Nonce};
            use aes_gcm::aead::Aead;

            let key = Key::<aes_gcm::Aes256Gcm>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm::Aes256Gcm::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes128Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::aead::Aead;

            let key = Key::<aes_siv::Aes128SivAead>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_siv::Aes128SivAead::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes192Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::siv::CmacSiv;

            let key = Key::<CmacSiv<aes::Aes192>>::from(get_fixed(key));

            let nonce: Nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            let mut cipher = CmacSiv::<aes::Aes192>::new(&key);

            cipher.decrypt([&[][..], nonce.as_slice()], data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-siv")]
        BlockCipherAlgorithm::Aes256Siv => {
            use aes_siv::{KeyInit, Key, Nonce};
            use aes_siv::aead::Aead;

            let key = Key::<aes_siv::Aes256SivAead>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_siv::Aes256SivAead::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes128GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce};
            use aes_gcm_siv::aead::Aead;

            let key = Key::<aes_gcm_siv::Aes128GcmSiv>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm_siv::Aes128GcmSiv::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes192GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce, AesGcmSiv};
            use aes_gcm_siv::aead::Aead;
            use aes_gcm_siv::aes::Aes192;

            let key = Key::<AesGcmSiv<Aes192>>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            AesGcmSiv::<Aes192>::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-gcm-siv")]
        BlockCipherAlgorithm::Aes256GcmSiv => {
            use aes_gcm_siv::{KeyInit, Key, Nonce};
            use aes_gcm_siv::aead::Aead;

            let key = Key::<aes_gcm_siv::Aes256GcmSiv>::from(get_fixed(key));

            let nonce = match nonce {
                Some(nonce) => Nonce::from(get_fixed(nonce)),
                None => Nonce::default()
            };

            aes_gcm_siv::Aes256GcmSiv::new(&key)
                .decrypt(&nonce, data).ok()
                .map(Box::from)
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes128Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeDecrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<16>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            cbc::Decryptor::<aes::Aes128>::new(&key.into(), &iv.into())
                .decrypt_padded_vec::<Pkcs7>(data).ok()
                .map(Vec::into_boxed_slice)
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes192Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeDecrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<24>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            cbc::Decryptor::<aes::Aes192>::new(&key.into(), &iv.into())
                .decrypt_padded_vec::<Pkcs7>(data).ok()
                .map(Vec::into_boxed_slice)
        }

        #[cfg(feature = "crypto-aes-cbc")]
        BlockCipherAlgorithm::Aes256Cbc => {
            use cbc::cipher::{KeyIvInit, BlockModeDecrypt};
            use cbc::cipher::block_padding::Pkcs7;

            let key = get_fixed::<32>(key);

            let iv = match nonce {
                Some(nonce) => get_fixed::<16>(nonce),
                None => [0; 16]
            };

            cbc::Decryptor::<aes::Aes256>::new(&key.into(), &iv.into())
                .decrypt_padded_vec::<Pkcs7>(data).ok()
                .map(Vec::into_boxed_slice)
        }

        #[cfg(feature = "crypto-aes-ctr")]
        BlockCipherAlgorithm::Aes128Ctr |
        BlockCipherAlgorithm::Aes192Ctr |
        BlockCipherAlgorithm::Aes256Ctr => encrypt(algorithm, data, key, nonce)
    }
}
