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

use std::collections::HashMap;

use mlua::prelude::*;

use protox::file::{File, FileResolver};
use prost_reflect::{
    DescriptorPool, DynamicMessage, MapKey, ReflectMessage,
    Value as ProtobufValue, Kind
};
use prost_reflect::prost_types::FileDescriptorSet;
use protox::prost::Message;

use super::bytes::Bytes;

/// Create `DescriptorPool` from a given `.proto` file schema.
fn create_pool(schema: String) -> Result<DescriptorPool, protox::Error> {
    struct StringResolver(String);

    impl FileResolver for StringResolver {
        fn open_file(&self, name: &str) -> Result<File, protox::Error> {
            if name == "schema.proto" {
                File::from_source(name, &self.0)
            } else {
                Err(protox::Error::file_not_found(name))
            }
        }
    }

    let fds: FileDescriptorSet = protox::Compiler::with_file_resolver(StringResolver(schema))
        .include_imports(true)
        .open_file("schema.proto")?
        .file_descriptor_set();

    DescriptorPool::from_file_descriptor_set(fds)
        .map_err(|err| protox::Error::new(err.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProtobufField {
    /// Single `Kind` value.
    Single(Kind),

    /// List of `Kind` values (`Vec<Kind>`). It should be impossible to have
    /// nested lists or maps according to the protobuf standard.
    List(Kind),

    /// Map of `Kind` values (`HashMap<MapKey, Kind>`). It should be impossible
    /// to have nested lists or maps according to the protobuf standard.
    Map {
        key: Kind,
        value: Kind
    }
}

impl ProtobufField {
    #[inline]
    pub const fn kind(&self) -> &Kind {
        match self {
            Self::Single(kind) |
            Self::List(kind) => kind,
            Self::Map { value, .. } => value
        }
    }
}

fn protobuf_field(field: &prost_reflect::FieldDescriptor) -> ProtobufField {
    if field.is_list() {
        ProtobufField::List(field.kind())
    }

    else if field.is_map() {
        if let Kind::Message(entry) = field.kind() {
            ProtobufField::Map {
                key: entry.map_entry_key_field().kind(),
                value: entry.map_entry_value_field().kind()
            }
        }

        else {
            ProtobufField::Single(field.kind())
        }
    }

    else {
        ProtobufField::Single(field.kind())
    }
}

fn lua_to_protobuf_map_key(
    key: LuaValue,
    kind: &Kind
) -> Result<MapKey, LuaError> {
    let key = match kind {
        Kind::String => match key {
            LuaValue::String(value) => MapKey::String(value.to_string_lossy().to_string()),
            _ => return Err(LuaError::external("invalid protobuf map key"))
        },

        Kind::Bool => match key {
            LuaValue::Boolean(value) => MapKey::Bool(value),
            _ => return Err(LuaError::external("invalid protobuf map key"))
        },

        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 |
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => match key {
            LuaValue::Integer(value) => MapKey::I64(value),
            LuaValue::Number(value) => MapKey::I64(value as i64),
            _ => return Err(LuaError::external("invalid protobuf map key"))
        },

        Kind::Uint32 | Kind::Fixed32 => match key {
            LuaValue::Integer(value) => MapKey::U32(value as u32),
            LuaValue::Number(value) => MapKey::U32(value as u32),
            _ => return Err(LuaError::external("invalid protobuf map key"))
        },

        Kind::Uint64 | Kind::Fixed64 => match key {
            LuaValue::Integer(value) => MapKey::U64(value as u64),
            LuaValue::Number(value) => MapKey::U64(value as u64),
            _ => return Err(LuaError::external("invalid protobuf map key"))
        },

        _ => return Err(LuaError::external("invalid protobuf map key type"))
    };

    Ok(key)
}

fn lua_to_protobuf_value(
    value: LuaValue,
    field: Option<&ProtobufField>
) -> Result<ProtobufValue, LuaError> {
    match value {
        LuaValue::String(value) => {
            if let Some(Kind::Enum(kind)) = field.map(|field| field.kind()) {
                for variant in kind.values() {
                    if variant.name() == value.to_string_lossy() {
                        return Ok(ProtobufValue::EnumNumber(variant.number()));
                    }
                }

                Err(LuaError::external("invalid enum variant"))
            }

            else {
                Ok(ProtobufValue::String(value.to_string_lossy().to_string()))
            }
        }

        LuaValue::Number(value) => {
            match field.map(|field| field.kind()) {
                Some(Kind::Int32)    => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Int64)    => Ok(ProtobufValue::I64(value as i64)),
                Some(Kind::Uint32)   => Ok(ProtobufValue::U32(value as u32)),
                Some(Kind::Uint64)   => Ok(ProtobufValue::U64(value as u64)),
                Some(Kind::Sint32)   => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Sint64)   => Ok(ProtobufValue::I64(value as i64)),
                Some(Kind::Fixed32)  => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Sfixed32) => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Fixed64)  => Ok(ProtobufValue::I64(value as i64)),
                Some(Kind::Sfixed64) => Ok(ProtobufValue::I64(value as i64)),
                Some(Kind::Float)    => Ok(ProtobufValue::F32(value as f32)),
                Some(Kind::Double)   => Ok(ProtobufValue::F64(value)),

                Some(Kind::Enum(_)) => Ok(ProtobufValue::EnumNumber(value as i32)),

                _ => {
                    if value.is_finite() && (value as f32 as f64) == value {
                        Ok(ProtobufValue::F32(value as f32))
                    } else {
                        Ok(ProtobufValue::F64(value))
                    }
                }
            }
        }

        LuaValue::Integer(value) => {
            match field.map(|field| field.kind()) {
                Some(Kind::Int32)    => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Int64)    => Ok(ProtobufValue::I64(value)),
                Some(Kind::Uint32)   => Ok(ProtobufValue::U32(value as u32)),
                Some(Kind::Uint64)   => Ok(ProtobufValue::U64(value as u64)),
                Some(Kind::Sint32)   => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Sint64)   => Ok(ProtobufValue::I64(value)),
                Some(Kind::Fixed32)  => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Sfixed32) => Ok(ProtobufValue::I32(value as i32)),
                Some(Kind::Fixed64)  => Ok(ProtobufValue::I64(value)),
                Some(Kind::Sfixed64) => Ok(ProtobufValue::I64(value)),
                Some(Kind::Float)    => Ok(ProtobufValue::F32(value as f32)),
                Some(Kind::Double)   => Ok(ProtobufValue::F64(value as f64)),

                Some(Kind::Enum(_)) => Ok(ProtobufValue::EnumNumber(value as i32)),

                _ => {
                    if value.abs() <= i32::MAX as i64 {
                        Ok(ProtobufValue::I32(value as i32))
                    } else {
                        Ok(ProtobufValue::I64(value))
                    }
                }
            }
        }

        LuaValue::Boolean(value) => Ok(ProtobufValue::Bool(value)),

        LuaValue::Table(values) => {
            match field {
                Some(ProtobufField::Map { key, value }) => {
                    let mut map = HashMap::with_capacity(values.raw_len());

                    for pair in values.pairs::<LuaValue, LuaValue>() {
                        let (map_key, map_value) = pair?;

                        let map_key = lua_to_protobuf_map_key(map_key, key)?;

                        let map_value = lua_to_protobuf_value(
                            map_value,
                            Some(&ProtobufField::Single(value.clone()))
                        )?;

                        map.insert(map_key, map_value);
                    }

                    Ok(ProtobufValue::Map(map))
                }

                Some(ProtobufField::Single(Kind::Message(message))) => {
                    let message = DynamicMessage::new(message.clone());

                    Ok(ProtobufValue::Message(protobuf_encode(message, values)?))
                }

                Some(ProtobufField::List(Kind::Message(message))) => {
                    let message = DynamicMessage::new(message.clone());

                    let mut list = Vec::with_capacity(values.raw_len());

                    for value in values.sequence_values::<LuaTable>() {
                        let value = protobuf_encode(message.clone(), value?)?;

                        list.push(ProtobufValue::Message(value));
                    }

                    Ok(ProtobufValue::List(list))
                }

                _ => {
                    let total_len = values.pairs::<LuaValue, LuaValue>().count();
                    let sequence_len = values.sequence_values::<LuaValue>().count();

                    if total_len == sequence_len {
                        let mut list = Vec::with_capacity(total_len);

                        for value in values.sequence_values::<LuaValue>() {
                            list.push(lua_to_protobuf_value(value?, field)?);
                        }

                        Ok(ProtobufValue::List(list))
                    }

                    else {
                        let mut map = HashMap::with_capacity(total_len);

                        for pair in values.pairs::<LuaValue, LuaValue>() {
                            let (key, value) = pair?;

                            let key = match key {
                                LuaValue::String(value)  => MapKey::String(value.to_string_lossy().to_string()),
                                LuaValue::Number(value)  => MapKey::I64(value as i64),
                                LuaValue::Integer(value) => MapKey::I64(value),
                                LuaValue::Boolean(value) => MapKey::Bool(value),

                                _ => return Err(LuaError::external("invalid protobuf map key")
                                    .context(format!("{key:#?}")))
                            };

                            map.insert(key, lua_to_protobuf_value(value, field)?);
                        }

                        Ok(ProtobufValue::Map(map))
                    }
                }
            }
        }

        LuaValue::Function(function) => lua_to_protobuf_value(function.call::<LuaValue>(())?, field),

        LuaValue::UserData(ref object) if object.type_name()?.as_bytes() == b"Bytes" => {
            let bytes = object.call_method::<Vec<u8>>("as_table", ())?;

            Ok(ProtobufValue::Bytes(bytes.into()))
        }

        _ => Err(LuaError::external("can't coerce lua value to a protobuf value")
            .context(format!("{value:#?}")))
    }
}

