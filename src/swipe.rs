//! Tells a sideways swipe with two fingers from ordinary scrolling.

use eframe::egui::{Event, MouseWheelSource, TouchPhase, Ui, Vec2};

use crate::keys::Command;

/// How far the fingers must travel, in points.
const FAR_ENOUGH: f32 = 60.0;
/// How much further sideways than up or down.
const SIDEWAYS: f32 = 2.0;

#[derive(Debug, Default)]
pub struct Swipe {
    travel: Vec2,
    /// One swipe counts once, however far it goes.
    is_spent: bool,
}

impl Swipe {
    pub fn finished(&mut self, ui: &Ui) -> Option<Command> {
        ui.input(|input| {
            let mut found = None;
            for event in &input.events {
                if let Event::MouseWheel {
                    delta,
                    phase,
                    source: MouseWheelSource::Trackpad,
                    ..
                } = event
                {
                    found = self.follow(*phase, *delta).or(found);
                }
            }
            found
        })
    }

    fn follow(&mut self, phase: TouchPhase, delta: Vec2) -> Option<Command> {
        if phase != TouchPhase::Move {
            *self = Self::default();
        }
        self.travel += delta;
        let Vec2 { x, y } = self.travel;
        if self.is_spent || x.abs() < FAR_ENOUGH || x.abs() < SIDEWAYS * y.abs() {
            return None;
        }
        self.is_spent = true;
        Some(if x > 0.0 {
            Command::Back
        } else {
            Command::Forward
        })
    }
}
