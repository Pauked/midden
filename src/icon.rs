//! The pictures on the buttons, drawn as lines so that they match and stay
//! sharp at any size.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Folder,
    IntoFolder,
    Lens,
    ZoomIn,
    ZoomOut,
    ZoomFull,
    List,
    Pie,
    Star,
    FilledStar,
    Sliders,
    Information,
    Again,
}

/// Every icon is drawn on a square this wide.
pub const SIZE: f32 = 16.0;
const LINE: f32 = 1.3;
const GOLD: Color32 = Color32::from_rgb(255, 200, 60);

impl Icon {
    pub fn paint(self, painter: &Painter, rect: Rect, colour: Color32) {
        let pen = Pen {
            painter,
            corner: rect.min,
            stroke: Stroke::new(LINE, colour),
        };
        match self {
            Self::Folder => pen.folder(),
            Self::IntoFolder => {
                pen.folder();
                pen.lines(&[(5.0, 9.0), (10.5, 9.0)]);
                pen.lines(&[(8.5, 7.0), (10.5, 9.0), (8.5, 11.0)]);
            }
            Self::Lens => pen.lens(),
            Self::ZoomIn => {
                pen.lens();
                pen.lines(&[(4.5, 7.0), (9.5, 7.0)]);
                pen.lines(&[(7.0, 4.5), (7.0, 9.5)]);
            }
            Self::ZoomOut => {
                pen.lens();
                pen.lines(&[(4.5, 7.0), (9.5, 7.0)]);
            }
            Self::ZoomFull => {
                for (x, y) in [(2.5, 2.5), (13.5, 2.5), (13.5, 13.5), (2.5, 13.5)] {
                    let towards_middle = |at: f32| if at < 8.0 { at + 3.5 } else { at - 3.5 };
                    pen.lines(&[(towards_middle(x), y), (x, y), (x, towards_middle(y))]);
                }
            }
            Self::List => {
                for y in [4.0, 8.0, 12.0] {
                    pen.dot((2.8, y), 0.9);
                    pen.lines(&[(5.5, y), (14.0, y)]);
                }
            }
            Self::Pie => {
                pen.circle((8.0, 8.0), 6.0);
                let edge = (0..=8).map(|step| {
                    let turn = FRAC_PI_2 * step as f32 / 8.0 - FRAC_PI_2;
                    (8.0 + 6.0 * turn.cos(), 8.0 + 6.0 * turn.sin())
                });
                let slice: Vec<_> = std::iter::once((8.0, 8.0)).chain(edge).collect();
                let slice = slice.into_iter().map(|at| pen.at(at)).collect();
                painter.add(Shape::convex_polygon(slice, colour, Stroke::NONE));
            }
            Self::Star => pen.star(),
            Self::FilledStar => {
                let gold = Pen {
                    stroke: Stroke::new(LINE, GOLD),
                    ..pen
                };
                gold.fill_star();
                gold.star();
            }
            Self::Sliders => {
                for (y, knob) in [(4.0, 10.5), (8.0, 5.0), (12.0, 9.0)] {
                    pen.lines(&[(2.0, y), (knob - 1.8, y)]);
                    pen.lines(&[(knob + 1.8, y), (14.0, y)]);
                    pen.circle((knob, y), 1.8);
                }
            }
            Self::Information => {
                pen.circle((8.0, 8.0), 6.0);
                pen.dot((8.0, 5.2), 0.9);
                pen.lines(&[(8.0, 7.5), (8.0, 11.2)]);
            }
            Self::Again => {
                // Most of the way round, to the point of an arrow at the right.
                let round: Vec<_> = (0..=20)
                    .map(|step| {
                        let turn = -TAU * (0.14 + 0.78 * step as f32 / 20.0);
                        (8.0 + 5.6 * turn.cos(), 8.0 + 5.6 * turn.sin())
                    })
                    .collect();
                pen.lines(&round);
                pen.lines(&[(12.0, 0.9), (12.0, 4.4), (8.5, 4.4)]);
            }
        }
    }
}

struct Pen<'a> {
    painter: &'a Painter,
    corner: Pos2,
    stroke: Stroke,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        pos2(self.corner.x + x, self.corner.y + y)
    }

    fn lines(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter.add(Shape::line(points, self.stroke));
    }

    fn closed(&self, points: &[(f32, f32)]) {
        let points = points.iter().map(|&point| self.at(point)).collect();
        self.painter.add(Shape::closed_line(points, self.stroke));
    }

    fn circle(&self, centre: (f32, f32), radius: f32) {
        self.painter
            .circle_stroke(self.at(centre), radius, self.stroke);
    }

    fn dot(&self, centre: (f32, f32), radius: f32) {
        self.painter
            .circle_filled(self.at(centre), radius, self.stroke.color);
    }

    fn folder(&self) {
        self.closed(&[
            (1.8, 3.2),
            (6.2, 3.2),
            (7.8, 5.0),
            (14.2, 5.0),
            (14.2, 13.0),
            (1.8, 13.0),
        ]);
    }

    fn lens(&self) {
        self.circle((7.0, 7.0), 5.0);
        self.lines(&[(10.6, 10.6), (14.2, 14.2)]);
    }

    fn star(&self) {
        self.closed(&star_points());
    }

    /// In triangles from the middle, as a star isn't convex.
    fn fill_star(&self) {
        let points = star_points();
        for (index, &point) in points.iter().enumerate() {
            let next = points[(index + 1) % points.len()];
            let triangle = [(8.0, 8.4), point, next].map(|at| self.at(at)).to_vec();
            let fill = self.stroke.color;
            self.painter.add(Shape::convex_polygon(
                triangle,
                fill,
                Stroke::new(0.5, fill),
            ));
        }
    }
}

/// The points and the dips between them, from the top round.
fn star_points() -> [(f32, f32); 10] {
    std::array::from_fn(|index| {
        let radius = if index % 2 == 0 { 6.8 } else { 2.9 };
        let turn = TAU * index as f32 / 10.0 - PI / 2.0;
        (8.0 + radius * turn.cos(), 8.4 + radius * turn.sin())
    })
}
