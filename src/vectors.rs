use core::f32;

use crate::{
    color::Rgb,
    vff::{self, History, HistoryIter},
};

trait RngExt {
    fn range(&mut self, start: f32, end: f32) -> f32;
}

impl RngExt for fastrand::Rng {
    fn range(&mut self, start: f32, end: f32) -> f32 {
        self.f32() * (end - start) + start
    }
}

struct Object {
    x: f32,
    y: f32,
    color: Rgb,

    age: f32,
    max_age: f32,
}

pub struct Vectors {
    objects: Vec<Object>,
    state: vff::State,
    max_objects: usize,
    rng: fastrand::Rng,
}

impl Vectors {
    pub fn new() -> Self {
        Self {
            objects: vec![],
            state: vff::State::new("demo.lua"),
            max_objects: 10000,
            rng: fastrand::Rng::new(),
        }
    }

    pub fn update(&mut self, t: f32, width: f32, height: f32) {
        self.state.set_size(width, height);

        let step = const { 1.0 / 60.0 };
        let field_scale = 5.0;
        let speed_scale = 10.0;

        let aspect = width / height;

        if self.objects.len() < self.max_objects {
            let count = self.max_objects - self.objects.len();
            for _ in 0..count.min(50) {
                self.objects.push(Object {
                    x: self.rng.range(0.0, width as f32),
                    y: self.rng.range(0.0, height as f32),
                    color: [0xFF; 3].into(),
                    age: 0.0,
                    max_age: self.rng.range(3.0, 8.0),
                });
            }
        }

        for obj in &mut self.objects {
            let nx = (obj.x / width) * 2.0 - 1.0;
            let ny = (obj.y / height) * 2.0 - 1.0;

            let x = nx * aspect * field_scale;
            let y = ny * field_scale;

            let (u, v, color) = self.state.update(x, y, t);

            obj.x += u * speed_scale * step;
            obj.y += v * speed_scale * step;

            // obj.x = obj.x.rem_euclid(width);
            // obj.y = obj.y.rem_euclid(height);

            if obj.x < 0.0 || obj.x > width || obj.y < 0.0 || obj.y > height {
                obj.age = obj.max_age + 1.0
            }

            obj.age += step;
            obj.color = color.into_rgb();
        }

        self.objects.retain(|o| o.age <= o.max_age);
    }

    pub fn draw(&self, placer: &mut impl Placer) {
        // placer.fill([0; 3]);
        for obj in &self.objects {
            placer.put(obj.x, obj.y, obj.color);
        }
    }

    pub fn reload(&mut self) {
        self.state.reload();
    }

    pub fn history(&mut self) -> &mut History {
        self.state.history_mut()
    }

    pub fn revisions(&self) -> HistoryIter<'_> {
        self.state.history().iter()
    }
}

pub trait Placer {
    fn fill(&mut self, color: impl Into<Rgb>);
    fn put(&mut self, x: f32, y: f32, color: impl Into<Rgb>);
}
