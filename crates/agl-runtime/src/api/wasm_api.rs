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

use std::sync::Arc;

use wasmtime::component::{Type as ComponentType, Val as ComponentVal};

use super::bytes::Bytes;
use super::task_api::{Promise, PromiseValue, TaskOutput};
use super::*;

const WASM_MAX_MODULE_SIZE: usize = 64 * 1024 * 1024;
const WASM_COMPONENT_HEADER: &[u8] = b"\0asm\x0d\x00\x01\x00";

const WASM_FUEL: u64 = 50_000_000;
const WASM_MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const WASM_TABLE_LIMIT: usize = 100_000;
const WASM_SAFE_INTEGER: f64 = 9_007_199_254_740_992.0;

#[derive(Clone)]
enum WasmKind {
    Component(Arc<wasmtime::component::Component>),
    Core(Arc<wasmtime::Module>)
}

#[derive(Clone)]
pub struct Wasm {
    engine: wasmtime::Engine,
    kind: WasmKind,
    functions: Arc<Vec<String>>,
    async_functions: Arc<Vec<String>>
}

impl Wasm {
    #[inline]
    pub const fn engine(&self) -> &wasmtime::Engine {
        &self.engine
    }

    #[inline]
    pub const fn kind(&self) -> &'static str {
        match self.kind {
            WasmKind::Component(_) => "component",
            WasmKind::Core(_) => "module"
        }
    }

    #[inline]
    pub fn component(&self) -> Option<&wasmtime::component::Component> {
        match &self.kind {
            WasmKind::Component(component) => Some(component.as_ref()),
            WasmKind::Core(_) => None
        }
    }

    #[inline]
    pub fn module(&self) -> Option<&wasmtime::Module> {
        match &self.kind {
            WasmKind::Component(_) => None,
            WasmKind::Core(module) => Some(module.as_ref())
        }
    }

    /// Call an exported function with the provided Luau arguments.
    pub fn call(
        &self,
        lua: &Lua,
        name: &str,
        args: LuaVariadic<LuaValue>
    ) -> Result<LuaMultiValue, LuaError> {
        if !self.functions.iter().any(|function| function == name) {
            return Err(LuaError::external(format!(
                "wasm module has no exported function '{name}'"
            )));
        }

        match &self.kind {
            WasmKind::Component(component) => {
                if self.is_async_function(name) {
                    let value = call_component_async(
                        lua,
                        &self.engine,
                        component.clone(),
                        name,
                        args
                    )?;

                    Ok(LuaMultiValue::from_vec(vec![value]))
                }

                else {
                    call_component(lua, &self.engine, component, name, args)
                }
            }

            WasmKind::Core(module) => {
                call_core(lua, &self.engine, module, name, args)
            }
        }
    }

    #[inline]
    pub fn function_names(&self) -> &[String] {
        &self.functions
    }

    #[inline]
    pub fn is_async_function(&self, name: &str) -> bool {
        self.async_functions.iter().any(|function| function == name)
    }

    /// Build a table mapping export names to callable Luau functions.
    pub fn functions_table(&self, lua: &Lua) -> Result<LuaTable, LuaError> {
        let table = lua.create_table_with_capacity(0, self.functions.len())?;

        for name in self.functions.iter() {
            let module = self.clone();
            let function_name = name.clone();

            let function = lua.create_function(move |lua: &Lua, args: LuaVariadic<LuaValue>| {
                module.call(lua, &function_name, args)
            })?;

            table.raw_set(name.as_str(), function)?;
        }

        Ok(table)
    }
}

impl FromLua for Wasm {
    fn from_lua(value: LuaValue, _lua: &Lua) -> LuaResult<Self> {
        let LuaValue::UserData(object) = value else {
            return Err(LuaError::external("expected WasmModule userdata"));
        };

        let module = object.borrow::<Wasm>()?;

        Ok(module.clone())
    }
}

impl LuaUserData for Wasm {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("kind", |_, module: &Self| Ok(module.kind()));
    }

    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("call", |lua: &Lua, module: &Self, (name, args): (String, LuaVariadic<LuaValue>)| {
            module.call(lua, &name, args)
        });

        methods.add_method("functions", |lua: &Lua, module: &Self, ()| {
            module.functions_table(lua)
        });

        // Allow calling exported functions directly as `module:foo(...)`
        // or `module.foo(...)`.
        methods.add_meta_method("__index", |lua: &Lua, module: &Self, key: LuaValue| {
            let LuaValue::String(key) = key else {
                return Ok(LuaValue::Nil);
            };

            let Ok(key) = key.to_str() else {
                return Ok(LuaValue::Nil);
            };

            let name = key.to_string();

            if !module.functions.iter().any(|function| function == &name) {
                return Ok(LuaValue::Nil);
            }

            let module = module.clone();

            let function = lua.create_function(move |lua: &Lua, mut args: LuaVariadic<LuaValue>| {
                let strip_self = match args.first() {
                    Some(LuaValue::UserData(object)) => {
                        object.type_name()
                            .ok()
                            .map(|name| name.as_bytes() == b"WasmModule")
                            .unwrap_or(false)
                    }

                    _ => false
                };

                if strip_self {
                    args.remove(0);
                }

                module.call(lua, &name, args)
            })?;

            Ok(LuaValue::Function(function))
        });
    }
}

