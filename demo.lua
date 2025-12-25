local function sign(t)
    return t / (math.abs(t) + 1e-6)
end

local function sample(x, y, t, r, theta, ...)
    local a = math.sin(x+y+t)
    local vx = -y * a
    local vy = x * a

    local h = a * 0.5 + 0.5
    local s = 0.3
    local v = 1.0

    return vx, vy, { h, s, v }
end

return {
    sample = sample,
}
