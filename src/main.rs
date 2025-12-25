#![cfg_attr(debug_assertions, allow(dead_code, unused_variables,))]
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
    app::create(Vectors::new(), draw)
        .update(update)
        .bind('c', Vectors::clear_screen)
        .bind('r', Vectors::reload)
        .run()
}

struct Object {
    x: f32,
    y: f32,
    color: Rgb,

    age: f32,
    max_age: f32,
}

struct Vectors {
    should_clear: bool,
    objects: Vec<Object>,
    state: vff::State,
    max_objects: usize,
    rng: fastrand::Rng,
}

fn update(t: f32, width: u32, height: u32, vectors: &mut Vectors) {
    if std::mem::take(&mut vectors.should_clear) {
        vectors.objects.clear();
    }

    vectors.state.set_size(width, height);

    let step = const { 1.0 / 60.0 };
    let field_scale = 2.0;
    let speed_scale = 100.0;

    let width = width as f32;
    let height = height as f32;
    let aspect = width / height;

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
        let nx = (obj.x / width) * 2.0 - 1.0;
        let ny = (obj.x / width) * 2.0 - 1.0;

        let x = nx * aspect * field_scale;
        let y = ny * field_scale;

        let (u, v, color) = vectors.state.update(x, y, t);

        obj.x += u * speed_scale * step;
        obj.y += v * speed_scale * step;

        if obj.x < 0.0 || obj.x > width || obj.y < 0.0 || obj.y > height {
            obj.age = obj.max_age + 1.0
        }

        obj.age += step;
        obj.color = color.into_rgb();
    }

    vectors.objects.retain(|o| o.age <= o.max_age);
}

fn draw(t: f32, vectors: &Vectors, mut buf: app::Buffer<'_>) {
    buf.fill([0; 3]);
    for (i, obj) in vectors.objects.iter().enumerate() {
        buf.put(obj.x as u32, obj.y as u32, obj.color);
    }
}

impl Vectors {
    fn new() -> Self {
        let mut this = Self {
            should_clear: true,
            objects: vec![],
            state: vff::State::new(),
            max_objects: 10000,
            rng: fastrand::Rng::new(),
        };
        // TODO not like this
        this.state.watcher.watch("demo.lua");
        this
    }

    fn clear_screen(&mut self) {
        self.should_clear = true;
    }

    fn reload(&mut self) {
        // TODO not like this
        self.state.watcher.queue("demo.lua");
    }
}
