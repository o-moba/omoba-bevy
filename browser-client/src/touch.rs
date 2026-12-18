//! Single-threaded WebAssembly bridge. Keep touch input frame-latched so a
//! quick tap between animation frames still reaches the practice simulation.
use bevy::prelude::*;
use std::cell::Cell;

#[derive(Default, Clone, Copy)]
pub struct Controls {
    pub enabled: bool,
    pub stick: Vec2,
    pub facing: Vec2,
    pub target: Option<Vec2>,
    pub attack: bool,
    pub taps: u32,
}

thread_local! {
    static INPUT: Cell<Controls> = Cell::default();
    static STATS: Cell<[u32; 32]> = Cell::default();
}
fn update(f: impl FnOnce(&mut Controls)) {
    let mut value = INPUT.get();
    f(&mut value);
    INPUT.set(value);
}
pub fn take() -> Controls {
    let value = INPUT.get();
    update(|state| {
        state.taps = 0;
        state.target = None;
    });
    value
}
pub fn publish(stats: [u32; 32]) {
    STATS.set(stats);
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_touch_stat(index: u32) -> u32 {
    STATS.get().get(index as usize).copied().unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_touch_stick(x: f32, y: f32) {
    let axis = Vec2::new(x, y).normalize_or_zero();
    update(|state| {
        state.enabled = true;
        state.stick = axis;
        if axis.length_squared() > 0.1 {
            state.facing = axis;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_touch_target(x: f32, y: f32) {
    if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
        update(|state| {
            state.target = Some(Vec2::new(x, y));
            state.facing = Vec2::ZERO;
        });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn omoba_touch_button(index: u32, pressed: bool) {
    update(|state| {
        if pressed && index < 17 {
            state.taps |= 1 << index;
        }
        if index == 8 {
            state.attack = pressed;
        }
    });
}
pub fn enabled() -> bool {
    INPUT.get().enabled
}
