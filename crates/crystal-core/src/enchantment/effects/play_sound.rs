use std::sync::Arc;

use crystal_data::entity::EntityType;
use crystal_data::sound::{Sound, SoundCategory};
use crystal_util::math::vector3::Vector3;

use super::EnchantmentEntityEffectExt;
use crate::entity::Entity;
use crate::entity::player::Player;
use crate::world::World;

const CHANNELING_THUNDER_VOLUME: f32 = 5.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaySound {
    pub sounds: &'static [&'static str],
}

impl PlaySound {
    #[must_use]
    pub const fn new(sounds: &'static [&'static str]) -> Self {
        Self { sounds }
    }
}

impl EnchantmentEntityEffectExt for PlaySound {
    fn apply(
        &self,
        world: &Arc<World>,
        _enchantment_level: i32,
        _owner: Option<&Arc<Player>>,
        entity: Option<&Entity>,
        position: Vector3<f64>,
    ) {
        let index = (rand::random::<f32>() * self.sounds.len() as f32) as usize;
        let sound = self
            .sounds
            .get(index.min(self.sounds.len().saturating_sub(1)))
            .copied()
            .unwrap_or_default();
        if let Some(snd) = Sound::from_name(sound) {
            let category = if entity.is_some_and(|e| e.entity_type == &EntityType::PLAYER) {
                SoundCategory::Players
            } else {
                SoundCategory::Neutral
            };
            let volume = if snd == Sound::ItemTridentThunder {
                CHANNELING_THUNDER_VOLUME
            } else {
                1.0
            };
            world.play_sound_fine(snd, category, &position, volume, 1.0);
        }
    }
}
