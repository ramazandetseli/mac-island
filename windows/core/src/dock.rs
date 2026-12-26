//! Where everything on the bar stands. Nothing here knows about Windows, so all of it can be tested anywhere.

/// A value that moves to its goal like something on a spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub goal: f32,
    speed: f32,
    stiff: f32,
    damp: f32,
}

impl Spring {
    pub fn new(stiff: f32, damp: f32) -> Spring {
        Spring { value: 0.0, goal: 0.0, speed: 0.0, stiff, damp }
    }

    pub fn jump(&mut self) {
        self.value = self.goal;
        self.speed = 0.0;
    }

    /// Moves on and says whether it is still moving.
    pub fn step(&mut self, mut time: f32) -> bool {
        while time > 0.0 {
            let slice = time.min(1.0 / 240.0);
            self.speed += ((self.goal - self.value) * self.stiff - self.speed * self.damp) * slice;
            self.value += self.speed * slice;
            time -= slice;
        }
        if (self.goal - self.value).abs() < 0.0008 && self.speed.abs() < 0.008 {
            self.jump();
            return false;
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Start,
    /// The app at this place in the list.
    App(usize),
    Line,
    Island,
    /// The network, the sound and the battery.
    Tray,
    Clock,
    /// The line that shows the desktop.
    Desk,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: Kind,
    /// Where it stands when nothing is magnified, from the left end of the bar.
    pub from: f32,
    pub to: f32,
}

impl Item {
    pub fn grows(&self) -> bool {
        matches!(self.kind, Kind::Start | Kind::App(_))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub items: Vec<Item>,
    pub width: f32,
}

pub struct Shape {
    pub icon: f32,
    pub gap: f32,
    pub start: bool,
    pub island: Option<f32>,
    pub tray: Option<f32>,
    pub clock: Option<f32>,
    pub desk: bool,
}

impl Row {
    pub fn new(apps: usize, shape: &Shape) -> Row {
        let pad = shape.gap.max(8.0);
        let mut items = Vec::new();
        let mut at = pad;
        let mut put = |kind: Kind, width: f32| {
            items.push(Item { kind, from: at, to: at + width });
            at += width + shape.gap;
        };
        if shape.start {
            put(Kind::Start, shape.icon);
        }
        for app in 0..apps {
            put(Kind::App(app), shape.icon);
        }
        if shape.island.is_some() || shape.tray.is_some() || shape.clock.is_some() {
            put(Kind::Line, 1.0);
        }
        if let Some(width) = shape.island {
            put(Kind::Island, width);
        }
        if let Some(width) = shape.tray {
            put(Kind::Tray, width);
        }
        if let Some(width) = shape.clock {
            put(Kind::Clock, width);
        }
        if shape.desk {
            put(Kind::Desk, 8.0);
        }
        Row { items, width: at - shape.gap + pad }
    }
}

/// How the bar is stretched around the mouse. Every point moves by the growth between it and the mouse,
/// so the point under the mouse never moves and nothing jumps.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub mouse: Option<f32>,
    /// How much an icon under the mouse grows: 0.75 makes it 1.75 times as big.
    pub more: f32,
    pub reach: f32,
}

impl Lens {
    fn bulge(&self, distance: f32) -> f32 {
        let near = distance.clamp(-self.reach, self.reach);
        self.more * (near / 2.0 + self.reach / std::f32::consts::TAU * (std::f32::consts::PI * near / self.reach).sin())
    }

    pub fn place(&self, row: &Row, x: f32) -> f32 {
        let Some(mouse) = self.mouse.filter(|_| self.more > 0.0) else { return x };
        let (low, high) = (x.min(mouse), x.max(mouse));
        let sum: f32 = row
            .items
            .iter()
            .filter(|item| item.grows())
            .map(|item| (item.from.max(low), item.to.min(high)))
            .filter(|(from, to)| to > from)
            .map(|(from, to)| self.bulge(to - mouse) - self.bulge(from - mouse))
            .sum();
        if x < mouse { x - sum } else { x + sum }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row::new(7, &Shape { icon: 34.0, gap: 8.0, start: true, island: Some(90.0), tray: None, clock: Some(60.0), desk: false })
    }

    #[test]
    fn rests() {
        let row = row();
        assert_eq!(row.items.len(), 11);
        assert!((row.width - (8.0 + 8.0 * 42.0 + 9.0 + 98.0 + 60.0 + 8.0)).abs() < 0.01);
        assert_eq!(Row::new(2, &Shape { icon: 30.0, gap: 4.0, start: false, island: None, tray: None, clock: None, desk: false }).width, 8.0 + 34.0 + 30.0 + 8.0);
    }

    #[test]
    fn still_under_the_mouse() {
        let row = row();
        for step in 0..(row.width * 2.0) as i32 {
            let mouse = step as f32 / 2.0;
            let lens = Lens { mouse: Some(mouse), more: 1.2, reach: 96.0 };
            assert!((lens.place(&row, mouse) - mouse).abs() < 0.001);
            let places: Vec<f32> = (0..row.width as i32).map(|x| lens.place(&row, x as f32)).collect();
            assert!(places.windows(2).all(|two| two[1] >= two[0]), "order kept at {mouse}");
        }
    }

    #[test]
    fn grows_only_icons() {
        let row = row();
        let lens = Lens { mouse: Some(row.items[4].from + 17.0), more: 0.75, reach: 96.0 };
        let wide = |at: usize| lens.place(&row, row.items[at].to) - lens.place(&row, row.items[at].from);
        assert!(wide(4) > 34.0 * 1.6 && wide(4) < 34.0 * 1.76 && wide(3) > 34.0 && wide(3) < wide(4));
        assert!((wide(9) - 90.0).abs() < 0.01 && (wide(10) - 60.0).abs() < 0.01);
        assert_eq!(Lens { mouse: None, more: 0.75, reach: 96.0 }.place(&row, 50.0), 50.0);
    }

    #[test]
    fn springs_rest() {
        let mut spring = Spring::new(300.0, 27.0);
        spring.goal = 1.0;
        let frames = (0..200).take_while(|_| spring.step(1.0 / 60.0)).count();
        assert!(frames > 10 && frames < 80 && spring.value == 1.0);
    }
}