fn is_supported_component_type(ty: &wasmtime::component::Type) -> bool {
    use wasmtime::component::Type;

    match ty {
        Type::Bool
        | Type::S8
        | Type::U8
        | Type::S16
        | Type::U16
        | Type::S32
        | Type::U32
        | Type::S64
        | Type::U64
        | Type::Float32
        | Type::Float64
        | Type::Char
        | Type::String
        | Type::Enum(_)
        | Type::Flags(_) => true,

        Type::List(list) => is_supported_component_type(&list.ty()),

        Type::Map(map) => {
            is_supported_component_type(&map.key())
                && is_supported_component_type(&map.value())
        }

        Type::Record(record) => {
            record.fields().all(|field| is_supported_component_type(&field.ty))
        }

        Type::Tuple(tuple) => {
            tuple.types().all(|ty| is_supported_component_type(&ty))
        }

        Type::Variant(variant) => {
            variant.cases().all(|case| {
                case.ty
                    .as_ref()
                    .map(is_supported_component_type)
                    .unwrap_or(true)
            })
        }

        Type::Option(option) => is_supported_component_type(&option.ty()),

        Type::Result(result) => {
            result.ok()
                .as_ref()
                .map(is_supported_component_type)
                .unwrap_or(true)
                && result.err()
                    .as_ref()
                    .map(is_supported_component_type)
                    .unwrap_or(true)
        }

        Type::FixedLengthList(list) => is_supported_component_type(&list.ty()),

        Type::Own(_)
        | Type::Borrow(_)
        | Type::Future(_)
        | Type::Stream(_)
        | Type::ErrorContext => false
    }
}

struct WasmHostState {
    limits: wasmtime::StoreLimits
}

fn create_wasm_store(
    engine: &wasmtime::Engine
) -> Result<wasmtime::Store<WasmHostState>, LuaError> {
    let limits = wasmtime::StoreLimitsBuilder::new()
        .memory_size(WASM_MEMORY_LIMIT)
        .table_elements(WASM_TABLE_LIMIT)
        .instances(16)
        .memories(16)
        .tables(16)
        .trap_on_grow_failure(true)
        .build();

    let mut store = wasmtime::Store::new(engine, WasmHostState { limits });

    store.limiter(|state| &mut state.limits);

    store.set_fuel(WASM_FUEL)
        .map_err(|err| LuaError::external(format!("failed to set wasm fuel: {err}")))?;

    Ok(store)
}

fn lua_to_f64(value: &LuaValue, what: &str) -> Result<f64, LuaError> {
    match value {
        LuaValue::Integer(value) => Ok(*value as f64),
        LuaValue::Number(value) => Ok(*value),

        _ => Err(LuaError::external(format!(
            "expected number for {what}"
        )))
    }
}

fn lua_to_i64(value: &LuaValue, what: &str) -> Result<i64, LuaError> {
    match value {
        LuaValue::Integer(value) => Ok(*value),

        LuaValue::Number(value) => {
            if !value.is_finite() || value.fract() != 0.0 {
                return Err(LuaError::external(format!(
                    "expected integer number for {what}"
                )));
            }

            if *value < i64::MIN as f64 || *value > i64::MAX as f64 {
                return Err(LuaError::external(format!(
                    "number out of range for {what}"
                )));
            }

            Ok(*value as i64)
        }

        _ => Err(LuaError::external(format!(
            "expected integer number for {what}"
        )))
    }
}

fn lua_to_u64(value: &LuaValue, what: &str) -> Result<u64, LuaError> {
    match value {
        LuaValue::Integer(value) if *value >= 0 => Ok(*value as u64),

        LuaValue::Number(value) => {
            if !value.is_finite() || value.fract() != 0.0 || *value < 0.0 {
                return Err(LuaError::external(format!(
                    "expected unsigned integer number for {what}"
                )));
            }

            if *value > WASM_SAFE_INTEGER {
                return Err(LuaError::external(format!(
                    "number out of safe integer range for {what}"
                )));
            }

            Ok(*value as u64)
        }

        _ => Err(LuaError::external(format!(
            "expected unsigned integer number for {what}"
        )))
    }
}

fn lua_to_i64_range(
    value: &LuaValue,
    min: i64,
    max: i64,
    what: &str
) -> Result<i64, LuaError> {
    let value = lua_to_i64(value, what)?;

    if value < min || value > max {
        return Err(LuaError::external(format!(
            "number out of range for {what}"
        )));
    }

    Ok(value)
}

fn lua_to_s64(value: &LuaValue, what: &str) -> Result<i64, LuaError> {
    match value {
        LuaValue::Integer(value) => Ok(*value),

        LuaValue::Number(value) => {
            if !value.is_finite() || value.fract() != 0.0 {
                return Err(LuaError::external(format!(
                    "expected integer number for {what}"
                )));
            }

            if value.abs() > WASM_SAFE_INTEGER {
                return Err(LuaError::external(format!(
                    "number out of safe integer range for {what}"
                )));
            }

            Ok(*value as i64)
        }

        _ => Err(LuaError::external(format!(
            "expected integer number for {what}"
        )))
    }
}

fn lua_to_bytes(value: LuaValue, lua: &Lua) -> Result<Vec<u8>, LuaError> {
    match value {
        LuaValue::String(string) => Ok(string.as_bytes().to_vec()),

        LuaValue::Table(table) => table.sequence_values::<u8>()
            .collect::<Result<Vec<u8>, LuaError>>()
            .map_err(|err| {
                LuaError::external(format!("failed to read byte table: {err}"))
            }),

        LuaValue::UserData(object) if object.type_name()?.as_bytes() == b"Bytes" => {
            let bytes = Bytes::from_lua(LuaValue::UserData(object), lua)?;

            Ok(bytes.as_slice().to_vec())
        }

        _ => Err(LuaError::external("expected string, Bytes or byte table"))
    }
}

