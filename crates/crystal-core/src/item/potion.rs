use crate::entity::living::{EffectSource, INFINITE_DURATION, LivingEntity};
use crystal_data::effect::StatusEffect;
use crystal_data::item_stack::ItemStack;

pub type PotionEffect = (&'static StatusEffect, i32, u8, bool, bool, bool);

/// Utilities for reading potion contents from an `ItemStack` and applying effects.
pub struct PotionContents;

/// Source context for applying potion effects (affects scaling rules).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PotionApplicationSource {
    /// Normal application (drinking / splash)
    Normal,
    AreaEffectCloud,
    Arrow,
}

impl PotionApplicationSource {
    const fn instant_scale(self, scale: f32) -> Option<f32> {
        match self {
            Self::AreaEffectCloud => Some(0.5),
            Self::Arrow => None,
            Self::Normal => Some(scale),
        }
    }

    fn scaled_duration(self, duration: i32, scale: f32) -> i32 {
        if duration == INFINITE_DURATION || (self == Self::AreaEffectCloud && duration == 0) {
            duration
        } else {
            ((duration as f32) * scale).max(1.0) as i32
        }
    }
}

impl PotionContents {
    /// Read effects from an `ItemStack`'s `PotionContents` data component.
    #[must_use]
    pub fn read_potion_effects(stack: &ItemStack) -> Vec<PotionEffect> {
        // Prefer generated potion id if present, otherwise use custom_effects
        if let Some(pc) =
            stack.get_data_component::<crystal_data::data_component_impl::PotionContentsImpl>()
        {
            // Custom effects present
            let mut out = Vec::new();
            if let Some(potion_id) = pc.potion_id {
                // Map potion id to generated Potion if possible
                macro_rules! try_push_potion {
                    ($p:expr) => {
                        if $p.id as i32 == potion_id {
                            for e in $p.effects {
                                out.push((
                                    e.effect_type,
                                    e.duration,
                                    e.amplifier,
                                    e.ambient,
                                    e.show_particles,
                                    e.show_icon,
                                ));
                            }
                        }
                    };
                }
                try_push_potion!(crystal_data::potion::Potion::AWKWARD);
                try_push_potion!(crystal_data::potion::Potion::FIRE_RESISTANCE);
                try_push_potion!(crystal_data::potion::Potion::HARMING);
                try_push_potion!(crystal_data::potion::Potion::HEALING);
                try_push_potion!(crystal_data::potion::Potion::INFESTED);
                try_push_potion!(crystal_data::potion::Potion::INVISIBILITY);
                try_push_potion!(crystal_data::potion::Potion::LEAPING);
                try_push_potion!(crystal_data::potion::Potion::LONG_FIRE_RESISTANCE);
                try_push_potion!(crystal_data::potion::Potion::LONG_INVISIBILITY);
                try_push_potion!(crystal_data::potion::Potion::LONG_LEAPING);
                try_push_potion!(crystal_data::potion::Potion::LONG_NIGHT_VISION);
                try_push_potion!(crystal_data::potion::Potion::LONG_POISON);
                try_push_potion!(crystal_data::potion::Potion::LONG_REGENERATION);
                try_push_potion!(crystal_data::potion::Potion::LONG_SLOW_FALLING);
                try_push_potion!(crystal_data::potion::Potion::LONG_SLOWNESS);
                try_push_potion!(crystal_data::potion::Potion::LONG_STRENGTH);
                try_push_potion!(crystal_data::potion::Potion::LONG_SWIFTNESS);
                try_push_potion!(crystal_data::potion::Potion::LONG_TURTLE_MASTER);
                try_push_potion!(crystal_data::potion::Potion::LONG_WATER_BREATHING);
                try_push_potion!(crystal_data::potion::Potion::LONG_WEAKNESS);
                try_push_potion!(crystal_data::potion::Potion::LUCK);
                try_push_potion!(crystal_data::potion::Potion::MUNDANE);
                try_push_potion!(crystal_data::potion::Potion::NIGHT_VISION);
                try_push_potion!(crystal_data::potion::Potion::OOZING);
                try_push_potion!(crystal_data::potion::Potion::POISON);
                try_push_potion!(crystal_data::potion::Potion::REGENERATION);
                try_push_potion!(crystal_data::potion::Potion::SLOW_FALLING);
                try_push_potion!(crystal_data::potion::Potion::SLOWNESS);
                try_push_potion!(crystal_data::potion::Potion::STRENGTH);
                try_push_potion!(crystal_data::potion::Potion::STRONG_HARMING);
                try_push_potion!(crystal_data::potion::Potion::STRONG_HEALING);
                try_push_potion!(crystal_data::potion::Potion::STRONG_LEAPING);
                try_push_potion!(crystal_data::potion::Potion::STRONG_POISON);
                try_push_potion!(crystal_data::potion::Potion::STRONG_REGENERATION);
                try_push_potion!(crystal_data::potion::Potion::STRONG_SLOWNESS);
                try_push_potion!(crystal_data::potion::Potion::STRONG_STRENGTH);
                try_push_potion!(crystal_data::potion::Potion::STRONG_SWIFTNESS);
                try_push_potion!(crystal_data::potion::Potion::STRONG_TURTLE_MASTER);
                try_push_potion!(crystal_data::potion::Potion::SWIFTNESS);
                try_push_potion!(crystal_data::potion::Potion::THICK);
                try_push_potion!(crystal_data::potion::Potion::TURTLE_MASTER);
                try_push_potion!(crystal_data::potion::Potion::WATER);
                try_push_potion!(crystal_data::potion::Potion::WATER_BREATHING);
                try_push_potion!(crystal_data::potion::Potion::WEAKNESS);
                try_push_potion!(crystal_data::potion::Potion::WEAVING);
                try_push_potion!(crystal_data::potion::Potion::WIND_CHARGED);
            }

            // Custom effects appended
            for ce in &pc.custom_effects {
                if let Some(se) = StatusEffect::from_minecraft_name(&ce.effect_id) {
                    out.push((
                        se,
                        ce.duration,
                        ce.amplifier as u8,
                        ce.ambient,
                        ce.show_particles,
                        ce.show_icon,
                    ));
                }
            }

            return out;
        }

        Vec::new()
    }

