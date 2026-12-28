local sibling = load("sibling")
local input_module = load("input_module")

return function()
    return sibling.hash .. ":" .. input_module.hash
end