fn lua_to_component_val(
    lua: &Lua,
    value: LuaValue,
    ty: &ComponentType
) -> Result<ComponentVal, LuaError> {
    match ty {
        ComponentType::Bool => match value {
            LuaValue::Boolean(value) => Ok(ComponentVal::Bool(value)),

            _ => Err(LuaError::external("expected boolean"))
        },

        ComponentType::S8 => {
            let value = lua_to_i64_range(&value, i8::MIN as i64, i8::MAX as i64, "s8")?;
            Ok(ComponentVal::S8(value as i8))
        }

        ComponentType::U8 => {
            let value = lua_to_i64_range(&value, 0, u8::MAX as i64, "u8")?;

            Ok(ComponentVal::U8(value as u8))
        }

        ComponentType::S16 => {
            let value = lua_to_i64_range(&value, i16::MIN as i64, i16::MAX as i64, "s16")?;

            Ok(ComponentVal::S16(value as i16))
        }

        ComponentType::U16 => {
            let value = lua_to_i64_range(&value, 0, u16::MAX as i64, "u16")?;

            Ok(ComponentVal::U16(value as u16))
        }

        ComponentType::S32 => {
            let value = lua_to_i64_range(&value, i32::MIN as i64, i32::MAX as i64, "s32")?;

            Ok(ComponentVal::S32(value as i32))
        }

        ComponentType::U32 => {
            let value = lua_to_i64_range(&value, 0, u32::MAX as i64, "u32")?;

            Ok(ComponentVal::U32(value as u32))
        }

        ComponentType::S64 => Ok(ComponentVal::S64(lua_to_s64(&value, "s64")?)),

        ComponentType::U64 => Ok(ComponentVal::U64(lua_to_u64(&value, "u64")?)),

        ComponentType::Float32 => {
            let value = lua_to_f64(&value, "f32")? as f32;

            Ok(ComponentVal::Float32(value))
        }

        ComponentType::Float64 => {
            let value = lua_to_f64(&value, "f64")?;

            Ok(ComponentVal::Float64(value))
        }

        ComponentType::Char => {
            let LuaValue::String(string) = value else {
                return Err(LuaError::external("expected single-character string"));
            };

            let string = string.to_str()?;
            let mut chars = string.chars();

            let Some(char) = chars.next() else {
                return Err(LuaError::external("expected single-character string"));
            };

            if chars.next().is_some() {
                return Err(LuaError::external("expected single-character string"));
            }

            Ok(ComponentVal::Char(char))
        }

        ComponentType::String => {
            let LuaValue::String(string) = value else {
                return Err(LuaError::external("expected string"));
            };

            Ok(ComponentVal::String(string.to_str()?.to_string()))
        }

        ComponentType::List(list) => {
            if matches!(list.ty(), ComponentType::U8) {
                let bytes = lua_to_bytes(value, lua)?;

                return Ok(ComponentVal::List(
                    bytes.into_iter().map(ComponentVal::U8).collect()
                ));
            }

            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected array table"));
            };

            let element_ty = list.ty();
            let mut values = Vec::new();

            for value in table.sequence_values::<LuaValue>() {
                values.push(lua_to_component_val(lua, value?, &element_ty)?);
            }

            Ok(ComponentVal::List(values))
        }

        ComponentType::Map(map) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected table for map"));
            };

            let key_ty = map.key();
            let value_ty = map.value();

            let mut entries = Vec::new();

            for pair in table.pairs::<LuaValue, LuaValue>() {
                let (key, value) = pair?;

                entries.push((
                    lua_to_component_val(lua, key, &key_ty)?,
                    lua_to_component_val(lua, value, &value_ty)?
                ));
            }

            Ok(ComponentVal::Map(entries))
        }

        ComponentType::Record(record) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected table for record"));
            };

            let mut fields = Vec::new();

            for field in record.fields() {
                let value = table.get::<LuaValue>(field.name)?;

                if matches!(value, LuaValue::Nil) {
                    return Err(LuaError::external(format!(
                        "missing record field '{}'",
                        field.name
                    )));
                }

                fields.push((
                    field.name.to_string(),
                    lua_to_component_val(lua, value, &field.ty)?
                ));
            }

            for pair in table.pairs::<LuaValue, LuaValue>() {
                let (key, _) = pair?;

                let LuaValue::String(key) = key else {
                    return Err(LuaError::external("record field names must be strings"));
                };

                let key = key.to_str()?.to_string();

                if !record.fields().any(|field| field.name == key.as_str()) {
                    return Err(LuaError::external(format!(
                        "unknown record field '{key}'"
                    )));
                }
            }

            Ok(ComponentVal::Record(fields))
        }

        ComponentType::Tuple(tuple) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected array table for tuple"));
            };

            let types = tuple.types().collect::<Vec<_>>();

            if table.raw_len() != types.len() {
                return Err(LuaError::external(format!(
                    "expected tuple with {} elements",
                    types.len()
                )));
            }

            let mut values = Vec::with_capacity(types.len());

            for (index, ty) in types.iter().enumerate() {
                let value = table.get::<LuaValue>(index + 1)?;

                if matches!(value, LuaValue::Nil) {
                    return Err(LuaError::external(format!(
                        "missing tuple element at index {}",
                        index + 1
                    )));
                }

                values.push(lua_to_component_val(lua, value, ty)?);
            }

            Ok(ComponentVal::Tuple(values))
        }

        ComponentType::Variant(variant) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected table for variant"));
            };

            let tag = table.get::<LuaValue>("tag")?;

            let LuaValue::String(tag) = tag else {
                return Err(LuaError::external("variant table must have string 'tag' field"));
            };

            let tag = tag.to_str()?.to_string();

            let case = variant.cases()
                .find(|case| case.name == tag.as_str())
                .ok_or_else(|| {
                    LuaError::external(format!("unknown variant case '{tag}'"))
                })?;

            let value = match case.ty {
                Some(ty) => {
                    let value = table.get::<LuaValue>("value")?;

                    Some(Box::new(lua_to_component_val(lua, value, &ty)?))
                }

                None => None
            };

            Ok(ComponentVal::Variant(tag, value))
        }

        ComponentType::Enum(enum_ty) => {
            let LuaValue::String(name) = value else {
                return Err(LuaError::external("expected string for enum"));
            };

            let name = name.to_str()?.to_string();

            if !enum_ty.names().any(|case| case == name.as_str()) {
                return Err(LuaError::external(format!("unknown enum case '{name}'")));
            }

            Ok(ComponentVal::Enum(name))
        }

        ComponentType::Option(option) => {
            if matches!(value, LuaValue::Nil) {
                return Ok(ComponentVal::Option(None));
            }

            let value = lua_to_component_val(lua, value, &option.ty())?;

            Ok(ComponentVal::Option(Some(Box::new(value))))
        }

        ComponentType::Result(result) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected table for result"));
            };

            let has_ok = table.contains_key("ok")?;
            let has_err = table.contains_key("err")?;

            if has_ok == has_err {
                return Err(LuaError::external("result table must have either 'ok' or 'err' field"));
            }

            if has_ok {
                let value = match result.ok() {
                    Some(ty) => {
                        let value = table.get::<LuaValue>("ok")?;

                        Some(Box::new(lua_to_component_val(lua, value, &ty)?))
                    }

                    None => None
                };

                Ok(ComponentVal::Result(Ok(value)))
            }

            else {
                let value = match result.err() {
                    Some(ty) => {
                        let value = table.get::<LuaValue>("err")?;

                        Some(Box::new(lua_to_component_val(lua, value, &ty)?))
                    }

                    None => None
                };

                Ok(ComponentVal::Result(Err(value)))
            }
        }

        ComponentType::Flags(flags_ty) => {
            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected array table for flags"));
            };

            let mut flags = Vec::new();

            for value in table.sequence_values::<LuaValue>() {
                let LuaValue::String(flag) = value? else {
                    return Err(LuaError::external("flags must be an array of strings"));
                };

                let flag = flag.to_str()?.to_string();

                if !flags_ty.names().any(|name| name == flag.as_str()) {
                    return Err(LuaError::external(format!("unknown flag '{flag}'")));
                }

                if flags.contains(&flag) {
                    return Err(LuaError::external(format!("duplicate flag '{flag}'")));
                }

                flags.push(flag);
            }

            Ok(ComponentVal::Flags(flags))
        }

        ComponentType::FixedLengthList(list) => {
            if matches!(list.ty(), ComponentType::U8) {
                let bytes = lua_to_bytes(value, lua)?;

                if bytes.len() != list.len() as usize {
                    return Err(LuaError::external(format!(
                        "expected {} bytes",
                        list.len()
                    )));
                }

                return Ok(ComponentVal::FixedLengthList(
                    bytes.into_iter().map(ComponentVal::U8).collect()
                ));
            }

            let LuaValue::Table(table) = value else {
                return Err(LuaError::external("expected array table"));
            };

            let element_ty = list.ty();
            let mut values = Vec::new();

            for value in table.sequence_values::<LuaValue>() {
                values.push(lua_to_component_val(lua, value?, &element_ty)?);
            }

            if values.len() != list.len() as usize {
                return Err(LuaError::external(format!(
                    "expected {} elements",
                    list.len()
                )));
            }

            Ok(ComponentVal::FixedLengthList(values))
        }

        ComponentType::Own(_)
        | ComponentType::Borrow(_)
        | ComponentType::Future(_)
        | ComponentType::Stream(_)
        | ComponentType::ErrorContext => {
            Err(LuaError::external("unsupported wasm component type"))
        }
    }
}