fn protobuf_to_lua_value(
    lua: &Lua,
    value: &ProtobufValue,
    field: &ProtobufField
) -> Result<LuaValue, LuaError> {
    match value {
        ProtobufValue::String(value) => Ok(LuaValue::String(lua.create_string(value)?)),
        ProtobufValue::I32(value)    => Ok(LuaValue::Integer(*value as i64)),
        ProtobufValue::I64(value)    => Ok(LuaValue::Integer(*value)),
        ProtobufValue::U32(value)    => Ok(LuaValue::Integer(*value as i64)),
        ProtobufValue::U64(value)    => Ok(LuaValue::Integer(*value as i64)),
        ProtobufValue::F32(value)    => Ok(LuaValue::Number(*value as f64)),
        ProtobufValue::F64(value)    => Ok(LuaValue::Number(*value)),
        ProtobufValue::Bool(value)   => Ok(LuaValue::Boolean(*value)),

        ProtobufValue::List(values) => {
            let list = lua.create_table_with_capacity(values.len(), 0)?;

            for value in values {
                list.raw_push(protobuf_to_lua_value(lua, value, field)?)?;
            }

            Ok(LuaValue::Table(list))
        }

        ProtobufValue::Map(values) => {
            let list = lua.create_table_with_capacity(0, values.len())?;

            for (key, value) in values {
                let key = match key {
                    MapKey::String(value) => LuaValue::String(lua.create_string(value)?),
                    MapKey::I32(value)    => LuaValue::Integer(*value as i64),
                    MapKey::I64(value)    => LuaValue::Integer(*value),
                    MapKey::U32(value)    => LuaValue::Integer(*value as i64),
                    MapKey::U64(value)    => LuaValue::Integer(*value as i64),
                    MapKey::Bool(value)   => LuaValue::Boolean(*value)
                };

                list.raw_set(key, protobuf_to_lua_value(lua, value, field)?)?;
            }

            Ok(LuaValue::Table(list))
        }

        ProtobufValue::Bytes(bytes) => {
            let bytes = Bytes::new(bytes.to_vec().into_boxed_slice());

            Ok(LuaValue::UserData(lua.create_userdata(bytes)?))
        }

        ProtobufValue::EnumNumber(value) => {
            if let Some(kind) = field.kind().as_enum() {
                for variant in kind.values() {
                    if variant.number() == *value {
                        return Ok(LuaValue::String(lua.create_string(variant.name())?));
                    }
                }

                Ok(LuaValue::Integer(*value as i64))
            }

            else {
                Ok(LuaValue::Integer(*value as i64))
            }
        }

        ProtobufValue::Message(message) => {
            Ok(LuaValue::Table(protobuf_decode(lua, message.clone())?))
        }
    }
}

