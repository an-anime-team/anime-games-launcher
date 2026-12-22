# Hash API

In many cases you would like to calculate hashes of values. This API provides
some most used ones for you.

| Function             | Description                               |
| -------------------- | ----------------------------------------- |
| `hash.digitize`      | Calculate hash for a given bytes slice.   |
| `hash.digitize_file` | Calculate hash of a given file.           |
| `hash.builder`       | Create new hash builder.                  |
| `hash.write`         | Write a chunk of data to the open hasher. |
| `hash.finalize`      | Finalize hash value.                      |
| `hash.hmac`          | Calculate HMAC value.                     |
| `hash.hkdf`          | Derive key material using HKDF.           |

### Supported hash algorithms

Following table contains list of `HashAlgorithm` enum values. Supported hashing
algorithms are provided by the `agl-core` library.

| Algorithm         | Bits | Cryptographic | URL                                  |
| ----------------- | ---- | ------------- | ------------------------------------ |
| `seahash`         | 64   | No            | https://crates.io/crates/seahash     |
| `crc32`           | 32   | No            | https://crates.io/crates/crc32fast   |
| `crc32c`          | 32   | No            | https://crates.io/crates/crc32c      |
| `siphash-1-3-64`  | 64   | No            | https://crates.io/crates/siphasher   |
| `siphash-1-3-128` | 128  | No            | https://crates.io/crates/siphasher   |
| `siphash-2-4-64`  | 64   | No            | https://crates.io/crates/siphasher   |
| `siphash-2-4-128` | 128  | No            | https://crates.io/crates/siphasher   |
| `xxh32`           | 32   | No            | https://crates.io/crates/xxhash-rust |
| `xxh64`           | 64   | No            | https://crates.io/crates/xxhash-rust |
| `xxh3-64`         | 64   | No            | https://crates.io/crates/xxhash-rust |
| `xxh3-128`        | 128  | No            | https://crates.io/crates/xxhash-rust |
| `blake2s`         | 256  | No            | https://crates.io/crates/blake2      |
| `blake2b`         | 512  | No            | https://crates.io/crates/blake2      |
| `blake3`          | 256  | No            | https://crates.io/crates/blake3      |
| `md5`             | 128  | Yes           | https://crates.io/crates/md5         |
| `sha1`            | 160  | Yes           | https://crates.io/crates/sha1        |
| `sha2-224`        | 224  | Yes           | https://crates.io/crates/sha2        |
| `sha2-256`        | 256  | Yes           | https://crates.io/crates/sha2        |
| `sha2-384`        | 384  | Yes           | https://crates.io/crates/sha2        |
| `sha2-512`        | 256  | Yes           | https://crates.io/crates/sha2        |
| `sha3-224`        | 224  | Yes           | https://crates.io/crates/sha3        |
| `sha3-256`        | 256  | Yes           | https://crates.io/crates/sha3        |
| `sha3-384`        | 384  | Yes           | https://crates.io/crates/sha3        |
| `sha3-512`        | 256  | Yes           | https://crates.io/crates/sha3        |

Note that this is an overview. Refer to code to see actual list of supported
hashes and their variants.

## `hash.digitize(algorithm: HashAlgorithm, value: Bytes) -> Bytes`

Calculate hash for a given bytes slice using specified algorithm.

```luau
-- [236, 74, 195, 208]
dbg(hash.digitize("crc32", "Hello, World!"):as_table())
```

## `hash.digitize_file(algorithm: HashAlgorithm, path: string) -> Promise<Bytes>`

Calculate hash for a given file path using specified algorithm. Only accessible
files can be hashed. Since this function works with system IO the returned value
is a background promise.

```luau
fs.write_file("test.txt", "Hello, World!")

-- [236, 74, 195, 208]
dbg(hash.digitize_file("crc32", "test.txt"):await():as_table())
```

## `hash.hasher(algorithm: HashAlgorithm) -> number`

Create new incremental data hasher. This should be used to hash large amounts of
data. Unlike `hash.digitize` method where you had to hold the whole data slice
in RAM before making a hash, the hasher struct allows you to write small chunks
of data iteratively, not keeping all of them in RAM at once.

```luau
local hasher = hash.hasher("md5")

-- do some actions
```

## `hash.write(handle: number, value: Bytes)`

Write a chunk of data to the open hasher.

```luau
local hasher = hash.hasher("xxh3-128")
local head = net.open("https://example.com/large_file.zip")

if head.is_ok do
    local chunk = net.read(head.handle)

    while chunk do
        if #chunk > 0 do
            hasher.write(chunk)
        end

        chunk = net.read(head.handle)
    end

    -- print large file's hash
    print(hash.finalize(hasher))
end

hash.close(hasher)
net.close(head.handle)
```

## `hash.finalize(handle: number) -> Bytes`

Finalize hash calculation in the open hasher struct. This will close the hasher
and prevent future writes.

```luau
local hasher = hash.hasher("sha1")

hash.write(hasher, "Hello")
hash.write(hasher, "World")

-- printed the same value
print(str.encode("hex", hash.finalize(hasher)))
print(str.encode("hex", hash.digitize("HelloWorld")))
```

## `hash.hmac(algorithm: HashAlgorithm, key: Bytes, message: Bytes) -> Bytes`

Calculate Hash-based Message Authentication Code (HMAC).

```luau
local token = hash.hmac("sha2-256", "Hello world", "my secret key")

-- ce537005f1c8a005a8b37cf94be99c2a5177543daecdf65e1200a6bc73046fce
print(str.encode("hex", token))
```

## `hash.hkdf(algorithm: HashAlgorithm, ikm: Bytes, info: Bytes, output_len: number, [salt: Bytes]) -> Bytes`

Derive key material using HKDF (RFC 5869).

This function should be used to create crypto algorithms keys of desired
length from high entropy variable length inputs.

- `ikm`: input keying material, for example an ECDH shared secret.
- `info`: application/context-specific info mixed into the expanded key;
  may be empty.
- `output_len`: desired length of the derived key in bytes. Must not exceed
  `255 * digest_len`; zero returns an empty buffer.
- `salt`: optional non-secret salt. If unset, defaults to a zeroed salt of
  the digest length as specified by RFC 5869.

```luau
local alice_private = crypto.private_key("k256")
local bob_public = crypto.public_key(crypto.private_key("k256"), "k256")

-- Get raw bytes of shared secret.
local shared_secret = crypto.shared_secret(alice_private, bob_public, "k256")

-- Calculate proper key from raw bytes.
shared_secret = hash.hkdf(
    "blake3",              -- preferred hash function
    shared_secret,         -- our high entropy input value
    "my application info", -- can be empty table
    32,                    -- final secret length in bytes
    "my salt"              -- can be unset or nil
)

-- 752f372933a461e4bda6852fd6f13abade19820c5d55d5bc597576df786b8135
print(str.encode("hex", shared_secret))
```
