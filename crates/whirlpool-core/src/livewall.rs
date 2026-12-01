//! Live wallpaper layers as pure functions of time.
//!
//! `Sakura Serenity (Live)` drifts rotating cherry blossom petals over the picture; `Kyoto Torii
//! Mist (Live)` adds soft drifting mist banks and warm floating lantern embers. Every particle is
//! a closed-form function of the clock, so a layer holds no state at all: pausing (a full-screen
//! app, a sleeping monitor) is simply not calling [`particles`], and it costs nothing then.

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sakura,
    Kyoto,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Sakura, Self::Kyoto];

    /// The wallpaper file the layer sits on (in `assets/wallpapers`).
    #[must_use]
    pub const fn picture(self) -> &'static str {
        match self {
            Self::Sakura => "sakura-serenity",
            Self::Kyoto => "kyoto-torii",
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Sakura => "Sakura Serenity (Live)",
            Self::Kyoto => "Kyoto Torii Mist (Live)",
        }
    }

    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::Sakura => "Drifting, turning cherry blossom petals over a dusk garden",
            Self::Kyoto => "Soft mist and warm lantern embers along the torii path",
        }
    }

    #[must_use]
    pub fn from_picture(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.picture() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Petal,
    Mist,
    Ember,
}

/// One particle, positions as fractions of the screen (0,0 top-left), size as a fraction of the
/// screen height (the mist as a fraction of the width).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub size: f32,
    pub alpha: f32,
    pub tint: [u8; 3],
    pub shape: Shape,
}

/// A stable pseudo random number in 0..1 from an index and a lane.
fn hash(i: u32, lane: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9e37_79b1) ^ lane.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn fade(phase: f32, edge: f32) -> f32 {
    (phase / edge).min((1.0 - phase) / edge).clamp(0.0, 1.0)
}

pub const PETALS: u32 = 38;
pub const MIST_BANKS: u32 = 6;
pub const EMBERS: u32 = 30;

/// Every particle of `kind` at `seconds` on the clock.
#[must_use]
pub fn particles(kind: Kind, seconds: f32) -> Vec<Particle> {
    let mut out = Vec::new();
    match kind {
        Kind::Sakura => {
            const TINTS: [[u8; 3]; 3] = [[255, 205, 220], [250, 182, 205], [255, 226, 234]];
            for i in 0..PETALS {
                let period = 15.0 + hash(i, 1) * 14.0;
                let phase = (seconds / period + hash(i, 2)).rem_euclid(1.0);
                let sway = (phase * TAU * (1.5 + hash(i, 3) * 2.0) + hash(i, 4) * TAU).sin();
                out.push(Particle {
                    x: hash(i, 5) * 1.1 - 0.05 + phase * 0.10 + sway * 0.035,
                    y: -0.06 + phase * 1.14,
                    rotation: seconds
                        * (0.6 + hash(i, 6) * 1.4)
                        * if i % 2 == 0 { 1.0 } else { -1.0 }
                        + hash(i, 7) * TAU,
                    size: 0.009 + hash(i, 8) * 0.011,
                    alpha: 0.55 + 0.4 * hash(i, 9) * fade(phase, 0.08),
                    tint: TINTS[(i % 3) as usize],
                    shape: Shape::Petal,
                });
            }
        }
        Kind::Kyoto => {
            for i in 0..MIST_BANKS {
                let period = 70.0 + hash(i, 1) * 50.0;
                let phase = (seconds / period + hash(i, 2)).rem_euclid(1.0);
                out.push(Particle {
                    x: -0.3 + phase * 1.6,
                    y: 0.50 + hash(i, 3) * 0.42,
                    rotation: 0.0,
                    size: 0.28 + hash(i, 4) * 0.2,
                    alpha: 0.10 + 0.07 * hash(i, 5) * fade(phase, 0.25),
                    tint: [255, 236, 232],
                    shape: Shape::Mist,
                });
            }
            for i in 0..EMBERS {
                let period = 12.0 + hash(i, 11) * 16.0;
                let phase = (seconds / period + hash(i, 12)).rem_euclid(1.0);
                let flicker =
                    0.7 + 0.3 * (seconds * (2.0 + hash(i, 13) * 3.0) + hash(i, 14) * TAU).sin();
                out.push(Particle {
                    x: hash(i, 15) + (phase * TAU * 2.0 + hash(i, 16) * TAU).sin() * 0.02,
                    y: 1.04 - phase * 1.1,
                    rotation: 0.0,
                    size: 0.0025 + hash(i, 17) * 0.0035,
                    alpha: (0.9 * fade(phase, 0.15) * flicker).clamp(0.0, 1.0),
                    tint: [255, 168 + (hash(i, 18) * 50.0) as u8, 84],
                    shape: Shape::Ember,
                });
            }
        }
    }
    out
}

/// Seconds between frames the layer asks for: 30 fps is smooth for slow drift and halves the work.
pub const FRAME_SECS: f32 = 1.0 / 30.0;

/// Whether the animation should run at all: not under a full-screen app, not with the monitor asleep.
#[must_use]
pub const fn should_run(fullscreen_covering: bool, monitor_asleep: bool, enabled: bool) -> bool {
    enabled && !fullscreen_covering && !monitor_asleep
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_have_the_documented_particles() {
        let sakura = particles(Kind::Sakura, 3.0);
        assert_eq!(sakura.len(), PETALS as usize);
        assert!(sakura.iter().all(|p| p.shape == Shape::Petal));
        let kyoto = particles(Kind::Kyoto, 3.0);
        assert_eq!(
            kyoto.iter().filter(|p| p.shape == Shape::Mist).count(),
            MIST_BANKS as usize
        );
        assert_eq!(
            kyoto.iter().filter(|p| p.shape == Shape::Ember).count(),
            EMBERS as usize
        );
    }

    #[test]
    fn particles_move_and_are_deterministic() {
        assert_eq!(particles(Kind::Sakura, 5.0), particles(Kind::Sakura, 5.0));
        let a = particles(Kind::Sakura, 5.0);
        let b = particles(Kind::Sakura, 6.0);
        assert!(a.iter().zip(&b).all(|(p, q)| q.y > p.y || q.y < -0.0));
        assert!(a.iter().zip(&b).any(|(p, q)| p.rotation != q.rotation));
    }

    #[test]
    fn everything_stays_near_the_screen_and_visible_values_are_valid() {
        for t in [0.0, 17.3, 400.0, 86_400.0] {
            for kind in Kind::ALL {
                for p in particles(kind, t) {
                    assert!((-0.4..=1.4).contains(&p.x) && (-0.2..=1.2).contains(&p.y));
                    assert!((0.0..=1.0).contains(&p.alpha));
                }
            }
        }
    }

    #[test]
    fn pauses_under_fullscreen_or_a_sleeping_monitor() {
        assert!(should_run(false, false, true));
        assert!(!should_run(true, false, true));
        assert!(!should_run(false, true, true));
        assert!(!should_run(false, false, false));
    }

    #[test]
    fn pictures_map_back_to_a_kind() {
        assert_eq!(Kind::from_picture("sakura-serenity"), Some(Kind::Sakura));
        assert_eq!(Kind::from_picture("kyoto-torii"), Some(Kind::Kyoto));
        assert_eq!(Kind::from_picture("tokyo-rain"), None);
    }
}