/// Encode given protobuf `DynamicMessage` with values stored in the given
/// lua table.
fn protobuf_encode(
    mut message: DynamicMessage,
    values: LuaTable
) -> Result<DynamicMessage, LuaError> {
    for pair in values.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair?;

        if !value.is_nil() && !value.is_null() {
            match name {
                LuaValue::Integer(index) => {
                    let field = message.descriptor()
                        .get_field(index as u32)
                        .map(|field| Some(protobuf_field(&field)))
                        .unwrap_or(None);

                    let value = lua_to_protobuf_value(value, field.as_ref())?;

                    message.try_set_field_by_number(index as u32, value)
                        .map_err(LuaError::external)?;
                }

                LuaValue::String(name) => {
                    let field = message.descriptor()
                        .get_field_by_name(&name.to_string_lossy())
                        .map(|field| Some(protobuf_field(&field)))
                        .unwrap_or(None);

                    let value = lua_to_protobuf_value(value, field.as_ref())?;

                    message.try_set_field_by_name(&name.to_string_lossy(), value)
                        .map_err(LuaError::external)?;
                }

                _ => return Err(LuaError::external("invalid protobuf values index type")
                    .context(format!("{name:#?}")))
            }
        }
    }

    Ok(message)
}

/// Decode given protobuf `DynamicMessage` into a lua table values.
fn protobuf_decode(
    lua: &Lua,
    message: DynamicMessage
) -> Result<LuaTable, LuaError> {
    let len = message.fields().count();

    let values = lua.create_table_with_capacity(0, len)?;

    let mut names = HashMap::with_capacity(len);

    for (field, value) in message.fields() {
        let field_kind = protobuf_field(&field);

        let value = protobuf_to_lua_value(lua, value, &field_kind)?;

        values.raw_set(field.name(), &value)?;
        names.insert(field.number(), field.name().to_string());
    }

    // Allow reading values by both names and field numbers.
    let metatable = lua.create_table_with_capacity(0, 1)?;

    metatable.raw_set("__index", lua.create_function(move |_lua: &Lua, (values, key): (LuaTable, LuaValue)| {
        match key {
            LuaValue::String(name) => values.raw_get(name),

            LuaValue::Integer(number) => {
                let Ok(number) = u32::try_from(number) else {
                    return Ok(LuaValue::Nil);
                };

                let Some(name) = names.get(&number) else {
                    return Ok(LuaValue::Nil);
                };

                values.raw_get(name.as_str())
            }

            _ => Ok(LuaValue::Nil)
        }
    })?)?;

    values.set_metatable(Some(metatable))?;

    Ok(values)
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Protobuf(DescriptorPool);

impl FromLua for Protobuf {
    fn from_lua(value: LuaValue, _lua: &Lua) -> LuaResult<Self> {
        match value {
            LuaValue::String(str) => {
                let mut protobuf = Protobuf::default();

                protobuf.decode_file_descriptor_set(str.to_string_lossy().as_bytes())
                    .map_err(LuaError::external)?;

                Ok(protobuf)
            }

            LuaValue::Table(table) => {
                let bytes = table.sequence_values::<u8>()
                    .collect::<Result<Vec<u8>, LuaError>>()?;

                let mut protobuf = Protobuf::default();

                protobuf.decode_file_descriptor_set(bytes.as_slice())
                    .map_err(LuaError::external)?;

                Ok(protobuf)
            }

            LuaValue::UserData(object) if object.type_name()?.as_bytes() == b"Bytes" => {
                let table = object.call_method::<LuaTable>("as_table", ())?;

                let bytes = table.sequence_values::<u8>()
                    .collect::<Result<Vec<u8>, LuaError>>()?;

                let mut protobuf = Protobuf::default();

                protobuf.decode_file_descriptor_set(bytes.as_slice())
                    .map_err(LuaError::external)?;

                Ok(protobuf)
            }

            LuaValue::UserData(object) if object.type_name()?.as_bytes() == b"Protobuf" => {
                let bytes = object.call_method::<Bytes>("as_bytes", ())?;

                let mut protobuf = Protobuf::default();

                protobuf.decode_file_descriptor_set(bytes.as_slice())
                    .map_err(LuaError::external)?;

                Ok(protobuf)
            }

            _ => Err(LuaError::external("can't convert value into Bytes type"))
        }
    }
}

impl LuaUserData for Protobuf {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_function("create", |lua: &Lua, schema: String| {
            let pool = create_pool(schema)
                .map_err(LuaError::external)?;

            Self::from(pool).into_lua(lua)
        });

        methods.add_method("messages", |_lua: &Lua, schema: &Self, ()| {
            Ok(schema.all_messages()
                .map(|message| message.name().to_string())
                .collect::<Vec<String>>())
        });

        methods.add_method("encode", |_lua: &Lua, schema: &Self, (message, values): (String, LuaTable)| {
            let Some(message) = schema.get_message_by_name(&message) else {
                return Err(LuaError::external("no such message"));
            };

            let message = DynamicMessage::new(message);

            let message = protobuf_encode(message, values)?
                .encode_to_vec()
                .into_boxed_slice();

            Ok(Bytes::new(message))
        });

        methods.add_method("decode", |lua: &Lua, schema: &Self, (message, value): (String, Bytes)| {
            let Some(message) = schema.get_message_by_name(&message) else {
                return Err(LuaError::external("no such message"));
            };

            let message = DynamicMessage::decode(message, value.as_slice())
                .map_err(LuaError::external)?;

            protobuf_decode(lua, message)
        });

        methods.add_method("as_bytes", |_lua: &Lua, protobuf: &Self, ()| {
            Ok(Bytes::new(protobuf.encode_to_vec().into_boxed_slice()))
        });

        methods.add_function("from_bytes", |_lua: &Lua, schema: Bytes| {
            let mut protobuf = Protobuf::default();

            protobuf.decode_file_descriptor_set(schema.as_slice())
                .map_err(LuaError::external)?;

            Ok(protobuf)
        });
    }
}

