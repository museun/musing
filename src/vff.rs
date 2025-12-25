use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use mlua::{FromLua, Table};

use crate::app::Hsv;

pub struct State {
    lua: mlua::Lua,
    pub watcher: Watcher,
    functions: Vec<(PathBuf, Vff)>,
}

struct Object {
    x: u32,
    y: u32,
}

impl FromLua for Object {
    fn from_lua(value: mlua::Value, lua: &mlua::Lua) -> mlua::Result<Self> {
        Table::from_lua(value, lua).and_then(|table| {
            Ok(Self {
                x: table.get("x")?,
                y: table.get("y")?,
            })
        })
    }
}

#[derive(Debug)]
struct Vff {
    spawn: Option<mlua::Function>,
    sample: mlua::Function,
}

impl FromLua for Vff {
    fn from_lua(value: mlua::Value, lua: &mlua::Lua) -> mlua::Result<Self> {
        mlua::Table::from_lua(value, lua).and_then(|table| {
            Ok(Self {
                spawn: table.get("spawn")?,
                sample: table.get("sample")?,
            })
        })
    }
}

impl State {
    pub fn new() -> Self {
        Self {
            lua: mlua::Lua::new(),
            watcher: Watcher::new(),
            functions: vec![],
        }
    }

    pub fn set_size(&mut self, width: u32, height: u32) {
        self.lua.globals().set("WIDTH", width).unwrap();
        self.lua.globals().set("HEIGHT", height).unwrap();
    }

    pub fn update(&mut self, x: f32, y: f32, t: f32) -> (f32, f32, Hsv) {
        for file in self.watcher.new.drain() {
            eprintln!("new script: {}", file.display());
            Self::try_load(&self.lua, &mut self.functions, &file);
        }

        for file in self.watcher.changed() {
            eprintln!("changed script: {}", file.display());
            Self::try_load(&self.lua, &mut self.functions, file);
        }

        let mut u = 0.0;
        let mut v = 0.0;

        let mut color = <Option<Hsv>>::None;
        let r = (x * x + y * y).sqrt();
        let theta = f32::atan2(y, x);

        for (path, Vff { sample, .. }) in &mut self.functions {
            match sample.call::<(f32, f32, Option<Hsv>)>((x, y, t, r, theta)) {
                Ok((new_u, new_v, new_color)) => {
                    u += new_u;
                    v += new_v;
                    color = color.xor(new_color);
                }
                Err(_err) => {}
            }
        }
        (u, v, color.unwrap_or(Hsv::WHITE))
    }

    fn try_load(lua: &mlua::Lua, functions: &mut Vec<(PathBuf, Vff)>, file: &Path) {
        match Self::load(lua, file) {
            Ok(function) => {
                functions.retain(|(k, _)| k != file);
                functions.push((file.to_path_buf(), function));
            }
            Err(err) => {
                eprintln!("cannot load {file}: {err}", file = file.display())
            }
        }
    }

    fn load(lua: &mlua::Lua, file: &Path) -> mlua::Result<Vff> {
        let chunk = std::fs::read_to_string(file).map_err(mlua::Error::external)?;
        lua.load(&chunk).eval()
    }
}

pub struct Watcher {
    files: HashMap<PathBuf, SystemTime>,
    new: HashSet<PathBuf>,
    last: Instant,
    delay: Duration,
}

impl Watcher {
    fn new() -> Self {
        Self {
            files: HashMap::new(),
            new: HashSet::new(),
            last: Instant::now(),
            delay: Duration::from_millis(300),
        }
    }

    pub fn watch(&mut self, path: impl Into<PathBuf>) -> bool {
        let path: PathBuf = path.into();
        self.new.insert(path.clone());

        if let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) {
            self.files.insert(path, modified);
            return true;
        }

        self.files.insert(path, SystemTime::UNIX_EPOCH);

        false
    }

    pub fn queue(&mut self, path: impl Into<PathBuf>) {
        self.new.insert(path.into());
    }

    pub fn unwatch(&mut self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        self.new.remove(path);
        self.files.remove(path).is_some()
    }

    fn changed(&mut self) -> impl Iterator<Item = &Path> {
        let mut a = None;
        let mut b = None;

        if self.last.elapsed() > self.delay {
            a = Some(self.files.iter_mut().filter_map(|(k, v)| {
                let md = std::fs::metadata(&k).and_then(|md| md.modified()).ok()?;
                if md <= *v {
                    return None;
                }
                *v = md;
                Some(&**k)
            }));
            self.last = Instant::now();
        } else {
            b = Some(std::iter::empty())
        }

        std::iter::from_fn(move || match (&mut a, &mut b) {
            (Some(a), _) => a.next(),
            (_, Some(b)) => b.next(),
            _ => None,
        })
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
