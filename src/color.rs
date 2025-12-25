#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub const WHITE: Self = Self {
        h: 0.0,
        s: 0.0,
        v: 1.0,
    };

    pub const BLACK: Self = Self {
        h: 0.0,
        s: 0.0,
        v: 0.0,
    };

    pub fn into_rgb(self) -> Rgb {
        let Self { h, s, v } = self;
        let h = (h * 360.0).rem_euclid(360.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r0, g0, b0) = match h {
            0.0..60.0 => (c, x, 0.0),
            60.0..120.0 => (x, c, 0.0),
            120.0..180.0 => (0.0, c, x),
            180.0..240.0 => (0.0, x, c),
            240.0..300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        let map = |c: f32| ((c + m) * 255.0).round() as u8;
        Rgb([map(r0), map(g0), map(b0)])
    }
}

impl mlua::FromLua for Hsv {
    fn from_lua(value: mlua::Value, lua: &mlua::Lua) -> mlua::Result<Self> {
        mlua::Table::from_lua(value, lua).and_then(|table| {
            Ok(Self {
                h: table.get("h").or_else(|_| table.get(1))?,
                s: table.get("s").or_else(|_| table.get(2))?,
                v: table.get("v").or_else(|_| table.get(3))?,
            })
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rgb(pub [u8; 3]);

impl From<(u8, u8, u8)> for Rgb {
    fn from((r, g, b): (u8, u8, u8)) -> Self {
        Self([r, g, b])
    }
}

impl From<[u8; 3]> for Rgb {
    fn from([r, g, b]: [u8; 3]) -> Self {
        Self([r, g, b])
    }
}
