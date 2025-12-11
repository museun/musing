#![cfg_attr(debug_assertions, allow(dead_code, unused_variables,))]

use std::vec;

mod app;
use crate::app::Rgb;

mod vff;

trait RngExt {
    fn range(&mut self, start: f32, end: f32) -> f32;
}

impl RngExt for fastrand::Rng {
    fn range(&mut self, start: f32, end: f32) -> f32 {
        self.f32() * (end - start) + start
    }
}

fn main() -> anyhow::Result<()> {
    app::create(Vectors::new(), draw).update(update).run()
}

struct Object {
    x: f32,
    y: f32,
    color: Rgb,

    age: f32,
    max_age: f32,
}

struct Vectors {
    objects: Vec<Object>,
    state: vff::State,
    max_objects: usize,
    rng: fastrand::Rng,
}

fn update(t: f32, width: u32, height: u32, vectors: &mut Vectors) {
    vectors.state.set_size(width, height);

    let step = const { 1.0 / 60.0 };

    if vectors.objects.len() < vectors.max_objects {
        let count = vectors.max_objects - vectors.objects.len();
        for _ in 0..count.min(50) {
            vectors.objects.push(Object {
                x: vectors.rng.range(0.0, width as f32),
                y: vectors.rng.range(0.0, height as f32),
                color: [0xFF; 3].into(),
                age: 0.0,
                max_age: vectors.rng.range(3.0, 8.0),
            });
        }
    }

    for obj in &mut vectors.objects {
        let (u, v) = vectors.state.update(obj.x, obj.y, t);
        obj.x += u * step;
        obj.y += v * step;
        obj.age += step;
    }

    vectors.objects.retain(|o| o.age <= o.max_age);
}

fn draw(t: f32, vectors: &Vectors, mut buf: app::Buffer<'_>) {
    buf.fill([0; 3]);
    for obj in &vectors.objects {
        if obj.x < 0.0 || obj.x > buf.width as f32 || obj.y < 0.0 || obj.y > buf.height as f32 {
            continue;
        }
        buf.put(obj.x as u32, obj.y as u32, obj.color);
    }
}

impl Vectors {
    fn new() -> Self {
        let mut this = Self {
            objects: vec![],
            state: vff::State::new(),
            max_objects: 10000,
            rng: fastrand::Rng::new(),
        };
        this.state.watcher.watch("demo.lua");
        this
    }
}
