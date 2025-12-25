#![cfg_attr(debug_assertions, allow(dead_code, unused_variables,))]
mod color;
use color::Rgb;

mod vff;

mod vectors;
pub use vectors::Vectors;

use std::time::Instant;

use eframe::{
    NativeOptions,
    egui::{CentralPanel, Color32, InputState, Key, ScrollArea, WidgetText, Window, pos2},
};

use crate::vff::HistoryIter;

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

        ctx.input(|state| {
            handle_key_press(state, &mut self.vectors);
        });

        Window::new("History").show(ctx, |ui| {
            HistoryView::new(self.vectors.revisions()).show(ui);
        });

        CentralPanel::default().show(ctx, |ui| {
            self.vectors.draw(&mut ui.painter());
        });
    }
}

fn handle_key_press(state: &InputState, vectors: &mut Vectors) {
    if state.key_pressed(Key::R) {
        eprintln!("trying to reload");
        vectors.reload();
    }

    if state.key_pressed(Key::ArrowUp) {
        vectors.history().back();
    }

    if state.key_pressed(Key::ArrowDown) {
        vectors.history().forward();
    }

    if state.key_pressed(Key::Delete) {
        vectors.history().remove_current();
    }
}

impl vectors::Placer for &eframe::egui::Painter {
    fn fill(&mut self, color: impl Into<Rgb>) {
        self.rect_filled(self.clip_rect(), 0.0, color.into());
    }

    fn put(&mut self, x: f32, y: f32, color: impl Into<Rgb>) {
        let pos = pos2(x, y);
        // if self.clip_rect().contains(pos) {
        self.circle_filled(pos, 2.0, color.into());
        // }
    }
}

impl From<Rgb> for Color32 {
    fn from(Rgb([r, g, b]): Rgb) -> Self {
        Color32::from_rgb(r, g, b)
    }
}

struct HistoryView<'a> {
    iter: HistoryIter<'a>,
}

impl<'a> HistoryView<'a> {
    fn new(iter: HistoryIter<'a>) -> Self {
        Self { iter }
    }

    fn show(self, ui: &mut eframe::egui::Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            for (id, source, is_active) in self.iter {
                let mut text = WidgetText::from(format!("revision #{id}"));
                if is_active {
                    text = text.strong()
                };

                ui.collapsing(text, |ui| {
                    ui.monospace(source);
                });
            }
        });
    }
}
