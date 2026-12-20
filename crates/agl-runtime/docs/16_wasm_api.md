# WASM API

Sometimes you would need to implement a complex behavior which cannot be easily
done with lua. For example, implementing custom encryption algorithm for a game
may be hard and will likely work slow. WASM API allows you to load external
web assembly components BLOBs and call exported functions from it, with
automatic types conversion.

WASM modules *must be pure*, meaning they must have no imports and only exports.
Async functions are supported via tasks API integration, `Promise` object.

| Function         | Description                                    |
| ---------------- | ---------------------------------------------- |
| `wasm.load`      | Load wasm module.                              |
| `wasm.call`      | Call function from loaded wasm module.         |
| `wasm.functions` | Export wasm module functions as lua callbacks. |

## `wasm.load(module: Bytes) -> Wasm`

Compile and validate a wasm blob and return a `Wasm` userdata. Accepts
standard `Bytes` values: a Lua string, `Bytes` userdata or a table of bytes.

Both WebAssembly components (with WIT interface types) and plain core modules
are accepted. The input can be a binary `.wasm` blob or WebAssembly Text Format
(WAT) source; WAT is parsed and validated the same way.

- **Components** can use strings, lists, records, variants, options, results,
  etc. Every export must be a top-level function.
- **Core modules** may export functions with only numeric scalar parameters and
  results (`i32`, `i64`, `f32`, `f64`). Other exports are ignored. Internal
  memory, tables and globals are allowed but not exposed to Lua.

The blob must have **no imports** — components and core modules with any import
are rejected. The binary size is limited to 64 MiB. Compilation and validation
errors are returned as normal Lua errors.

```ts
type Wasm = {
    // "component" or "module"
    kind: string
};
```

```luau
local module = wasm.load(fs.read_file("tools.wasm"):await())

print(module.kind) -- "component"
```

WAT text can be passed directly as a string:

```luau
local module = wasm.load([[
    (module
      (func (export "add") (param i32 i32) (result i32)
        local.get 0
        local.get 1
        i32.add))
]])

print(module:call("add", 2, 3)) -- 5
```

## `wasm.call(module: Wasm, func: string, ...args) -> ...`

