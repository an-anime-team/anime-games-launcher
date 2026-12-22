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

use super::algorithm::SignAlgorithm;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignPrivateKey {
    #[cfg(feature = "crypto-rsa")]
    Rsa(Box<rsa::PrivateKey>),

    #[cfg(feature = "crypto-ec-p256")]
    P256(p256::SecretKey),

    #[cfg(feature = "crypto-ec-p384")]
    P384(p384::SecretKey),

    #[cfg(feature = "crypto-ec-k256")]
    K256(k256::SecretKey),

    #[cfg(feature = "crypto-ec-ed25519")]
    Ed25519(ed25519_dalek::SigningKey)
}

impl SignPrivateKey {
    pub fn rand<R: rand_core::CryptoRng>(
        algorithm: SignAlgorithm,
        rng: &mut R
    ) -> Self {
        match algorithm {
            #[cfg(feature = "crypto-rsa")]
            SignAlgorithm::Rsa(key_size) => {
                let key = rsa::PrivateKey::new(rng, key_size)
                    .expect("failed to generate RSA private key");

                Self::Rsa(Box::new(key))
            }

            #[cfg(feature = "crypto-ec-p256")]
            SignAlgorithm::P256 => {
                use p256::elliptic_curve::Generate;

                Self::P256(p256::SecretKey::generate_from_rng(rng))
            }

            #[cfg(feature = "crypto-ec-p384")]
            SignAlgorithm::P384 => {
                use p384::elliptic_curve::Generate;

                Self::P384(p384::SecretKey::generate_from_rng(rng))
            }

            #[cfg(feature = "crypto-ec-k256")]
            SignAlgorithm::K256 => {
                use k256::elliptic_curve::Generate;

                Self::K256(k256::SecretKey::generate_from_rng(rng))
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            SignAlgorithm::Ed25519 => {
                Self::Ed25519(ed25519_dalek::SigningKey::generate(rng))
            }
        }
    }

    pub fn public_key(&self) -> SignPublicKey {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(private_key) => SignPublicKey::Rsa(private_key.to_public_key()),

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256(private_key) => SignPublicKey::P256(private_key.public_key()),

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384(private_key) => SignPublicKey::P384(private_key.public_key()),

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256(private_key) => SignPublicKey::K256(private_key.public_key()),

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519(private_key) => {
                SignPublicKey::Ed25519(private_key.verifying_key())
            }
        }
    }