    pub(crate) fn color(stack: &ItemStack, effects: &[PotionEffect]) -> i32 {
        const BASE_POTION_COLOR: i32 = 0xff38_5dc6u32 as i32;

        if let Some(color) = stack
            .get_data_component::<crystal_data::data_component_impl::PotionContentsImpl>()
            .and_then(|contents| contents.custom_color)
        {
            return color;
        }

        let mut rgb = [0; 3];
        let mut total_weight = 0;
        for &(effect, _, amplifier, _, visible, _) in effects {
            if visible {
                let weight = i32::from(amplifier) + 1;
                total_weight += weight;
                for (component, shift) in rgb.iter_mut().zip([16, 8, 0]) {
                    *component += ((effect.color >> shift) & 0xff) * weight;
                }
            }
        }
        if total_weight == 0 {
            BASE_POTION_COLOR
        } else {
            let [red, green, blue] = rgb.map(|component| component / total_weight);
            (0xff00_0000u32 as i32) | (red << 16) | (green << 8) | blue
        }
    }

    /// Apply instant or duration effects to a target living entity.
    pub fn apply_effects_to(
        target: &LivingEntity,
        effects: Vec<PotionEffect>,
        scale: f32,
        source: PotionApplicationSource,
        effect_source: Option<EffectSource<'_>>,
        entity_source: Option<&dyn crate::entity::EntityBase>,
    ) {
        for (effect_type, duration, amplifier, ambient, show_particles, show_icon) in effects {
            // Like vanilla, instant effects are applied once and never added to the active
            // effects, where they would linger.
            if !target.apply_instant_effect(
                effect_type,
                amplifier,
                source.instant_scale(scale).map(f64::from),
                effect_source,
            ) {
                let eff = crystal_data::potion::Effect {
                    effect_type,
                    duration: source.scaled_duration(duration, scale),
                    amplifier,
                    ambient,
                    show_particles,
                    show_icon,
                    blend: false,
                };
                target.add_effect_with_source(eff, entity_source);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PotionApplicationSource;
    use crystal_data::data_component_impl::PotionDurationScaleImpl;
    use crystal_data::item::Item;
    use crystal_data::item_stack::ItemStack;

    #[test]
    fn tipped_arrow_scale_shortens_duration_without_reducing_instant_potency() {
        let tipped_arrow = ItemStack::new(1, &Item::TIPPED_ARROW);
        let scale = tipped_arrow
            .get_data_component::<PotionDurationScaleImpl>()
            .expect("tipped arrows should define a potion duration scale")
            .scale;

        assert_eq!(
            PotionApplicationSource::Arrow.scaled_duration(160, scale),
            20
        );
        assert_eq!(PotionApplicationSource::Arrow.instant_scale(scale), None);
    }
}