Call an exported function of a loaded wasm module. Arguments and results are
converted according to the function signature (see [Types](#types)). Multiple
Wasm results are returned as multiple Lua values.

```luau
local module = wasm.load(fs.read_file("math.wasm"):await())

print(wasm.call(module, "add", 2, 3)) -- 5
```

## `wasm.functions(module: Wasm) -> { [string]: (...) -> ... }`

Return a table mapping every exported function name to a callable Lua function.
The callbacks call the same code path as `wasm.call`.

```luau
local module = wasm.load(fs.read_file("tools.wasm"):await())
local functions = wasm.functions(module)

print(functions.add(2, 3)) -- 5
```

## `Wasm:call(func: string, ...args) -> ...`

Same as `wasm.call(module, func, ...args)`.

```luau
local module = wasm.load(fs.read_file("tools.wasm"):await())

print(module:call("add", 2, 3)) -- 5
```

## `Wasm:functions() -> { [string]: (...) -> ... }`

Same as `wasm.functions(module)`.

```luau
local module = wasm.load(fs.read_file("tools.wasm"):await())
local functions = module:functions()

print(functions.add(2, 3)) -- 5
```

## `Wasm:<func_name>(...args) -> ...`

Exported functions can be called directly by name as userdata methods, with
either colon or dot syntax:

```luau
local module = wasm.load(fs.read_file("tools.wasm"):await())

print(module.add(2, 3))  -- 5
print(module:add(2, 3))  -- 5
```

Names that collide with `call`, `functions` or `kind` resolve to the userdata
members instead. Use `module:call("call", ...)` or `module:functions()["call"]`
for such exports.

## Types

### Components

Component values are converted based on the WIT signature:

| WIT type          | Lua value                                               |
| ----------------- | ------------------------------------------------------- |
| `bool`            | boolean                                                 |
| `s8`, `u8`, `s16`, `u16`, `s32`, `u32` | integer number, range checked      |
| `s64`, `u64`      | integer number, exact within ±2^53; larger values may lose precision |
| `f32`, `f64`      | number                                                  |
| `char`            | single-character string                                 |
| `string`          | string (must be valid UTF-8)                            |
| `list<u8>`        | string (binary-safe; `Bytes` and byte tables are also accepted on input) |
| `list<T>`         | array table `{ ... }`                                   |
| `record`          | table keyed by field names; missing and unknown fields are errors |
| `tuple`           | array table with exact length                           |
| `map<K, V>`       | table; keys must be scalar Lua values                   |
| `variant`         | `{ tag = "case", value = payload? }`                    |
| `enum`            | string with the case name                               |
| `option<T>`       | value or `nil`                                          |
| `result<T, E>`    | `{ ok = value }` or `{ err = value }`; unit payloads use `true` |
| `flags`           | array table of enabled flag names                       |
| fixed-length list | array table (or string for `list<u8>`-like fixed lists) |

Unsupported WIT types (`resource`, `own`, `borrow`, `future`, `stream`,
`error-context`) are rejected when loading the module.

```luau
-- WIT: parse: func(data: list<u8>) -> result<record { x: f32, y: f32 }, string>
local result = module:call("parse", str.to_bytes("..."))

if result.ok then
    print(result.ok.x, result.ok.y)
else
    print(result.err)
end
```

### Core modules

Core module functions accept and return only numeric scalar values:

| Wasm type    | Lua value                               |
| ------------ | --------------------------------------- |
| `i32`        | integer number                          |
| `i64`        | integer number, exact within 2^53 range |
| `f32`, `f64` | number                                  |

Strings, tables and other Lua values cannot be passed to core module functions.
Use a component blob with WIT types for structured values.

## Async functions

Async component functions (`async func` in WIT) return a `Promise` from the
tasks API instead of returning results directly. Use `promise:await()` or
`await(promise)` to wait for the result:

```luau
local module = wasm.load(fs.read_file("async_tools.wasm"):await())

local result = module:call("compute", 42):await()

-- Or:
local compute = module:functions().compute
local result = await(compute(42))
```

The same applies to `wasm.call`, `module:call`, `module:functions()` callbacks
and direct `module.<name>` calls.

A `Promise` resolves to one Lua value:

- 0 Wasm results → `nil`
- 1 Wasm result → that value
- multiple Wasm results → array table `{ result1, result2, ... }`

## Execution limits and purity

Every call creates a fresh Wasm store and instance, so module state does not
persist between calls:

- execution is limited to 50M fuel per call
- linear memory is limited to 64 MiB per memory
- tables are limited to 100k elements per table
- instances, memories and tables are bounded per store
- table/memory growth failures trap instead of silently returning failure

Out-of-fuel, traps, invalid types and missing exports are returned as catchable
Lua errors (`pcall` works).

Because imports are forbidden, wasm code cannot access the filesystem, network,
clock, randomness, environment or other host APIs. All inputs and outputs are
passed explicitly as function arguments and results.

## Building a module

A component blob can be built from any language supporting WIT bindings. For
Rust, the usual flow is:

1. Define a WIT world with exported functions and no imports.
2. Generate bindings with `wit-bindgen` and implement the exported trait.
3. Compile to a component. `cargo build --target wasm32-unknown-unknown`
   followed by `wasm-tools component new` produces zero-import components with
   normal `std` Rust. `wasm32-wasip2`/`wasm32-wasip3` with `std` pull in WASI
   imports and will be rejected unless built with `no_std`.
4. Verify the component has no imports with `wasm-tools component wit`.

For simple numeric examples, a core module can be passed directly as WAT text
(or assembled with any WAT-to-Wasm tool); it just needs no imports and
numeric-only exported function signatures.
