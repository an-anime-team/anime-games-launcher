# Crypto API

Some games implement various obfuscations to provider-lock game files
downloading. Of course this achieves nothing but extra latency and CPU usage.
This API provides generic methods to work with most common block ciphers and
digital signatures.

| Function         | Description                         |
| ---------------- | ----------------------------------- |
| `crypto.encrypt` | Encrypt message using block cipher. |
| `crypto.decrypt` | Decrypt message using block cipher. |

### Supported block cipher algorithms

Following table contains list of `BlockCipherAlgorithm` enum values. Supported
algorithms are provided by the `agl-core` library.

| Algorithm         | URL                                  |
| ----------------- | ------------------------------------ |
| `aes-128/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-192/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-256/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-128/siv`     | https://crates.io/crates/aes-siv     |
| `aes-256/siv`     | https://crates.io/crates/aes-siv     |
| `aes-128/gcm-siv` | https://crates.io/crates/aes-gcm-siv |
| `aes-192/gcm-siv` | https://crates.io/crates/aes-gcm-siv |
| `aes-256/gcm-siv` | https://crates.io/crates/aes-gcm-siv |

Note that this is an overview. Refer to code to see actual list of supported
algorithms and their variants.

## `crypto.encrypt(algorithm: BlockCipherAlgorithm, message: Bytes, key: Bytes, [nonce: Bytes]) -> Bytes`

Encrypt message using selected block cipher, encryption key and nonce value.

Key bytes are mapped to match the algorithm's key length. If nonce is not
provided, then default (zeroed) value is used.

```luau
-- Calculate SHA3-256 hash from plaintext key string. The hashed value is
-- exactly 256 bits long, so matches the AES-256 input key length.
local key = hash.digitize("sha3-256", "my super secret key")

-- Exactly 12 bytes long nonce, matching AES requirements.
local nonce = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 }

-- Encrypt our message.
local message = crypto.encrypt("aes-256/gcm", "Hello, World!", key, nonce)

-- zjjRhwYzW0l8kqFvaVB9p4Om8qBnQI0YW155/YQ=
print(str.encode("base64", message))
```

## `crypto.decrypt(algorithm: BlockCipherAlgorithm, message: Bytes, key: Bytes, [nonce: Bytes]) -> Bytes`

Decrypt message using selected block cipher, encryption key and nonce value.

Key bytes are mapped to match the algorithm's key length. If nonce is not
provided, then default (zeroed) value is used.

```luau
-- Encrypt and decrypt a message using the same key and default nonce.
-- Key bytes are extrapolated internally to match the algorithm's key size.
local encrypted = crypto.encrypt("aes-192/gcm-siv", "my message", "my key")
local decrypted = crypto.decrypt("aes-192/gcm-siv", encrypted, "my key")

-- "my message"
print(str.from_bytes(decrypted))
```
