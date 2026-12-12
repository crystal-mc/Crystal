use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, atomic::Ordering::Relaxed};

use crystal_data::{
    data_component_impl::PotionDurationScaleImpl, effect::StatusEffect, entity::EntityType,
    item::Item, item_stack::ItemStack, tracked_data::area_effect_cloud,
};

use crate::{
    entity::{
        Entity, EntityBase,
        living::{EffectSource, INFINITE_DURATION},
        projectile::owner::EntityReference,
    },
    item::potion::{PotionApplicationSource, PotionContents, PotionEffect},
    plugin::api::events::entity::area_effect_cloud_apply::AreaEffectCloudApplyEvent,
    server::Server,
};

#[derive(Clone)]
struct ParticleMeta {
    particle_id: crystal_protocol::codec::var_int::VarInt,
    data: Box<[u8]>,
}

impl crystal_protocol::java::client::play::MetadataSerializer for ParticleMeta {
    fn write_metadata(
        &self,
        writer: &mut impl std::io::Write,
        _version: &crystal_util::version::JavaMinecraftVersion,
    ) -> Result<(), crystal_protocol::ser::WritingError> {
        use crystal_protocol::ser::NetworkWriteExt;
        writer.write_var_int(&self.particle_id)?;
        writer.write_slice(&self.data)
    }
}

/// The effect cloud entity that is spawned where a lingering potion lands.
pub struct AreaEffectCloudEntity {
    pub entity: Entity,
    /// Stored potion item stack (may be empty) to read effects from.
    pub item_stack: Mutex<ItemStack>,
    /// Active potion effects as tuples: (`StatusEffect`, `duration_ticks`, `amplifier`, `ambient`, `show_particles`, `show_icon`)
    pub effects: Mutex<Vec<PotionEffect>>,
    pub radius: Mutex<f32>,
    pub duration: Mutex<i32>,
    /// ticks between reapplications to the same entity
    pub reapplication_delay: Mutex<i32>,
    /// Earliest cloud age at which each entity can be affected again.
    pub reapplication_map: Mutex<HashMap<i32, i32>>,
    /// linear radius change per tick
    pub radius_on_tick: Mutex<f32>,
    /// radius change when an entity is affected
    pub radius_on_use: Mutex<f32>,
    /// duration change (ticks) when an entity is affected
    pub duration_on_use: Mutex<i32>,
    /// ticks to wait before the cloud becomes active and applies effects (grace period)
    pub wait_time: Mutex<i32>,
    pub owner: EntityReference,
}

impl AreaEffectCloudEntity {
    pub const DRAGON_BREATH_RADIUS: f32 = 3.0;
    pub const DRAGON_BREATH_END_RADIUS: f32 = 7.0;
    pub const DRAGON_BREATH_DURATION: i32 = 600;
    const TIME_BETWEEN_APPLICATIONS: i32 = 5;
    const MAX_RADIUS: f32 = 32.0;
    const DEFAULT_RADIUS: f32 = 3.0;
    const DEFAULT_LINGERING_DURATION: i32 = 600;
    const DEFAULT_WAIT_TIME: i32 = 20;
    const DEFAULT_REAPPLICATION_DELAY: i32 = 20;
    const MINIMAL_RADIUS: f32 = 0.5;

