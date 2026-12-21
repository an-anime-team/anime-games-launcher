# Crypto API

Some games implement various obfuscations to provider-lock game files
downloading. Of course this achieves nothing but extra latency and CPU usage.
This API provides generic methods to work with most common block ciphers and
digital signatures.

| Function               | Description                         |
| ---------------------- | ----------------------------------- |
| `crypto.encrypt`       | Encrypt message using block cipher. |
| `crypto.decrypt`       | Decrypt message using block cipher. |
| `crypto.private_key`   | Generate new private key.           |
| `crypto.public_key`    | Export public key.                  |
| `crypto.shared_secret` | Create shared secret from keys.     |
| `crypto.sign`          | Create new digital signature.       |
| `crypto.verify`        | Verify digital signature.           |

### Supported block cipher algorithms

Following table contains list of `BlockCipherAlgorithm` enum values. Supported
algorithms are provided by the `agl-core` library.

| Algorithm         | URL                                  |
| ----------------- | ------------------------------------ |
| `aes-128/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-192/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-256/gcm`     | https://crates.io/crates/aes-gcm     |
| `aes-128/siv`     | https://crates.io/crates/aes-siv     |
| `aes-192/siv`     | https://crates.io/crates/aes-siv     |
| `aes-256/siv`     | https://crates.io/crates/aes-siv     |
| `aes-128/gcm-siv` | https://crates.io/crates/aes-gcm-siv |
| `aes-192/gcm-siv` | https://crates.io/crates/aes-gcm-siv |
| `aes-256/gcm-siv` | https://crates.io/crates/aes-gcm-siv |
| `aes-128/cbc`     | https://crates.io/crates/cbc         |
| `aes-192/cbc`     | https://crates.io/crates/cbc         |
| `aes-256/cbc`     | https://crates.io/crates/cbc         |
| `aes-128/ctr`     | https://crates.io/crates/ctr         |
| `aes-192/ctr`     | https://crates.io/crates/ctr         |
| `aes-256/ctr`     | https://crates.io/crates/ctr         |

Note that this is an overview. Refer to code to see actual list of supported
algorithms and their variants.

### Supported digital signature algorithms

Following table contains list of `SignAlgorithm` enum values. Supported
algorithms are provided by the `agl-core` library.

| Algorithm    | URL                                    |
| ------------ | -------------------------------------- |
| `rsa-<bits>` | https://crates.io/crates/rsa           |
| `p256`       | https://crates.io/crates/p256          |
| `p384`       | https://crates.io/crates/p384          |
| `k256`       | https://crates.io/crates/k256          |
| `ed25519`    | https://crates.io/crates/ed25519-dalek |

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

## `crypto.private_key(algorithm: SignAlgorithm) -> Bytes`

Generate new random private key for selected digital signature algorithm.

```luau
-- Generate new secp256k1 private key.
local private_key = crypto.private_key("k256")

-- MIGEAgEAMBAGByqGSM49AgEGBSuBBAAKBG0wa...
print(str.encode("base64", private_key))
```

## `crypto.public_key(private_key: Bytes, [algorithm: SignAlgorithm]) -> Bytes`

Export public key from existing private key. If key algorithm is not provided,
then API will try to guess it.

```luau
local private_key = crypto.private_key("k256")
local public_key = crypto.public_key(private_key, "k256")

-- MFYwEAYHKoZIzj0CAQYFK4EEAAoDQgAERCqm6...
print(str.encode("base64", public_key))
```

## `crypto.shared_secret(private_key: Bytes, public_key: Bytes, [algorithm: SignAlgorithm]) -> Bytes?`

Try to generate shared secret from provided private and public keys. Currently
only elliptic curves are supported via ECDH algorithm.

If key algorithm is not provided, then API will try to guess it.

If used signatures algorithm cannot be used to generate shared secrets, `nil`
will be returned.

```luau
local alice_private = crypto.private_key("k256")
local bob_private = crypto.private_key("k256")

local alice_public = crypto.public_key(alice_private, "k256")
local bob_public = crypto.public_key(bob_private, "k256")

-- Generate shared secrets for Alice and Bob.
local alice_key = hash.digitize("blake3", crypto.shared_secret(alice_private, bob_public))
local bob_key = hash.digitize("blake3", crypto.shared_secret(bob_private, alice_public))

-- true
dbg(alice_key == bob_key)
```

## `crypto.sign(private_key: Bytes, message: Bytes, [algorithm: SignAlgorithm]) -> Bytes`

Create digital signature for provided message. If key algorithm is not provided,
then API will try to guess it.

Message is treated as pre-hashed value unless selected signature algorithm
enforces internal message hashing. It's highly recommended to actually pre-hash
your message otherwise.

Returned signature is detached from input message, meaning you will need to
keep both to verify the signature.

```luau
-- Sign plaintext message to show that it's possible.
local private_key = crypto.private_key("rsa-1024")
local sign = crypto.sign(private_key, "hello")

-- JYbN1i5ImgNnmrYR20xjBC1XqjlwYEnsMivvY...
print(str.encode("base64", sign))
```

## `crypto.verify(public_key: Bytes, message: Bytes, sign: Bytes, [algorithm: SignAlgorithm]) -> boolean`

Verify digital signature for provided message. If key algorithm is not provided,
then API will try to guess it.

Message is treated as pre-hashed value, meaning this method will sign it without
hashing. It's highly recommended to actually pre-hash your message.

```luau
local private_key = crypto.private_key("p384")
local public_key = crypto.public_key(private_key)

local message = hash.digitize("sha3-256", "Hello world")
local sign = crypto.sign(private_key, message)

-- true
dbg(crypto.verify(public_key, message, sign))
```