impl From<DescriptorPool> for Protobuf {
    #[inline(always)]
    fn from(value: DescriptorPool) -> Self {
        Self(value)
    }
}

impl From<Protobuf> for DescriptorPool {
    #[inline(always)]
    fn from(value: Protobuf) -> Self {
        value.0
    }
}

impl AsRef<Protobuf> for Protobuf {
    #[inline(always)]
    fn as_ref(&self) -> &Protobuf {
        self
    }
}

impl std::ops::Deref for Protobuf {
    type Target = DescriptorPool;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Protobuf {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub struct ProtobufApi {
    lua: Lua,

    protobuf_create: LuaFunction,
    protobuf_messages: LuaFunction,
    protobuf_encode: LuaFunction,
    protobuf_decode: LuaFunction
}

impl ProtobufApi {
    pub fn new(lua: Lua) -> Result<Self, LuaError> {
        Ok(Self {
            protobuf_create: lua.create_function(move |lua: &Lua, schema: String| {
                let pool = create_pool(schema)
                    .map_err(LuaError::external)?;

                Protobuf::from(pool)
                    .into_lua(lua)
            })?,

            protobuf_messages: lua.create_function(move |_lua: &Lua, schema: Protobuf| {
                Ok(schema.all_messages()
                    .map(|message| message.name().to_string())
                    .collect::<Vec<String>>())
            })?,

            protobuf_encode: lua.create_function(move |_lua: &Lua, (schema, message, values): (Protobuf, String, LuaTable)| {
                let Some(message) = schema.get_message_by_name(&message) else {
                    return Err(LuaError::external("no such message"));
                };

                let message = DynamicMessage::new(message);

                let message = protobuf_encode(message, values)?
                    .encode_to_vec()
                    .into_boxed_slice();

                Ok(Bytes::new(message))
            })?,

            protobuf_decode: lua.create_function(move |lua: &Lua, (schema, message, value): (Protobuf, String, Bytes)| {
                let Some(message) = schema.get_message_by_name(&message) else {
                    return Err(LuaError::external("no such message"));
                };

                let message = DynamicMessage::decode(message, value.as_slice())
                    .map_err(LuaError::external)?;

                protobuf_decode(lua, message)
            })?,

            lua
        })
    }

    /// Create new lua table with API functions.
    pub fn create_env(&self) -> Result<LuaTable, LuaError> {
        let env = self.lua.create_table_with_capacity(0, 4)?;

        env.raw_set("create", &self.protobuf_create)?;
        env.raw_set("messages", &self.protobuf_messages)?;
        env.raw_set("encode", &self.protobuf_encode)?;
        env.raw_set("decode", &self.protobuf_decode)?;

        Ok(env)
    }
}
