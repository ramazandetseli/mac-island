//! The week as a city at night: one building for each day, and every lit window is a number of tokens.
use crate::paint::{font, Area, Colour, Ink, Paint, Pixels, Side, DIM, LIGHT};
use crate::{words, Facts};
use std::collections::HashMap;
use std::sync::Arc;

pub struct City {
    pub left: f32,
    pub ground: f32,
    pub width: f32,
    pub columns: u64,
    pub pane: (f32, f32),
    pub gap: (f32, f32),
    pub side: f32,
    pub most: u64,
    pub glow: bool,
}

impl City {
    /// How many tokens one window stands for: a round number that keeps the highest building in bounds.
    pub fn window(&self, days: &[u64; 7]) -> u64 {
        let top = days.iter().max().copied().unwrap_or(0) as f64;
        for power in 2..10 {
            for step in [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 7.5] {
                let size = step * 10f64.powi(power);
                if top / size <= self.most as f64 {
                    return size as u64;
                }
            }
        }
        10_000_000_000
    }

    /// Draws the buildings and gives back where the middle of each one is.
    pub fn draw(&self, paint: &Paint, days: &[u64; 7], solid: f32) -> [f32; 7] {
        let unit = self.window(days);
        let house = self.columns as f32 * (self.pane.0 + self.gap.0) - self.gap.0 + self.side * 2.0;
        let step = (self.width - house) / 6.0;
        std::array::from_fn(|day| {
            let left = self.left + day as f32 * step;
            let lit = if days[day] == 0 { 0 } else { ((days[day] as f64 / unit as f64).round() as u64).max(1) };
            let rows = lit.div_ceil(self.columns);
            if rows > 0 {
                let height = rows as f32 * (self.pane.1 + self.gap.1) + self.gap.1 + self.side / 2.0;
                paint.fill(Area::new(left, self.ground - height, house, height), 0.0, Colour(if self.glow { 0x060910 } else { 0x14171f }, solid));
                let colour = Colour::horizon(day as f32 / 6.0);
                for at in 0..rows * self.columns {
                    let place = Area::new(
                        left + self.side + (at % self.columns) as f32 * (self.pane.0 + self.gap.0),
                        self.ground - (at / self.columns + 1) as f32 * (self.pane.1 + self.gap.1),
                        self.pane.0,
                        self.pane.1,
                    );
                    if at >= lit {
                        paint.fill(place, 0.0, Colour(0xffffff, 0.07 * solid));
                        continue;
                    }
                    if self.glow {
                        for (out, share) in [(6.0, 0.06), (4.0, 0.1), (2.0, 0.18)] {
                            paint.fill(place.grown(out), out, colour.solid(share));
                        }
                    }
                    paint.fill(place, 0.0, colour.solid(solid));
                }
            }
            left + house / 2.0
        })
    }
}

/// The picture of the week, ready to share. It holds numbers and tool names only.
pub fn card(facts: &Facts, marks: &HashMap<String, Arc<Pixels>>) -> windows::core::Result<Pixels> {
    let mut paint = Paint::new()?;
    let whole = Area::new(0.0, 0.0, 1080.0, 1350.0);
    paint.begin(whole, 1.0)?;
    let snapshot = &facts.snapshot;
    let mut rows: Vec<_> = snapshot.rows.iter().filter(|row| row.week > 0).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.week));
    rows.truncate(4);
    let ground = 930.0 + (4 - rows.len()) as f32 * 62.0;
    paint.fill(whole, 0.0, Colour(0, 1.0));
    let sky = [(0.0, 0x04060c), (0.45, 0x0b1428), (0.72, 0x1d2444), (0.88, 0x4a3a55), (0.98, 0xb9744a), (1.0, 0xffb357)];
    paint.fill(Area::new(0.0, 0.0, 1080.0, ground), 0.0, Ink::Blend((0.0, 0.0), (0.0, ground), sky.iter().map(|(at, colour)| (*at, Colour(*colour, 1.0))).collect()));
    let city = City { left: 80.0, ground, width: 920.0, columns: 5, pane: (12.0, 15.0), gap: (10.0, 11.0), side: 14.0, most: 70, glow: true };
    let middles = city.draw(&paint, &snapshot.days, 1.0);
    for (day, middle) in middles.into_iter().enumerate() {
        let colour = if day == 6 { LIGHT } else { DIM };
        paint.text(words::day_name(words::day(day)), Area::new(middle - 60.0, ground + 16.0, 120.0, 38.0), font(26.0, 500).side(Side::Middle), colour);
    }
    paint.fill(Area::new(390.0, -40.0, 300.0, 106.0), 26.0, Colour(0, 1.0));
    paint.text("Kavra", Area::new(390.0, 10.0, 300.0, 44.0), font(27.0, 600).side(Side::Middle), LIGHT);
    let title = words::title(snapshot);
    let height = paint.measure(&title, font(74.0, 600).wrap(), 920.0).1;
    paint.text(&title, Area::new(80.0, 140.0, 920.0, height + 4.0), font(74.0, 600).wrap(), LIGHT);
    paint.text(&words::story(snapshot), Area::new(80.0, 140.0 + height + 26.0, 920.0, 200.0), font(32.0, 400).wrap(), Colour(0xb8c2d4, 1.0));
    for (at, row) in rows.iter().enumerate() {
        let y = ground + 66.0 + at as f32 * 62.0;
        let place = Area::new(80.0, y + 10.0, 42.0, 42.0);
        match marks.get(&row.tool).and_then(|pixels| paint.picture(&row.tool, pixels, 42.0)) {
            Some(mark) => paint.put(&mark, place, 1.0),
            None => {
                paint.fill(place, 9.0, Colour(0x23262d, 1.0));
                paint.text(&row.title.chars().take(2).collect::<String>(), place, font(19.0, 700).side(Side::Middle), LIGHT);
            }
        }
        paint.text(&row.title, Area::new(142.0, y, 500.0, 62.0), font(32.0, 500), LIGHT);
        paint.text(&words::short(row.week), Area::new(700.0, y, 300.0, 62.0), font(32.0, 600).side(Side::Right), LIGHT);
    }
    let unit = words::long(city.window(&snapshot.days));
    paint.text(&words::span(), Area::new(80.0, 1258.0, 460.0, 40.0), font(26.0, 400), DIM);
    paint.text(&words::l(format!("Each lit window is {unit} tokens"), format!("Yanan her pencere {unit} token")), Area::new(400.0, 1258.0, 600.0, 40.0), font(26.0, 400).side(Side::Right), DIM);
    paint.end()?;
    Ok(paint.pixels())
}
