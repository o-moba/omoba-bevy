//! Central keybinding labels for combat HUD and help copy.
//! Keep cast handling in `combat.rs` in sync with `SKILL_CAST_KEYS`.
// i18n-strict

use bevy::prelude::KeyCode;

/// Keys that trigger a cast toward the current target (same server action until skill slots exist).
pub const SKILL_CAST_KEYS: [KeyCode; 4] =
    [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE, KeyCode::KeyR];

/// Upgrades the first eligible skill (`combat/hotbar.rs`); keep in sync with `upgrade_key_display()`.
pub const SKILL_UPGRADE_KEY: KeyCode = KeyCode::KeyU;

pub const HELP_TOGGLE_KEY: KeyCode = KeyCode::F1;

pub(crate) const RECALL_BINDING: (KeyCode, &str) = (KeyCode::KeyB, "B");
pub(crate) const HASTE_BINDING: (KeyCode, &str) = (KeyCode::KeyD, "D");
pub(crate) const DASH_BINDING: (KeyCode, &str) = (KeyCode::KeyG, "G");

/// Human-readable primary labels for the four cast slots (matches `SKILL_CAST_KEYS` order).
pub const SKILL_SLOT_KEY_LABELS: [&str; 4] = ["Q", "W", "E", "R"];

/// Compact list for help/HUD copy; stays aligned with [`SKILL_SLOT_KEY_LABELS`].
pub fn skill_keys_display() -> String {
    SKILL_SLOT_KEY_LABELS.join(" / ")
}

pub fn upgrade_key_display() -> &'static str {
    "U"
}

pub fn help_key_display() -> &'static str {
    "F1"
}

/// The shop toggle (`shop::toggle_shop` reads `KeyCode::KeyP`), as the gold
/// row's keycap shows it.
pub fn shop_key_display() -> &'static str {
    "P"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cast_keys_and_slot_labels_same_length() {
        assert_eq!(SKILL_CAST_KEYS.len(), SKILL_SLOT_KEY_LABELS.len());
    }

    #[test]
    fn skill_keys_display_covers_every_slot_label() {
        let s = skill_keys_display();
        for label in SKILL_SLOT_KEY_LABELS {
            assert!(
                s.contains(label),
                "expected {s:?} to contain slot label {label:?}"
            );
        }
    }
}
