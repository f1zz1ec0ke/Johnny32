//! The picture at the size of the screen.
//!
//! 640x480 rarely goes into a screen a whole number of times: 1080 lines are
//! two and a quarter times 480. Repeating dots to fill the gap makes some
//! wider than others, and the sea and the sand, which are chequered dots of
//! two colours, come out with a grid over them.
//!
//! So each pixel of the screen gets the colours of the dots it covers, each by
//! how much of the pixel it has. A pixel inside a dot has the dot's own colour.
//! Only those on the line between two dots are a mixture, and every dot is the
//! same size.
//!
//! How to mix two colours matters more than it looks. Half of 0 and half of 255
//! as numbers is 128, which on a screen is a fifth of the light and not half, so
//! the mixtures are too dark and make a grid of their own. Mixing the light is
//! right for dots too small to see, and wrong for dots that can be seen. At 1080
//! lines they are in between, and so is `CURVE`: by a rough model of the eye it
//! leaves a third of the grid that repeating dots does, where mixing numbers
//! makes it worse and mixing light helps only from further away.

use std::ops::Range;

pub struct Enlarger {
    pub width: usize,
    pub height: usize,
    /// The picture, `0x00RRGGBB`, once `draw` has been called.
    pub pixels: Vec<u32>,
    from_width: usize,
    across: Vec<Span>,
    down: Vec<Span>,
    /// What was drawn last time, to leave alone what has not changed.
    last: Vec<u32>,
    /// The same at the new width, but not yet the new height.
    rows: Vec<u32>,
    light: Light,
}

/// The dots that one pixel covers in one direction, and the share each has.
struct Span {
    first: usize,
    shares: Vec<u32>,
}

/// Shares are whole numbers that add up to `from`, so nothing is rounded.
fn spans(from: usize, to: usize) -> Vec<Span> {
    (0..to)
        .map(|i| {
            let (start, end) = (i * from, (i + 1) * from);
            let dots = start / to..end.div_ceil(to);
            Span {
                first: dots.start,
                shares: dots
                    .map(|d| (end.min((d + 1) * to) - start.max(d * to)) as u32)
                    .collect(),
            }
        })
        .collect()
}

/// 1 would mix the numbers, and 2.2 the light of the screen.
const CURVE: f64 = 1.8;

/// Between the numbers in a picture and what gets mixed.
struct Light {
    of: [u32; 256],
    number: Vec<u8>,
}

impl Light {
    const FULL: f64 = 65535.0;

    fn new() -> Light {
        let of = |n: usize| ((n as f64 / 255.0).powf(CURVE) * Self::FULL).round() as u32;
        let number = |light: u32| {
            ((light as f64 / Self::FULL).powf(1.0 / CURVE) * 255.0).round() as u8
        };
        Light {
            of: std::array::from_fn(of),
            number: (0..=65535).map(number).collect(),
        }
    }

    /// `total` is what the shares add up to.
    fn mix(&self, parts: impl Iterator<Item = (u32, u32)>, total: u32) -> u32 {
        let (mut r, mut g, mut b) = (0, 0, 0);
        for (colour, share) in parts {
            r += self.of[(colour >> 16 & 255) as usize] * share;
            g += self.of[(colour >> 8 & 255) as usize] * share;
            b += self.of[(colour & 255) as usize] * share;
        }
        let number = |light: u32| self.number[((light + total / 2) / total) as usize] as u32;
        number(r) << 16 | number(g) << 8 | number(b)
    }
}

impl Enlarger {
    /// From one size to another, which may also be smaller.
    pub fn new(from: (usize, usize), to: (usize, usize)) -> Enlarger {
        Enlarger {
            width: to.0,
            height: to.1,
            pixels: vec![0; to.0 * to.1],
            from_width: from.0,
            across: spans(from.0, to.0),
            down: spans(from.1, to.1),
            // No colour has anything in the top byte, so the first picture
            // differs from this everywhere.
            last: vec![u32::MAX; from.0 * from.1],
            rows: vec![0; to.0 * from.1],
            light: Light::new(),
        }
    }

    /// Bring `pixels` up to date. Returns the lines that may have changed.
    pub fn draw(&mut self, picture: &[u32]) -> Range<usize> {
        if self.pixels.is_empty() {
            return 0..0;
        }
        let (from, to) = (self.from_width, self.width);
        let (light, across) = (&self.light, &self.across);

        let mut changed = vec![false; self.last.len() / from];
        for (y, now) in picture.chunks_exact(from).enumerate() {
            let last = &mut self.last[y * from..][..from];
            if last == now {
                continue;
            }
            last.copy_from_slice(now);
            changed[y] = true;
            for (out, span) in self.rows[y * to..][..to].iter_mut().zip(across) {
                let dots = &now[span.first..][..span.shares.len()];
                *out = if dots.iter().all(|d| *d == dots[0]) {
                    dots[0]
                } else {
                    let parts = dots.iter().copied().zip(span.shares.iter().copied());
                    light.mix(parts, from as u32)
                };
            }
        }

        let total = changed.len() as u32;
        let mut lines = self.height..0;
        for (y, span) in self.down.iter().enumerate() {
            let dots = span.first..span.first + span.shares.len();
            if !changed[dots.clone()].contains(&true) {
                continue;
            }
            lines = lines.start.min(y)..y + 1;
            let out = &mut self.pixels[y * to..][..to];
            let rows = &self.rows[dots.start * to..dots.end * to];
            if dots.len() == 1 {
                out.copy_from_slice(rows);
                continue;
            }
            for (x, out) in out.iter_mut().enumerate() {
                let column = rows[x..].iter().step_by(to).copied();
                *out = if column.clone().all(|c| c == rows[x]) {
                    rows[x]
                } else {
                    light.mix(column.zip(span.shares.iter().copied()), total)
                };
            }
        }
        if lines.is_empty() {
            0..0
        } else {
            lines
        }
    }
}
