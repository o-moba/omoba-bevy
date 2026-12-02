//! Rules shared by ARAM authority, targeting previews and animation.
use crate::{AbilityDefinition, BASIC_ATTACK_ACTION_SLOT, HeroClass, SkillSlot};

/// The default bot lineup on the bridge. Players can choose any hero.
pub const STARTER_CLASSES: [HeroClass; 3] =
    [HeroClass::Warrior, HeroClass::Ranger, HeroClass::Cleric];

/// Use the Warrior's basic reach for every contact skill. Target radii are
/// added by the caller, exactly as for basic attacks.
pub fn cast_range(class: HeroClass, def: &AbilityDefinition, rank: u8, aram: bool) -> f32 {
    if aram && class == HeroClass::Warrior && def.targeting == crate::TargetingMode::UnitTarget {
        crate::basic_attack_for_class(class).range
    } else {
        crate::scaled_cast_range(def, rank)
    }
}

/// Seconds from accepted input to contact or arrow release.
fn release_secs(class: HeroClass, slot: u8) -> Option<f32> {
    let slot = SkillSlot::from_index(slot);
    match (class, slot) {
        (HeroClass::Warrior, Some(SkillSlot::Q)) => Some(0.13),
        (HeroClass::Warrior, Some(SkillSlot::E)) => Some(0.22),
        (HeroClass::Warrior, Some(SkillSlot::R)) => Some(0.38),
        (HeroClass::Ranger, Some(SkillSlot::Q)) => Some(0.16),
        (HeroClass::Ranger, Some(SkillSlot::E)) => Some(0.32),
        (HeroClass::Ranger, Some(SkillSlot::R)) => Some(0.52),
        _ => None,
    }
}

pub fn attack_release_secs(class: HeroClass, slot: u8) -> Option<f32> {
    match (class, slot) {
        (HeroClass::Warrior, BASIC_ATTACK_ACTION_SLOT) => Some(0.14),
        (HeroClass::Ranger, BASIC_ATTACK_ACTION_SLOT) => Some(0.22),
        _ => release_secs(class, slot),
    }
}

pub fn arrow_speed(slot: u8) -> f32 {
    match SkillSlot::from_index(slot) {
        Some(SkillSlot::Q) => 48.0,
        Some(SkillSlot::E) => 38.0,
        Some(SkillSlot::R) => 57.0,
        _ => 36.0,
    }
}
