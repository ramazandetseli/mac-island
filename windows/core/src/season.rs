//! Snow around New Year. Everything comes from the time, so nothing has to be remembered between two pictures.

/// From the middle of December to the first days of January.
pub fn snows(month: u32, day: u32) -> bool {
    (month == 12 && day >= 15) || (month == 1 && day <= 3)
}

/// A number between 0 and 1 that always belongs to the same flake.
fn chance(flake: u32, what: u32) -> f32 {
    let mut mixed = flake.wrapping_mul(0x9e37_79b9) ^ what.wrapping_mul(0x85eb_ca6b);
    mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2c1b_3c6d);
    mixed = (mixed ^ mixed >> 12).wrapping_mul(0x297a_2d39);
    (mixed >> 8) as f32 / (1 << 24) as f32
}

/// Where the flakes are after so many seconds: x, y, how big, how solid.
pub fn flakes(count: u32, wide: f32, tall: f32, time: f32) -> Vec<(f32, f32, f32, f32)> {
    (0..count)
        .map(|flake| {
            let size = 0.8 + chance(flake, 1) * 1.3;
            // Big flakes look near, so they fall faster.
            let fall = 9.0 + size * 9.0;
            let y = (chance(flake, 2) * (tall + 8.0) + time * fall) % (tall + 8.0) - 4.0;
            let swing = (time * (0.5 + chance(flake, 3)) + chance(flake, 4) * 6.3).sin() * 5.0;
            let x = (chance(flake, 5) * wide + swing).rem_euclid(wide);
            (x, y, size, 0.35 + chance(flake, 6) * 0.5)
        })
        .collect()
}

/// The snow that lies on an edge: how high it is at each step.
pub fn drift(wide: f32, step: f32) -> Vec<f32> {
    let count = (wide / step).ceil().max(1.0) as u32;
    (0..=count).map(|at| if at == 0 || at == count { 0.0 } else { 1.4 + chance(at, 9) * 2.6 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter() {
        assert!(snows(12, 15) && snows(12, 31) && snows(1, 3));
        assert!(!snows(12, 14) && !snows(1, 4) && !snows(7, 31));
        for time in [0.0, 3.3, 9000.0] {
            for (x, y, size, solid) in flakes(60, 500.0, 50.0, time) {
                assert!((0.0..500.0).contains(&x) && (-4.0..=54.0).contains(&y) && size < 2.2 && solid < 0.9);
            }
        }
        let xs: Vec<f32> = flakes(60, 500.0, 50.0, 0.0).iter().map(|flake| flake.0).collect();
        assert!(xs.iter().any(|x| *x < 120.0) && xs.iter().any(|x| *x > 380.0));
        assert_eq!(drift(100.0, 10.0).len(), 11);
    }
}
