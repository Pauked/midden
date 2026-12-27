//! The app's icon, a small map of a disk, drawn so that there is no picture to
//! keep by hand.

/// Each pixel is the average of this many squared.
const SAMPLES: u32 = 4;
/// Apple's grid: the shape fills the middle 824 of 1024, to line up in the Dock.
const BODY: f32 = 824.0 / 1024.0;

type Colour = [f32; 3];
const LINE: Colour = [16.0, 16.0, 18.0];
const RED: Colour = [255.0, 127.0, 127.0];
const ORANGE: Colour = [255.0, 191.0, 127.0];
const YELLOW: Colour = [255.0, 255.0, 0.0];
const GREEN: Colour = [127.0, 255.0, 127.0];
const CYAN: Colour = [127.0, 255.0, 255.0];
const VIOLET: Colour = [191.0, 191.0, 255.0];

/// Left, top, right and bottom, across a body of 100 by 100.
struct Block([f32; 4], Colour);

/// Few and large, to read in the Dock's smallest size. Later ones are on top.
const BLOCKS: [Block; 8] = [
    Block([0.0, 0.0, 58.0, 62.0], YELLOW),
    Block([7.0, 17.0, 51.0, 55.0], CYAN),
    Block([58.0, 0.0, 100.0, 38.0], RED),
    Block([58.0, 38.0, 100.0, 100.0], GREEN),
    Block([65.0, 54.0, 93.0, 74.0], VIOLET),
    Block([65.0, 74.0, 93.0, 92.0], VIOLET),
    Block([0.0, 62.0, 34.0, 100.0], ORANGE),
    Block([34.0, 62.0, 58.0, 100.0], VIOLET),
];
const LINE_WIDTH: f32 = 1.4;
const BEVEL: f32 = 2.2;

/// `size` pixels square, as red, green, blue and alpha for each.
#[must_use]
pub fn draw(size: u32) -> Vec<u8> {
    let pixel = move |x: u32, y: u32| {
        let samples = (0..SAMPLES).flat_map(|down| (0..SAMPLES).map(move |across| (across, down)));
        let inside: Vec<Colour> = samples
            .filter_map(|(across, down)| {
                let place = |pixel: u32, sample: u32| {
                    let place = pixel as f32 + (sample as f32 + 0.5) / SAMPLES as f32;
                    ((place / size as f32 - 0.5) / BODY + 0.5) * 100.0
                };
                colour_at(place(x, across), place(y, down))
            })
            .collect();
        let count = inside.len() as f32;
        let mean = |channel: usize| {
            let sum: f32 = inside.iter().map(|colour| colour[channel]).sum();
            (sum / count.max(1.0)).round() as u8
        };
        let alpha = (count / (SAMPLES * SAMPLES) as f32 * 255.0).round() as u8;
        [mean(0), mean(1), mean(2), alpha]
    };
    let rows = 0..size;
    rows.flat_map(|y| (0..size).flat_map(move |x| pixel(x, y)))
        .collect()
}

/// `None` outside the soft-cornered square that Mac icons use.
fn colour_at(x: f32, y: f32) -> Option<Colour> {
    let corner = |place: f32| (place / 50.0 - 1.0).abs().powi(5);
    let edge = corner(x) + corner(y);
    if edge > 1.0 {
        return None;
    }
    let block = BLOCKS
        .iter()
        .rev()
        .find(|Block([left, top, right, bottom], _)| {
            (*left..*right).contains(&x) && (*top..*bottom).contains(&y)
        });
    let Some(Block([left, top, right, bottom], colour)) = block else {
        return Some(LINE);
    };
    let light = (x - left).min(y - top);
    let dark = (right - x).min(bottom - y);
    if edge > 0.9 || light.min(dark) < LINE_WIDTH {
        return Some(LINE);
    }
    // Lit from the top left, as in the app.
    let shade = |target: f32, amount: f32| colour.map(|c| c + (target - c) * amount);
    Some(if light < LINE_WIDTH + BEVEL && light <= dark {
        shade(255.0, 0.6)
    } else if dark < LINE_WIDTH + BEVEL {
        shade(0.0, 0.3)
    } else {
        *colour
    })
}
