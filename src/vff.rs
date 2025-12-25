use std::{
    iter::FusedIterator,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use mlua::{FromLua, IntoLua, Table};

use crate::color::Hsv;

struct IdGenerator;
impl IdGenerator {
    fn next() -> usize {
        thread_local! {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
        }
        COUNTER.with(|c| c.fetch_add(1, Ordering::Relaxed))
    }
}

pub struct Revision {
    source: String,
    vff: Vff,
    id: usize,
}

impl Revision {
    pub fn id(&self) -> usize {
        self.id
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    fn load_from_path(path: impl AsRef<Path>, lua: &mlua::Lua) -> mlua::Result<Self> {
        let source = std::fs::read_to_string(path).map_err(mlua::Error::external)?;
        Self::load(source, lua)
    }

    fn load(source: impl Into<String>, lua: &mlua::Lua) -> mlua::Result<Self> {
        let source = source.into();
        let vff = lua.load(&source).eval()?;
        Ok(Revision {
            source,
            vff,
            id: IdGenerator::next(),
        })
    }

    fn empty(lua: &mlua::Lua) -> Self {
        Self {
            source: String::new(),
            vff: Vff::noop(lua),
            id: IdGenerator::next(),
        }
    }

    fn rebuild(&mut self, lua: &mlua::Lua) -> mlua::Result<()> {
        self.vff = lua.load(&self.source).eval()?;
        Ok(())
    }
}

pub struct History {
    revisions: Vec<Revision>,
    cursor: usize,
}

impl History {
    fn new(revision: Revision) -> Self {
        Self {
            revisions: vec![revision],
            cursor: 0,
        }
    }

    pub fn back(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn forward(&mut self) {
        self.cursor = (self.cursor + 1).min(self.revisions.len() - 1)
    }

    pub fn current(&self) -> &Revision {
        &self.revisions[self.cursor]
    }

    pub fn current_mut(&mut self) -> &mut Revision {
        &mut self.revisions[self.cursor]
    }

    fn commit(&mut self, revision: Revision) {
        if self.cursor < self.revisions.len() - 1 {
            self.revisions[self.cursor] = revision;
            return;
        }
        self.revisions.truncate(self.cursor + 1);
        self.revisions.push(revision);
        self.cursor = self.revisions.len() - 1;
    }

    pub fn remove_current(&mut self) {
        self.remove(self.cursor);
    }

    pub fn remove(&mut self, index: usize) {
        if self.revisions.len() == 1 {
            return;
        }

        self.revisions.remove(index);
        match self.cursor {
            d if d > index => self.cursor -= 1,
            d if d == index => self.cursor = self.cursor.saturating_sub(1),
            _ => {}
        }
    }

    pub fn iter(&self) -> HistoryIter<'_> {
        HistoryIter {
            len: self.revisions.len(),
            cursor: self.cursor,
            current: 0,
            items: &self.revisions,
        }
    }
}

pub struct HistoryIter<'a> {
    len: usize,
    cursor: usize,
    current: usize,
    items: &'a [Revision],
}

impl<'a> HistoryIter<'a> {
    pub fn total(&self) -> usize {
        self.len
    }

    pub fn active(&self) -> usize {
        self.cursor
    }
}

impl<'a> Iterator for HistoryIter<'a> {
    type Item = (usize, &'a str, bool);
    fn next(&mut self) -> Option<Self::Item> {
        let item = self.items.get(self.current)?;
        let item = Some((item.id(), item.source(), self.current == self.cursor));
        self.current += 1;
        item
    }
}

impl<'a> FusedIterator for HistoryIter<'a> {}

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

impl Vff {
    fn noop(lua: &mlua::Lua) -> Self {
        let value = mlua::Function::wrap_raw(|| ())
            .into_lua(&lua)
            .expect("noop function");

        let mlua::Value::Function(sample) = value else {
            unreachable!()
        };
        Self {
            spawn: None,
            sample,
        }
    }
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

pub struct State {
    lua: mlua::Lua,
    history: History,
    path: PathBuf,
}

impl State {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();

        let lua = mlua::Lua::new();
        let revision = match Revision::load_from_path(&path, &lua) {
            Ok(revision) => revision,
            Err(err) => {
                eprintln!("cannot load script {path}: {err}", path = path.display());
                Revision::empty(&lua)
            }
        };

        let history = History::new(revision);
        Self { lua, history, path }
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    pub fn reload(&mut self) {
        match Revision::load_from_path(&self.path, &self.lua) {
            Ok(revision) => {
                eprintln!("reloaded: {path}", path = self.path.display());
                self.history.commit(revision)
            }
            Err(err) => {
                eprintln!(
                    "cannot load script {path}: {err}",
                    path = self.path.display()
                )
            }
        }
    }

    pub fn set_size(&mut self, width: f32, height: f32) {
        self.lua.globals().set("WIDTH", width).unwrap();
        self.lua.globals().set("HEIGHT", height).unwrap();
    }

    pub fn update(&mut self, x: f32, y: f32, t: f32) -> (f32, f32, Hsv) {
        let r = (x * x + y * y).sqrt();
        let a = f32::atan2(y, x);

        let Revision {
            vff: Vff { sample, .. },
            ..
        } = self.history.current_mut();

        match sample.call::<(f32, f32, Option<Hsv>)>((x, y, t, r, a)) {
            Ok((u, v, color)) => (u, v, color.unwrap_or(Hsv::WHITE)),
            Err(err) => (0.0, 0.0, Hsv::WHITE),
        }
    }
}
