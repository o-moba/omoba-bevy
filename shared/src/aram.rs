//! Rules shared by bridge combat and Warrior contact presentation.
use crate::{AbilityDefinition, BASIC_ATTACK_ACTION_SLOT, HeroClass, SkillSlot};

/// The default bot lineup on the bridge. Players can choose any hero.
pub const STARTER_CLASSES: [HeroClass; 3] =
    [HeroClass::Warrior, HeroClass::Ranger, HeroClass::Cleric];

/// The stock Warrior's three unit-targeted contact skills.
pub fn is_warrior_contact_skill(def: &AbilityDefinition) -> bool {
    matches!(def.id, "shield_bash" | "heroic_strike" | "rampage")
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

/// Active release timing for the actor's built-in kit and current map.
pub fn timed_attack_release_secs(
    class: HeroClass,
    slot: u8,
    aram: bool,
    equipped: bool,
) -> Option<f32> {
    if equipped || (!aram && class != HeroClass::Warrior) {
        return None;
    }
    attack_release_secs(class, slot)
}

pub fn arrow_speed(slot: u8) -> f32 {
    match SkillSlot::from_index(slot) {
        Some(SkillSlot::Q) => 48.0,
        Some(SkillSlot::E) => 38.0,
        Some(SkillSlot::R) => 57.0,
        _ => 36.0,
    }
}
