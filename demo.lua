local function sample(x, y, t, r, theta, ...)
    local vx = -y + math.cos(theta + t)
    local vy = x + math.sin(theta + t)

    local h = ((theta / (2 * math.pi)) + 0.5)
    local s =  math.min(1.0, r * 0.4)
    local v = math.min(1.0, r * 0.7)

    return vx, vy, { h, s, v }
end

return {
    sample = sample,
}
