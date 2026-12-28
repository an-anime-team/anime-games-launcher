local nested = import("nested")
local data_path = import("nested/data")
local nested_module = import("nested/module")

return function()
    local data = str.from_bytes(fs.read_file(data_path):await())

    return data .. ":" .. nested_module .. ":" .. nested.module
end