    #[allow(clippy::new_ret_no_self)]
    pub fn new(entity: Entity) -> Arc<dyn EntityBase> {
        entity
            .no_physics
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let cloud = Self {
            entity,
            item_stack: Mutex::new(ItemStack::new(0, &crystal_data::item::Item::GLASS_BOTTLE)),
            effects: Mutex::new(Vec::new()),
            radius: Mutex::new(Self::DEFAULT_RADIUS),
            duration: Mutex::new(Self::DEFAULT_LINGERING_DURATION),
            reapplication_delay: Mutex::new(Self::DEFAULT_REAPPLICATION_DELAY),
            reapplication_map: Mutex::new(HashMap::new()),
            radius_on_tick: Mutex::new(
                -Self::DEFAULT_RADIUS / Self::DEFAULT_LINGERING_DURATION as f32,
            ),
            radius_on_use: Mutex::new(0.0),
            duration_on_use: Mutex::new(0),
            wait_time: Mutex::new(Self::DEFAULT_WAIT_TIME),
            owner: EntityReference::none(),
        };

        Arc::new(cloud)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create(
        entity: Entity,
        item_stack: ItemStack,
        effects_in: Vec<PotionEffect>,
        duration_in: i32,
        radius_in: f32,
        reapplication_delay_in: i32,
        wait_time_in: i32,
        radius_on_use_in: f32,
        duration_on_use_in: i32,
        owner_in: Option<&Entity>,
    ) -> Arc<dyn EntityBase> {
        entity
            .no_physics
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let cloud = Self {
            entity,
            item_stack: Mutex::new(item_stack),
            effects: Mutex::new(effects_in),
            radius: Mutex::new(radius_in),
            duration: Mutex::new(duration_in),
            reapplication_delay: Mutex::new(reapplication_delay_in),
            reapplication_map: Mutex::new(HashMap::new()),
            radius_on_tick: Mutex::new(-radius_in / (duration_in as f32).max(1.0)),
            radius_on_use: Mutex::new(radius_on_use_in),
            duration_on_use: Mutex::new(duration_on_use_in),
            wait_time: Mutex::new(wait_time_in),
            owner: EntityReference::new(owner_in),
        };

        Arc::new(cloud)
    }

    pub fn create_lingering(
        entity: Entity,
        stack: ItemStack,
        effects: Vec<PotionEffect>,
        owner: Option<&Entity>,
    ) -> Arc<dyn EntityBase> {
        Self::create(
            entity,
            stack,
            effects,
            Self::DEFAULT_LINGERING_DURATION,
            Self::DEFAULT_RADIUS,
            Self::DEFAULT_REAPPLICATION_DELAY,
            10,
            -0.5,
            0,
            owner,
        )
    }

    pub fn set_radius(&self, radius: f32) {
        let radius = radius.clamp(0.0, Self::MAX_RADIUS);
        *self.radius.lock().unwrap_or_else(PoisonError::into_inner) = radius;
        self.update_radius(radius);
    }

    fn update_radius(&self, radius: f32) {
        let mut dimensions = Entity::type_dimensions(self.entity.entity_type);
        dimensions.width = radius * 2.0;
        self.entity.set_default_dimensions(dimensions);
        self.entity
            .set_synced_data(area_effect_cloud::RADIUS, radius);
    }

    fn apply_effects(&self, age: i32, mut radius: f32) {
        let mut victims = self
            .reapplication_map
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        victims.retain(|_, next_application| age < *next_application);

        let effects = self
            .effects
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if effects.is_empty() {
            victims.clear();
            return;
        }

        let targets = self.affected_entities(&victims, &effects, radius);
        drop(victims);
        let Some(mut targets) = targets else {
            return;
        };
        let world = self.entity.world.load();
        if let Some(event) = world.plugin_event(|| {
            AreaEffectCloudApplyEvent::new(
                self.entity.entity_id,
                targets
                    .iter()
                    .map(|target| target.get_entity().entity_id)
                    .collect(),
            )
        }) {
            if event.cancelled {
                return;
            }
            targets.retain(|target| {
                event
                    .affected_entities
                    .contains(&target.get_entity().entity_id)
            });
        }

        let duration_scale = self
            .item_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_data_component::<PotionDurationScaleImpl>()
            .map_or(1.0, |scale| scale.scale);
        let owner = self.get_owner_entity();
        let delay = *self
            .reapplication_delay
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let radius_on_use = *self
            .radius_on_use
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let duration_on_use = *self
            .duration_on_use
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for target in targets {
            let Some(living) = target.get_living_entity() else {
                continue;
            };
            self.reapplication_map
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(target.get_entity().entity_id, age + delay);

            PotionContents::apply_effects_to(
                living,
                effects.clone(),
                duration_scale,
                PotionApplicationSource::AreaEffectCloud,
                Some(EffectSource {
                    direct: self,
                    owner: owner.as_deref(),
                }),
                Some(self),
            );

            // Paper selects all targets before applying any radius changes.
            if radius_on_use != 0.0 {
                radius += radius_on_use;
                if radius < Self::MINIMAL_RADIUS {
                    self.entity.remove();
                    return;
                }
                self.set_radius(radius);
            }

            if duration_on_use != 0 {
                let mut duration = self.duration.lock().unwrap_or_else(PoisonError::into_inner);
                if *duration != INFINITE_DURATION {
                    *duration += duration_on_use;
                    if *duration <= 0 {
                        self.entity.remove();
                        return;
                    }
                }
            }
        }
    }

    fn affected_entities(
        &self,
        victims: &HashMap<i32, i32>,
        effects: &[PotionEffect],
        radius: f32,
    ) -> Option<Vec<Arc<dyn EntityBase>>> {
        let world = self.entity.world.load();
        let pos = self.entity.pos.load();
        let mut has_living_entities = false;
        let mut targets = Vec::new();
        for candidate in world.get_all_at_box(&self.entity.bounding_box.load()) {
            let Some(living) = candidate.get_living_entity() else {
                continue;
            };
            has_living_entities = true;
            let entity = candidate.get_entity();
            let target_pos = entity.pos.load();
            let dx = target_pos.x - pos.x;
            let dz = target_pos.z - pos.z;
            if !victims.contains_key(&entity.entity_id)
                && entity.entity_type != &EntityType::ARMOR_STAND
                && living.is_alive()
                && effects
                    .iter()
                    .any(|&(effect, ..)| living.can_be_affected(effect))
                && dx * dx + dz * dz <= f64::from(radius * radius)
            {
                targets.push(candidate);
            }
        }

        has_living_entities.then_some(targets)
    }

    /// Creates a Dragon's Breath cloud matching `DragonFireball.onHit`:
    /// radius grows from `3.0` to `7.0` over `600` ticks and applies Instant Damage II.
    pub fn create_dragon_breath(entity: Entity, owner: Option<&Entity>) -> Arc<dyn EntityBase> {
        entity
            .no_physics
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let radius_per_tick = (Self::DRAGON_BREATH_END_RADIUS - Self::DRAGON_BREATH_RADIUS)
            / Self::DRAGON_BREATH_DURATION as f32;
        Arc::new(Self {
            entity,
            item_stack: Mutex::new(ItemStack::new(0, &crystal_data::item::Item::DRAGON_BREATH)),
            effects: Mutex::new(vec![(
                &StatusEffect::INSTANT_DAMAGE,
                1,
                1,
                false,
                true,
                true,
            )]),
            radius: Mutex::new(Self::DRAGON_BREATH_RADIUS),
            duration: Mutex::new(Self::DRAGON_BREATH_DURATION),
            reapplication_delay: Mutex::new(Self::DEFAULT_REAPPLICATION_DELAY),
            reapplication_map: Mutex::new(HashMap::new()),
            radius_on_tick: Mutex::new(radius_per_tick),
            radius_on_use: Mutex::new(0.0),
            duration_on_use: Mutex::new(0),
            wait_time: Mutex::new(Self::DEFAULT_WAIT_TIME),
            owner: EntityReference::new(owner),
        })
    }
}

impl EntityBase for AreaEffectCloudEntity {
    fn init_data_tracker(&self) {
        let radius = *self.radius.lock().unwrap_or_else(PoisonError::into_inner);
        self.update_radius(radius);
        let stack = self
            .item_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let effects = self.effects.lock().unwrap_or_else(PoisonError::into_inner);
        let (particle, data) = if stack.item.id == Item::DRAGON_BREATH.id {
            (
                crystal_data::particle::Particle::DragonBreath,
                1.0f32.to_be_bytes(),
            )
        } else {
            let color = PotionContents::color(&stack, &effects) | (0xff00_0000u32 as i32);
            (
                crystal_data::particle::Particle::EntityEffect,
                color.to_be_bytes(),
            )
        };
        self.entity.set_synced_data(
            area_effect_cloud::PARTICLE,
            ParticleMeta {
                particle_id: crystal_protocol::codec::var_int::VarInt(particle as i32),
                data: Box::new(data),
            },
        );

        let wait_time = *self
            .wait_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.entity.set_synced_data(
            area_effect_cloud::WAITING,
            self.entity.tick_count.load(Relaxed) < wait_time,
        );
    }

    fn tick(&self, _caller: &dyn EntityBase, _server: &Server) {
        let age = self.entity.tick_count.load(Relaxed);
        let duration = *self.duration.lock().unwrap_or_else(PoisonError::into_inner);
        let wait_time = *self
            .wait_time
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if duration != INFINITE_DURATION && age - wait_time >= duration {
            self.entity.remove();
            return;
        }
        if age < wait_time {
            return;
        }
        if age == wait_time {
            self.entity
                .set_synced_data(area_effect_cloud::WAITING, false);
        }

        let mut radius = *self.radius.lock().unwrap_or_else(PoisonError::into_inner);
        let delta = *self
            .radius_on_tick
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if delta != 0.0 {
            radius += delta;
            if radius < Self::MINIMAL_RADIUS {
                self.entity.remove();
                return;
            }
            self.set_radius(radius);
        }
        if age % Self::TIME_BETWEEN_APPLICATIONS == 0 {
            self.apply_effects(age, radius);
        }
    }

    fn get_owner_entity(&self) -> Option<Arc<dyn EntityBase>> {
        self.owner.get(&self.entity.world.load())
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
