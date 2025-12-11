local function sample(x, y, t)
    local dx = x - (WIDTH / 4)
    local dy = y - (HEIGHT / 3)

    local base = 1.0;
    local osc = math.sin(t * 1.5) * 0.5
    local mag = base + osc

    local u = dy
    local v = -dx

    local length = math.sqrt(u*u + v*v)
    if length > 0 then
        u = u / length
        v = v / length
    end

    local dampen = 0.5
    local u1 = u * mag * dampen * 250
    local v1 = v * mag * dampen * 1250

    return u1, v1
end

return {
    sample = sample,
}