    pub fn to_bytes(&self) -> Option<Box<[u8]>> {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(key) => {
                use rsa::pkcs8::EncodePrivateKey;

                key.to_pkcs8_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256(key) => {
                use p256::pkcs8::EncodePrivateKey;

                key.to_pkcs8_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384(key) => {
                use p384::pkcs8::EncodePrivateKey;

                key.to_pkcs8_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256(key) => {
                use k256::pkcs8::EncodePrivateKey;

                key.to_pkcs8_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519(key) => {
                use ed25519_dalek::pkcs8::EncodePrivateKey;

                key.to_pkcs8_der().ok()
                    .map(|key| key.as_bytes().into())
            }
        }
    }

    /// Load private key from its bytes. If algorithm is not provided, it will
    /// be guessed.
    pub fn from_bytes(
        algorithm: Option<SignAlgorithm>,
        bytes: &[u8]
    ) -> Option<Self> {
        let algorithms = if let Some(algorithm) = algorithm {
            vec![algorithm]
        } else {
            vec![
                #[cfg(feature = "crypto-rsa")]
                SignAlgorithm::Rsa(4096),

                #[cfg(feature = "crypto-ec-p256")]
                SignAlgorithm::P256,

                #[cfg(feature = "crypto-ec-p384")]
                SignAlgorithm::P384,

                #[cfg(feature = "crypto-ec-k256")]
                SignAlgorithm::K256,

                #[cfg(feature = "crypto-ec-ed25519")]
                SignAlgorithm::Ed25519
            ]
        };

        for algorithm in algorithms {
            let private_key = match algorithm {
                #[cfg(feature = "crypto-rsa")]
                SignAlgorithm::Rsa(_) => {
                    use rsa::pkcs8::DecodePrivateKey;

                    rsa::PrivateKey::from_pkcs8_der(bytes).ok()
                        .map(|key| Self::Rsa(Box::new(key)))
                }

                #[cfg(feature = "crypto-ec-p256")]
                SignAlgorithm::P256 => {
                    use p256::pkcs8::DecodePrivateKey;

                    p256::SecretKey::from_pkcs8_der(bytes).ok()
                        .map(Self::P256)
                }

                #[cfg(feature = "crypto-ec-p384")]
                SignAlgorithm::P384 => {
                    use p384::pkcs8::DecodePrivateKey;

                    p384::SecretKey::from_pkcs8_der(bytes).ok()
                        .map(Self::P384)
                }

                #[cfg(feature = "crypto-ec-k256")]
                SignAlgorithm::K256 => {
                    use k256::pkcs8::DecodePrivateKey;

                    k256::SecretKey::from_pkcs8_der(bytes).ok()
                        .map(Self::K256)
                }

                #[cfg(feature = "crypto-ec-ed25519")]
                SignAlgorithm::Ed25519 => {
                    use ed25519_dalek::pkcs8::DecodePrivateKey;

                    ed25519_dalek::SigningKey::from_pkcs8_der(bytes).ok()
                        .map(Self::Ed25519)
                }
            };

            if let Some(private_key) = private_key {
                return Some(private_key);
            }
        }

        None
    }

    /// Sign provided message with underlying algorithm and private key.
    ///
    /// Returned sign *does not contain the message* - you will need to manage
    /// it yourself.
    ///
    /// RSA and ECDSA sign provided bytes directly without hashing, meaning
    /// prehashed input is assumed. Ed25519 uses its standard internal SHA-512
    /// hashing over the input message.
    pub fn sign(&self, message: &[u8]) -> Option<Box<[u8]>> {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(private_key) => {
                use rsa::Pkcs1v15Sign;

                private_key.sign(Pkcs1v15Sign::new_unprefixed(), message).ok()
                    .map(Box::from)
            }

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256(private_key) => {
                use p256::ecdsa::{Signature, SigningKey};
                use p256::ecdsa::signature::hazmat::PrehashSigner;

                let signing_key = SigningKey::from(private_key);

                signing_key.sign_prehash(message).ok()
                    .map(|signature: Signature| signature.to_bytes().as_slice().into())
            }

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384(private_key) => {
                use p384::ecdsa::{Signature, SigningKey};
                use p384::ecdsa::signature::hazmat::PrehashSigner;

                let signing_key = SigningKey::from(private_key);

                signing_key.sign_prehash(message).ok()
                    .map(|signature: Signature| signature.to_bytes().as_slice().into())
            }

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256(private_key) => {
                use k256::ecdsa::{Signature, SigningKey};
                use k256::ecdsa::signature::hazmat::PrehashSigner;

                let signing_key = SigningKey::from(private_key);

                signing_key.sign_prehash(message).ok()
                    .map(|signature: Signature| signature.to_bytes().as_slice().into())
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519(private_key) => {
                use ed25519_dalek::Signer;

                private_key.try_sign(message).ok()
                    .map(|signature| signature.to_bytes().as_slice().into())
            }
        }
    }

    /// Try to generate shared secret using current private key and provided
    /// public key. Elliptic curves are supported via ECDH; Ed25519 keys are
    /// converted to X25519 for the exchange. RSA keys are not supported.
    pub fn shared_secret(
        &self,
        public_key: &SignPublicKey
    ) -> Option<Box<[u8]>> {
        match (self, public_key) {
            #[cfg(feature = "crypto-ec-p256")]
            (Self::P256(private_key), SignPublicKey::P256(public_key)) => {
                let shared_secret = private_key.diffie_hellman(public_key)
                    .raw_secret_bytes()
                    .to_vec()
                    .into_boxed_slice();

                Some(shared_secret)
            }

            #[cfg(feature = "crypto-ec-p384")]
            (Self::P384(private_key), SignPublicKey::P384(public_key)) => {
                let shared_secret = private_key.diffie_hellman(public_key)
                    .raw_secret_bytes()
                    .to_vec()
                    .into_boxed_slice();

                Some(shared_secret)
            }

            #[cfg(feature = "crypto-ec-k256")]
            (Self::K256(private_key), SignPublicKey::K256(public_key)) => {
                let shared_secret = private_key.diffie_hellman(public_key)
                    .raw_secret_bytes()
                    .to_vec()
                    .into_boxed_slice();

                Some(shared_secret)
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            (Self::Ed25519(private_key), SignPublicKey::Ed25519(public_key)) => {
                let shared_secret = public_key.to_montgomery()
                    .mul_clamped(private_key.to_scalar_bytes())
                    .to_bytes()
                    .to_vec()
                    .into_boxed_slice();

                Some(shared_secret)
            }

            _ => None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignPublicKey {
    #[cfg(feature = "crypto-rsa")]
    Rsa(rsa::PublicKey),

    #[cfg(feature = "crypto-ec-p256")]
    P256(p256::PublicKey),

    #[cfg(feature = "crypto-ec-p384")]
    P384(p384::PublicKey),

    #[cfg(feature = "crypto-ec-k256")]
    K256(k256::PublicKey),

    #[cfg(feature = "crypto-ec-ed25519")]
    Ed25519(ed25519_dalek::VerifyingKey)
}

impl SignPublicKey {
    pub fn to_bytes(&self) -> Option<Box<[u8]>> {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(key) => {
                use rsa::pkcs8::EncodePublicKey;

                key.to_public_key_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256(key) => {
                use p256::pkcs8::EncodePublicKey;

                key.to_public_key_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384(key) => {
                use p384::pkcs8::EncodePublicKey;

                key.to_public_key_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256(key) => {
                use k256::pkcs8::EncodePublicKey;

                key.to_public_key_der().ok()
                    .map(|key| key.as_bytes().into())
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519(key) => {
                use ed25519_dalek::pkcs8::EncodePublicKey;

                key.to_public_key_der().ok()
                    .map(|key| key.as_bytes().into())
            }
        }
    }

    /// Load public key from its bytes. If algorithm is not provided, it will
    /// be guessed.
    pub fn from_bytes(
        algorithm: Option<SignAlgorithm>,
        bytes: &[u8]
    ) -> Option<Self> {
        let algorithms = if let Some(algorithm) = algorithm {
            vec![algorithm]
        } else {
            vec![
                #[cfg(feature = "crypto-rsa")]
                SignAlgorithm::Rsa(4096),

                #[cfg(feature = "crypto-ec-p256")]
                SignAlgorithm::P256,

                #[cfg(feature = "crypto-ec-p384")]
                SignAlgorithm::P384,

                #[cfg(feature = "crypto-ec-k256")]
                SignAlgorithm::K256,

                #[cfg(feature = "crypto-ec-ed25519")]
                SignAlgorithm::Ed25519
            ]
        };

        for algorithm in algorithms {
            let public_key = match algorithm {
                #[cfg(feature = "crypto-rsa")]
                SignAlgorithm::Rsa(_) => {
                    use rsa::pkcs8::DecodePublicKey;

                    rsa::PublicKey::from_public_key_der(bytes).ok()
                        .map(Self::Rsa)
                }

                #[cfg(feature = "crypto-ec-p256")]
                SignAlgorithm::P256 => {
                    use p256::pkcs8::DecodePublicKey;

                    p256::PublicKey::from_public_key_der(bytes).ok()
                        .map(Self::P256)
                }

                #[cfg(feature = "crypto-ec-p384")]
                SignAlgorithm::P384 => {
                    use p384::pkcs8::DecodePublicKey;

                    p384::PublicKey::from_public_key_der(bytes).ok()
                        .map(Self::P384)
                }

                #[cfg(feature = "crypto-ec-k256")]
                SignAlgorithm::K256 => {
                    use k256::pkcs8::DecodePublicKey;

                    k256::PublicKey::from_public_key_der(bytes).ok()
                        .map(Self::K256)
                }

                #[cfg(feature = "crypto-ec-ed25519")]
                SignAlgorithm::Ed25519 => {
                    use ed25519_dalek::pkcs8::DecodePublicKey;

                    ed25519_dalek::VerifyingKey::from_public_key_der(bytes).ok()
                        .map(Self::Ed25519)
                }
            };

            if let Some(public_key) = public_key {
                return Some(public_key);
            }
        }

        None
    }

    /// Verify signature against provided prehashed message.
    pub fn verify(&self, message: &[u8], sign: &[u8]) -> bool {
        match self {
            #[cfg(feature = "crypto-rsa")]
            Self::Rsa(public_key) => {
                use rsa::Pkcs1v15Sign;

                public_key.verify(
                    Pkcs1v15Sign::new_unprefixed(),
                    message,
                    sign
                ).is_ok()
            }

            #[cfg(feature = "crypto-ec-p256")]
            Self::P256(public_key) => {
                use p256::ecdsa::{Signature, VerifyingKey};
                use p256::ecdsa::signature::hazmat::PrehashVerifier;

                let Ok(signature) = Signature::from_slice(sign) else {
                    return false;
                };

                VerifyingKey::from(public_key)
                    .verify_prehash(message, &signature)
                    .is_ok()
            }

            #[cfg(feature = "crypto-ec-p384")]
            Self::P384(public_key) => {
                use p384::ecdsa::{Signature, VerifyingKey};
                use p384::ecdsa::signature::hazmat::PrehashVerifier;

                let Ok(signature) = Signature::from_slice(sign) else {
                    return false;
                };

                VerifyingKey::from(public_key)
                    .verify_prehash(message, &signature)
                    .is_ok()
            }

            #[cfg(feature = "crypto-ec-k256")]
            Self::K256(public_key) => {
                use k256::ecdsa::{Signature, VerifyingKey};
                use k256::ecdsa::signature::hazmat::PrehashVerifier;

                let Ok(signature) = Signature::from_slice(sign) else {
                    return false;
                };

                VerifyingKey::from(public_key)
                    .verify_prehash(message, &signature)
                    .is_ok()
            }

            #[cfg(feature = "crypto-ec-ed25519")]
            Self::Ed25519(public_key) => {
                use ed25519_dalek::{Signature, Verifier};

                let Ok(signature) = Signature::from_slice(sign) else {
                    return false;
                };

                public_key.verify(message, &signature).is_ok()
            }
        }
    }
}