fn component_val_to_lua(
    lua: &Lua,
    ty: &ComponentType,
    value: ComponentVal
) -> Result<LuaValue, LuaError> {
    match (ty, value) {
        (ComponentType::Bool, ComponentVal::Bool(value)) => {
            Ok(LuaValue::Boolean(value))
        }

        (ComponentType::S8, ComponentVal::S8(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::U8, ComponentVal::U8(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::S16, ComponentVal::S16(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::U16, ComponentVal::U16(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::S32, ComponentVal::S32(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::U32, ComponentVal::U32(value)) => {
            Ok(LuaValue::Integer(value as i64))
        }

        (ComponentType::S64, ComponentVal::S64(value)) => {
            Ok(LuaValue::Integer(value))
        }

        (ComponentType::U64, ComponentVal::U64(value)) => {
            if value <= i64::MAX as u64 {
                Ok(LuaValue::Integer(value as i64))
            } else {
                Ok(LuaValue::Number(value as f64))
            }
        }

        (ComponentType::Float32, ComponentVal::Float32(value)) => {
            Ok(LuaValue::Number(value as f64))
        }

        (ComponentType::Float64, ComponentVal::Float64(value)) => {
            Ok(LuaValue::Number(value))
        }

        (ComponentType::Char, ComponentVal::Char(value)) => {
            Ok(LuaValue::String(lua.create_string(value.to_string())?))
        }

        (ComponentType::String, ComponentVal::String(value)) => {
            Ok(LuaValue::String(lua.create_string(value)?))
        }

        (ComponentType::List(list), ComponentVal::List(values)) => {
            let element_ty = list.ty();

            if matches!(element_ty, ComponentType::U8) {
                let bytes = values.into_iter()
                    .map(|value| match value {
                        ComponentVal::U8(value) => Ok(value),

                        _ => Err(LuaError::external("expected u8 list element"))
                    })
                    .collect::<Result<Vec<u8>, LuaError>>()?;

                return Ok(LuaValue::String(lua.create_string(&bytes)?));
            }

            let table = lua.create_table_with_capacity(values.len(), 0)?;

            for (index, value) in values.into_iter().enumerate() {
                table.raw_set(
                    index + 1,
                    component_val_to_lua(lua, &element_ty, value)?
                )?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Map(map), ComponentVal::Map(entries)) => {
            let key_ty = map.key();
            let value_ty = map.value();

            let table = lua.create_table_with_capacity(0, entries.len())?;

            for (key, value) in entries {
                let key = component_val_to_lua(lua, &key_ty, key)?;

                if matches!(
                    key,
                    LuaValue::Nil
                    | LuaValue::Table(_)
                    | LuaValue::Function(_)
                    | LuaValue::UserData(_)
                    | LuaValue::Thread(_)
                ) {
                    return Err(LuaError::external("unsupported map key type"));
                }

                let value = component_val_to_lua(lua, &value_ty, value)?;

                table.raw_set(key, value)?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Record(record), ComponentVal::Record(fields)) => {
            let table = lua.create_table_with_capacity(0, fields.len())?;

            for (name, value) in fields {
                let field = record.fields()
                    .find(|field| field.name == name)
                    .ok_or_else(|| {
                        LuaError::external(format!("unknown record field '{name}'"))
                    })?;

                let value = component_val_to_lua(lua, &field.ty, value)?;

                table.raw_set(name, value)?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Tuple(tuple), ComponentVal::Tuple(values)) => {
            let table = lua.create_table_with_capacity(values.len(), 0)?;

            for (index, (ty, value)) in tuple.types().zip(values).enumerate() {
                table.raw_set(
                    index + 1,
                    component_val_to_lua(lua, &ty, value)?
                )?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Variant(variant), ComponentVal::Variant(tag, payload)) => {
            let table = lua.create_table_with_capacity(0, 2)?;

            table.raw_set("tag", tag.as_str())?;

            if let Some(payload) = payload {
                let case = variant.cases()
                    .find(|case| case.name == tag)
                    .ok_or_else(|| {
                        LuaError::external(format!("unknown variant case '{tag}'"))
                    })?;

                let case_ty = case.ty
                    .ok_or_else(|| {
                        LuaError::external(format!("variant case '{tag}' has no payload"))
                    })?;

                let payload = component_val_to_lua(lua, &case_ty, *payload)?;

                table.raw_set("value", payload)?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Enum(_), ComponentVal::Enum(name)) => {
            Ok(LuaValue::String(lua.create_string(name)?))
        }

        (ComponentType::Option(option), ComponentVal::Option(value)) => {
            match value {
                Some(value) => component_val_to_lua(lua, &option.ty(), *value),
                None => Ok(LuaValue::Nil)
            }
        }

        (ComponentType::Result(result), ComponentVal::Result(value)) => {
            let table = lua.create_table_with_capacity(0, 1)?;

            match value {
                Ok(value) => {
                    match value {
                        Some(value) => {
                            let ty = result.ok()
                                .ok_or_else(|| {
                                    LuaError::external("result has no ok payload type")
                                })?;

                            let value = component_val_to_lua(lua, &ty, *value)?;

                            table.raw_set("ok", value)?;
                        }

                        None => {
                            table.raw_set("ok", true)?;
                        }
                    }
                }

                Err(value) => {
                    match value {
                        Some(value) => {
                            let ty = result.err()
                                .ok_or_else(|| {
                                    LuaError::external("result has no err payload type")
                                })?;

                            let value = component_val_to_lua(lua, &ty, *value)?;

                            table.raw_set("err", value)?;
                        }

                        None => {
                            table.raw_set("err", true)?;
                        }
                    }
                }
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::Flags(_), ComponentVal::Flags(flags)) => {
            let table = lua.create_table_with_capacity(flags.len(), 0)?;

            for (index, flag) in flags.into_iter().enumerate() {
                table.raw_set(index + 1, flag)?;
            }

            Ok(LuaValue::Table(table))
        }

        (ComponentType::FixedLengthList(list), ComponentVal::FixedLengthList(values)) => {
            let element_ty = list.ty();

            if matches!(element_ty, ComponentType::U8) {
                let bytes = values.into_iter()
                    .map(|value| match value {
                        ComponentVal::U8(value) => Ok(value),

                        _ => Err(LuaError::external("expected u8 list element"))
                    })
                    .collect::<Result<Vec<u8>, LuaError>>()?;

                return Ok(LuaValue::String(lua.create_string(&bytes)?));
            }

            let table = lua.create_table_with_capacity(values.len(), 0)?;

            for (index, value) in values.into_iter().enumerate() {
                table.raw_set(
                    index + 1,
                    component_val_to_lua(lua, &element_ty, value)?
                )?;
            }

            Ok(LuaValue::Table(table))
        }

        (_, value) => Err(LuaError::external(format!(
            "unexpected wasm component value: {value:?}"
        )))
    }
}

fn lua_to_core_val(
    value: LuaValue,
    ty: &wasmtime::ValType
) -> Result<wasmtime::Val, LuaError> {
    match ty {
        wasmtime::ValType::I32 => {
            let value = lua_to_i64_range(&value, i32::MIN as i64, i32::MAX as i64, "i32")?;

            Ok(wasmtime::Val::I32(value as i32))
        }

        wasmtime::ValType::I64 => {
            Ok(wasmtime::Val::I64(lua_to_s64(&value, "i64")?))
        }

        wasmtime::ValType::F32 => {
            let value = lua_to_f64(&value, "f32")? as f32;

            Ok(wasmtime::Val::F32(value.to_bits()))
        }

        wasmtime::ValType::F64 => {
            let value = lua_to_f64(&value, "f64")?;

            Ok(wasmtime::Val::F64(value.to_bits()))
        }

        _ => Err(LuaError::external("unsupported wasm value type"))
    }
}

fn core_default_val(ty: &wasmtime::ValType) -> Result<wasmtime::Val, LuaError> {
    match ty {
        wasmtime::ValType::I32 => Ok(wasmtime::Val::I32(0)),
        wasmtime::ValType::I64 => Ok(wasmtime::Val::I64(0)),
        wasmtime::ValType::F32 => Ok(wasmtime::Val::F32(0.0f32.to_bits())),
        wasmtime::ValType::F64 => Ok(wasmtime::Val::F64(0.0f64.to_bits())),

        _ => Err(LuaError::external("unsupported wasm value type"))
    }
}

fn core_val_to_lua(value: wasmtime::Val) -> Result<LuaValue, LuaError> {
    match value {
        wasmtime::Val::I32(value) => Ok(LuaValue::Integer(value as i64)),
        wasmtime::Val::I64(value) => Ok(LuaValue::Integer(value)),
        wasmtime::Val::F32(value) => Ok(LuaValue::Number(f32::from_bits(value) as f64)),
        wasmtime::Val::F64(value) => Ok(LuaValue::Number(f64::from_bits(value))),

        _ => Err(LuaError::external("unsupported wasm value type"))
    }
}

fn call_component(
    lua: &Lua,
    engine: &wasmtime::Engine,
    component: &wasmtime::component::Component,
    name: &str,
    args: LuaVariadic<LuaValue>
) -> Result<LuaMultiValue, LuaError> {
    let mut store = create_wasm_store(engine)?;

    let linker = wasmtime::component::Linker::<WasmHostState>::new(engine);

    let instance = linker.instantiate(&mut store, component)
        .map_err(|err| {
            LuaError::external(format!("failed to instantiate wasm component: {err}"))
        })?;

    let function = instance.get_func(&mut store, name)
        .ok_or_else(|| {
            LuaError::external(format!("wasm component has no exported function '{name}'"))
        })?;

    let function_ty = function.ty(&store);

    let params_ty = function_ty.params()
        .map(|(param_name, param_ty)| (param_name.to_string(), param_ty))
        .collect::<Vec<_>>();

    let results_ty = function_ty.results().collect::<Vec<_>>();

    if args.len() != params_ty.len() {
        return Err(LuaError::external(format!(
            "wasm function '{name}' expects {} argument(s), got {}",
            params_ty.len(),
            args.len()
        )));
    }

    let mut params = Vec::with_capacity(params_ty.len());

    for ((param_name, param_ty), value) in params_ty.iter().zip(args) {
        let value = lua_to_component_val(lua, value, param_ty)
            .map_err(|err| {
                LuaError::external(format!(
                    "invalid argument '{param_name}' for wasm function '{name}': {err}"
                ))
            })?;

        params.push(value);
    }

    let mut results = results_ty.iter()
        .map(|_| ComponentVal::Bool(false))
        .collect::<Vec<_>>();

    function.call(&mut store, &params, &mut results)
        .map_err(|err| {
            LuaError::external(format!("wasm function '{name}' failed: {err}"))
        })?;

    let mut output = Vec::with_capacity(results.len());

    for (result_ty, value) in results_ty.iter().zip(results) {
        output.push(component_val_to_lua(lua, result_ty, value)?);
    }

    Ok(LuaMultiValue::from_vec(output))
}

fn call_component_async(
    lua: &Lua,
    engine: &wasmtime::Engine,
    component: Arc<wasmtime::component::Component>,
    name: &str,
    args: LuaVariadic<LuaValue>
) -> Result<LuaValue, LuaError> {
    let component_ty = component.component_type();

    let (params_ty, results_ty) = component_ty.exports(engine)
        .find_map(|(export_name, export)| {
            if export_name != name {
                return None;
            }

            let wasmtime::component::types::ComponentItem::ComponentFunc(func) = export.ty else {
                return None;
            };

            let params = func.params()
                .map(|(param_name, param_ty)| (param_name.to_string(), param_ty))
                .collect::<Vec<_>>();

            let results = func.results().collect::<Vec<_>>();

            Some((params, results))
        })
        .ok_or_else(|| {
            LuaError::external(format!("wasm component has no exported function '{name}'"))
        })?;

    if args.len() != params_ty.len() {
        return Err(LuaError::external(format!(
            "wasm function '{name}' expects {} argument(s), got {}",
            params_ty.len(),
            args.len()
        )));
    }

    let mut params = Vec::with_capacity(params_ty.len());

    for ((param_name, param_ty), value) in params_ty.iter().zip(args) {
        let value = lua_to_component_val(lua, value, param_ty)
            .map_err(|err| {
                LuaError::external(format!(
                    "invalid argument '{param_name}' for wasm function '{name}': {err}"
                ))
            })?;

        params.push(value);
    }

    let engine = engine.clone();
    let name = name.to_string();

    let value = PromiseValue::from_future(async move {
        let mut store = create_wasm_store(&engine)?;

        let linker = wasmtime::component::Linker::<WasmHostState>::new(&engine);

        let instance = linker.instantiate(&mut store, &component)
            .map_err(|err| {
                LuaError::external(format!("failed to instantiate wasm component: {err}"))
            })?;

        let function = instance.get_func(&mut store, &name)
            .ok_or_else(|| {
                LuaError::external(format!("wasm component has no exported function '{name}'"))
            })?;

        let mut results = results_ty.iter()
            .map(|_| ComponentVal::Bool(false))
            .collect::<Vec<_>>();

        function.call_async(&mut store, &params, &mut results).await
            .map_err(|err| {
                LuaError::external(format!("wasm function '{name}' failed: {err}"))
            })?;

        Ok(Box::new(move |lua: &Lua| {
            let mut output = Vec::with_capacity(results.len());

            for (result_ty, value) in results_ty.iter().zip(results) {
                output.push(component_val_to_lua(lua, result_ty, value)?);
            }

            match output.len() {
                0 => Ok(LuaValue::Nil),

                1 => Ok(output.pop().unwrap_or(LuaValue::Nil)),

                _ => {
                    let table = lua.create_table_with_capacity(output.len(), 0)?;

                    for (index, value) in output.into_iter().enumerate() {
                        table.raw_set(index + 1, value)?;
                    }

                    Ok(LuaValue::Table(table))
                }
            }
        }) as TaskOutput)
    });

    Promise::new(value).into_lua(lua)
}

fn call_core(
    _lua: &Lua,
    engine: &wasmtime::Engine,
    module: &wasmtime::Module,
    name: &str,
    args: LuaVariadic<LuaValue>
) -> Result<LuaMultiValue, LuaError> {
    let mut store = create_wasm_store(engine)?;

    let instance = wasmtime::Instance::new(&mut store, module, &[])
        .map_err(|err| {
            LuaError::external(format!("failed to instantiate wasm module: {err}"))
        })?;

    let function = instance.get_func(&mut store, name)
        .ok_or_else(|| {
            LuaError::external(format!("wasm module has no exported function '{name}'"))
        })?;

    let function_ty = function.ty(&store);
    let params_ty = function_ty.params().collect::<Vec<_>>();
    let results_ty = function_ty.results().collect::<Vec<_>>();

    if args.len() != params_ty.len() {
        return Err(LuaError::external(format!(
            "wasm function '{name}' expects {} argument(s), got {}",
            params_ty.len(),
            args.len()
        )));
    }

    let mut params = Vec::with_capacity(params_ty.len());

    for (index, (ty, value)) in params_ty.iter().zip(args).enumerate() {
        let value = lua_to_core_val(value, ty)
            .map_err(|err| {
                LuaError::external(format!(
                    "invalid argument at index {} for wasm function '{name}': {err}",
                    index + 1
                ))
            })?;

        params.push(value);
    }

    let mut results = results_ty.iter()
        .map(core_default_val)
        .collect::<Result<Vec<_>, LuaError>>()?;

    function.call(&mut store, &params, &mut results)
        .map_err(|err| {
            LuaError::external(format!("wasm function '{name}' failed: {err}"))
        })?;

    let mut output = Vec::with_capacity(results.len());

    for value in results {
        output.push(core_val_to_lua(value)?);
    }

    Ok(LuaMultiValue::from_vec(output))
}

#[allow(clippy::type_complexity)]
fn compile_component(
    engine: &wasmtime::Engine,
    data: &[u8]
) -> Result<(Arc<wasmtime::component::Component>, Vec<String>, Vec<String>), LuaError> {
    let component = wasmtime::component::Component::new(engine, data)
        .map_err(|err| {
            LuaError::external(format!("failed to compile wasm component: {err}"))
        })?;

    let ty = component.component_type();

    if ty.imports(engine).next().is_some() {
        return Err(LuaError::external("wasm component must not have any imports"));
    }

    let mut functions = Vec::new();
    let mut async_functions = Vec::new();

    for (name, export) in ty.exports(engine) {
        let wasmtime::component::types::ComponentItem::ComponentFunc(func) = export.ty else {
            return Err(LuaError::external(format!(
                "wasm component export '{name}' is not a top-level function"
            )));
        };

        for (param_name, param_ty) in func.params() {
            if !is_supported_component_type(&param_ty) {
                return Err(LuaError::external(format!(
                    "wasm component function '{name}' has unsupported parameter type for '{param_name}'"
                )));
            }
        }

        for (index, result_ty) in func.results().enumerate() {
            if !is_supported_component_type(&result_ty) {
                return Err(LuaError::external(format!(
                    "wasm component function '{name}' has unsupported result type at index {index}"
                )));
            }
        }

        functions.push(name.to_string());

        if func.async_() {
            async_functions.push(name.to_string());
        }
    }

    Ok((Arc::new(component), functions, async_functions))
}

fn compile_core(
    engine: &wasmtime::Engine,
    data: &[u8]
) -> Result<(Arc<wasmtime::Module>, Vec<String>), LuaError> {
    let module = wasmtime::Module::new(engine, data)
        .map_err(|err| {
            LuaError::external(format!("failed to compile wasm module: {err}"))
        })?;

    if module.imports().next().is_some() {
        return Err(LuaError::external("wasm module must not have any imports"));
    }

    let mut functions = Vec::new();

    for export in module.exports() {
        let wasmtime::ExternType::Func(func_ty) = export.ty() else {
            continue;
        };

        let supported = func_ty.params()
            .chain(func_ty.results())
            .all(|ty| {
                matches!(
                    ty,
                    wasmtime::ValType::I32
                        | wasmtime::ValType::I64
                        | wasmtime::ValType::F32
                        | wasmtime::ValType::F64
                )
            });

        if !supported {
            return Err(LuaError::external(format!(
                "wasm module function '{}' has unsupported parameter or result type",
                export.name()
            )));
        }

        functions.push(export.name().to_string());
    }

    Ok((Arc::new(module), functions))
}

pub struct WasmApi {
    lua: Lua,

    wasm_load: LuaFunction,
    wasm_call: LuaFunction,
    wasm_functions: LuaFunction
}

impl WasmApi {
    pub fn new(lua: Lua) -> Result<Self, LuaError> {
        let mut config = wasmtime::Config::new();

        config.consume_fuel(true);
        config.wasm_component_model(true);
        config.wasm_component_model_async(true);
        config.concurrency_support(true);
        config.wasm_simd(false);
        config.wasm_relaxed_simd(false);
        config.wasm_gc(false);
        config.cranelift_opt_level(wasmtime::OptLevel::SpeedAndSize);

        let engine = wasmtime::Engine::new(&config)
            .map_err(|err| LuaError::external(format!("failed to create wasm engine: {err}")))?;

        Ok(Self {
            wasm_load: lua.create_function(move |_lua: &Lua, bytes: Bytes| {
                if bytes.len() > WASM_MAX_MODULE_SIZE {
                    return Err(LuaError::external("wasm module is too large"));
                }

                let data = bytes.as_slice();

                let (kind, functions, async_functions) = if data.starts_with(b"\0asm") {
                    if data.starts_with(WASM_COMPONENT_HEADER) {
                        let (component, functions, async_functions) = compile_component(&engine, data)?;

                        (WasmKind::Component(component), functions, async_functions)
                    }

                    else {
                        let (module, functions) = compile_core(&engine, data)?;

                        (WasmKind::Core(module), functions, Vec::new())
                    }
                }

                else {
                    // WAT text format: try to compile it as a component first,
                    // then fall back to a core module.
                    match compile_component(&engine, data) {
                        Ok((component, functions, async_functions)) => {
                            (WasmKind::Component(component), functions, async_functions)
                        }

                        Err(component_err) => {
                            match compile_core(&engine, data) {
                                Ok((module, functions)) => {
                                    (WasmKind::Core(module), functions, Vec::new())
                                }

                                Err(module_err) => {
                                    return Err(LuaError::external(format!(
                                        "failed to compile wasm text: component error: {component_err}; module error: {module_err}"
                                    )));
                                }
                            }
                        }
                    }
                };

                Ok(Wasm {
                    engine: engine.clone(),
                    kind,
                    functions: Arc::new(functions),
                    async_functions: Arc::new(async_functions)
                })
            })?,

            wasm_call: lua.create_function(move |lua: &Lua, (module, name, args): (Wasm, String, LuaVariadic<LuaValue>)| {
                module.call(lua, &name, args)
            })?,

            wasm_functions: lua.create_function(|lua: &Lua, module: Wasm| {
                module.functions_table(lua)
            })?,

            lua
        })
    }

    /// Create new lua table with API functions.
    pub fn create_env(&self) -> Result<LuaTable, LuaError> {
        let env = self.lua.create_table_with_capacity(0, 3)?;

        env.raw_set("load", &self.wasm_load)?;
        env.raw_set("call", &self.wasm_call)?;
        env.raw_set("functions", &self.wasm_functions)?;

        Ok(env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // (module (func (export "add") (param i32 i32) (result i32)
    //   local.get 0 local.get 1 i32.add))
    const ADD_WASM: &[u8] = &[
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x07, 0x01, 0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7f,
        0x03, 0x02, 0x01, 0x00,
        0x07, 0x07, 0x01, 0x03, 0x61, 0x64, 0x64, 0x00, 0x00,
        0x0a, 0x09, 0x01, 0x07, 0x00, 0x20, 0x00, 0x20, 0x01, 0x6a, 0x0b
    ];

    #[test]
    fn core_module_calls() -> Result<(), LuaError> {
        let lua = Lua::new();
        let api = WasmApi::new(lua.clone())?;

        lua.globals().set("wasm", api.create_env()?)?;
        lua.globals().set("wasm_bytes", lua.create_string(ADD_WASM)?)?;

        let result = lua.load(r#"
            local module = wasm.load(wasm_bytes)

            assert(module.kind == "module")
            assert(module:call("add", 2, 3) == 5)
            assert(module.add(4, 5) == 9)
            assert(module:add(6, 7) == 13)

            local functions = module:functions()

            assert(functions.add(8, 9) == 17)

            local global_functions = wasm.functions(module)

            assert(global_functions.add(10, 11) == 21)

            assert(wasm.call(module, "add", 12, 13) == 25)

            return 42
        "#).set_name("wasm_api_test").eval::<i64>()?;

        assert_eq!(result, 42);

        Ok(())
    }

    #[test]
    fn wat_module_calls() -> Result<(), LuaError> {
        let lua = Lua::new();
        let api = WasmApi::new(lua.clone())?;

        lua.globals().set("wasm", api.create_env()?)?;

        let result = lua.load(r#"
            local module = wasm.load([[
                (module
                  (func (export "add") (param i32 i32) (result i32)
                    local.get 0
                    local.get 1
                    i32.add))
            ]])

            assert(module.kind == "module")
            assert(module:call("add", 2, 3) == 5)

            local ok, err = pcall(wasm.load, "(module (func (export \"x\") (import \"env\" \"y\")))")

            assert(not ok and err ~= nil)

            return 42
        "#).set_name("wasm_wat_test").eval::<i64>()?;

        assert_eq!(result, 42);

        Ok(())
    }
}
