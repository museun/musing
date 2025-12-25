#![cfg_attr(debug_assertions, allow(dead_code, unused_variables,))]
mod color;
use color::Rgb;

mod vff;

mod vectors;
pub use vectors::Vectors;

use std::time::Instant;

use eframe::{
    NativeOptions,
    egui::{CentralPanel, Color32, pos2},
};

fn main() -> anyhow::Result<()> {
    eframe::run_native(
        env!("CARGO_PKG_NAME"),
        NativeOptions::default(),
        Box::new(|cc| Ok(Box::new(App::new()))),
    )
    .map_err(|err| anyhow::anyhow!("cannot start eframe application: {err}"))
}

struct App {
    vectors: Vectors,
    start: Instant,
}

impl App {
    fn new() -> Self {
        Self {
            vectors: Vectors::new(),
            start: Instant::now(),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &eframe::egui::Context, frame: &mut eframe::Frame) {
        ctx.request_repaint();

        let rect = ctx.available_rect();
        let time = self.start.elapsed().as_secs_f32();
        self.vectors.update(time, rect.width(), rect.height());

        CentralPanel::default().show(ctx, |ui| {
            let mut painter = ui.painter();
            self.vectors.draw(&mut painter);
        });
    }
}

impl vectors::Placer for &eframe::egui::Painter {
    fn fill(&mut self, color: impl Into<Rgb>) {
        self.rect_filled(self.clip_rect(), 0.0, color.into());
    }

    fn put(&mut self, x: f32, y: f32, color: impl Into<Rgb>) {
        self.circle_filled(pos2(x, y), 1.0, color.into());
    }
}

impl From<Rgb> for Color32 {
    fn from(Rgb([r, g, b]): Rgb) -> Self {
        Color32::from_rgb(r, g, b)
    }
}
