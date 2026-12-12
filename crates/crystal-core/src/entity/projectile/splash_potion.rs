use std::sync::{Arc, RwLock};

use crystal_data::{
    block_properties::{CampfireLikeProperties, CandleCakeProperties, CandleLikeProperties},
    data_component_impl::{PotionContentsImpl, PotionDurationScaleImpl},
    entity::EntityType,
    game_event::GameEvent,
    item::Item,
    item_stack::ItemStack,
    potion::{Effect, Potion},
    sound::{Sound, SoundCategory},
    tag::{self, Tag, Taggable},
    world::WorldEvent,
};
use crystal_nbt::compound::NbtCompound;
use crystal_protocol::{
    bedrock::server::actor_event::{ActorEventID, SActorEvent},
    codec::item_stack_seralizer::ItemStackSerializer,
};
use crystal_util::math::{boundingbox::BoundingBox, position::BlockPos};
use crystal_world::world::BlockFlags;

use super::{ProjectileHit, ThrownItemEntity, compute_margin, owner::ProjectileOwner};
use crate::{
    block::blocks::campfire::CampfireBlock,
    entity::{
        Entity, EntityBase,
        living::{EffectSource, INFINITE_DURATION, LivingEntity, ends_within},
    },
    item::potion::{PotionContents, PotionEffect},
    plugin::api::events::entity::potion_splash::PotionSplashEvent,
    server::Server,
    world::{World, game_event::GameEventContext},
};

const GRAVITY: f64 = 0.05;
const SPLASH_RANGE: f64 = 4.0;
const SPLASH_HEIGHT: f64 = 2.0;
const SPLASH_RANGE_SQ: f64 = SPLASH_RANGE * SPLASH_RANGE;
const MIN_EFFECT_DURATION: i32 = 20;
const BASE_POTION_COLOR: i32 = 0xff38_5dc6u32 as i32;

pub struct SplashPotionEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl SplashPotionEntity {
    pub fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::SPLASH_POTION)),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::SPLASH_POTION)),
        }
    }

    pub fn set_item_stack(&self, item_stack: ItemStack) {
        let mut write = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *write = item_stack;
    }

    fn on_hit_as_potion(
        &self,
        world: &World,
        hit: &ProjectileHit,
        stack: &ItemStack,
        owner: Option<&dyn EntityBase>,
        effects: &[PotionEffect],
    ) {
        let entity = self.get_entity();
        let potion_box = entity
            .bounding_box
            .load()
            .shift(hit.hit_pos() - entity.pos.load());
        let margin = compute_margin(entity);
        let mut affected = Vec::new();
        for candidate in
            world.get_all_at_box(&potion_box.expand(SPLASH_RANGE, SPLASH_HEIGHT, SPLASH_RANGE))
        {
            let target = candidate.get_entity();
            if candidate.is_spectator()
                || target.entity_type == &EntityType::ARMOR_STAND
                || !candidate
                    .get_living_entity()
                    .is_some_and(LivingEntity::is_alive)
            {
                continue;
            }
            let target_box = target.bounding_box.load().expand_all(margin);
            let distance = potion_box.squared_distance_to(&target_box);
            if distance < SPLASH_RANGE_SQ {
                affected.push((candidate, 1.0 - distance.sqrt() / SPLASH_RANGE));
            }
        }

        if let Some(server) = world.server.upgrade() {
            let event = PotionSplashEvent::new(
                entity.entity_id,
                entity.block_pos.load(),
                stack.item.registry_key.to_string(),
                affected
                    .iter()
                    .map(|(target, _)| target.get_entity().entity_id)
                    .collect(),
            );
            let event = server.plugin_manager.fire_blocking(&server, event);
            if event.cancelled {
                return;
            }
            affected.retain(|(target, _)| {
                event
                    .affected_entities
                    .contains(&target.get_entity().entity_id)
            });
        }

        let duration_scale = stack
            .get_data_component::<PotionDurationScaleImpl>()
            .map_or(1.0, |scale| f64::from(scale.scale));
        let effect_source = owner.unwrap_or(self);
        for (target, scale) in affected {
            let Some(living) = target.get_living_entity() else {
                continue;
            };
            for &(effect_type, duration, amplifier, ambient, visible, _) in effects {
                if living.apply_instant_effect(
                    effect_type,
                    amplifier,
                    Some(scale),
                    Some(EffectSource {
                        direct: self,
                        owner,
                    }),
                ) {
                    continue;
                }
                let duration = if duration == INFINITE_DURATION {
                    duration
                } else {
                    (scale * f64::from(duration) * duration_scale + 0.5) as i32
                };
                if !ends_within(duration, MIN_EFFECT_DURATION) {
                    living.add_effect_with_source(
                        Effect {
                            effect_type,
                            duration,
                            amplifier,
                            ambient,
                            show_particles: visible,
                            show_icon: visible,
                            blend: false,
                        },
                        Some(effect_source),
                    );
                }
            }
        }
    }
}

fn base_potion(stack: &ItemStack) -> Option<&'static Potion> {
    stack
        .get_data_component::<PotionContentsImpl>()
        .and_then(|contents| contents.potion_id)
        .and_then(|id| u8::try_from(id).ok())
        .and_then(Potion::from_id)
}

fn potion_has_tag(stack: &ItemStack, (names, ids): Tag) -> bool {
    base_potion(stack)
        .is_some_and(|potion| names.contains(&potion.name) || ids.contains(&u16::from(potion.id)))
}

pub(crate) fn hurts_water_sensitive_entities(stack: &ItemStack) -> bool {
    potion_has_tag(
        stack,
        crystal_data::tag::Potion::MINECRAFT_HURTS_WATER_SENSITIVE_ENTITIES,
    )
}

fn rehydrates_axolotls(stack: &ItemStack) -> bool {
    potion_has_tag(
        stack,
        crystal_data::tag::Potion::MINECRAFT_REHYDRATES_AXOLOTLS,
    )
}

pub(crate) fn rehydrate_axolotls_around(
    world: &Arc<World>,
    stack: &ItemStack,
    search_box: &BoundingBox,
) {
    if !rehydrates_axolotls(stack) {
        return;
    }
    for entity in world.get_all_at_box(search_box) {
        if let Some(axolotl) = entity
            .cast_any()
            .downcast_ref::<crate::entity::passive::axolotl::AxolotlEntity>()
        {
            axolotl.rehydrate();
        }
    }
}

fn douse_fire(
    world: &Arc<World>,
    pos: BlockPos,
    potion: &dyn EntityBase,
    owner: Option<&dyn EntityBase>,
) {
    let (block, state) = world.get_block_and_state(&pos);
    if block.has_tag(&tag::Block::MINECRAFT_FIRE) {
        if world
            .break_block_if_state(
                &pos,
                state.id,
                BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS,
            )
            .is_some()
        {
            world.emit_game_event_with_context(
                GameEvent::BlockDestroy.name(),
                pos.to_centered_f64(),
                &GameEventContext {
                    source_entity: Some(potion),
                },
            );
        }
        return;
    }

    let unlit = if block.has_tag(&tag::Block::MINECRAFT_CANDLES) {
        let mut props = CandleLikeProperties::from_state_id(state.id);
        if !props.lit {
            return;
        }
        props.lit = false;
        props.to_state_id(block)
    } else if block.has_tag(&tag::Block::MINECRAFT_CANDLE_CAKES) {
        let mut props = CandleCakeProperties::from_state_id(state.id);
        if !props.lit {
            return;
        }
        props.lit = false;
        props.to_state_id(block)
    } else if CampfireBlock::is_lit_campfire(block, state.id) {
        let mut props = CampfireLikeProperties::from_state_id(state.id);
        props.lit = false;
        world.sync_world_event(WorldEvent::SoundExtinguishFire, pos, 0);
        world.emit_game_event_with_context(
            GameEvent::BlockChange.name(),
            pos.to_centered_f64(),
            &GameEventContext {
                source_entity: owner,
            },
        );
        world.set_block_state(&pos, props.to_state_id(block), BlockFlags::NOTIFY_ALL);
        return;
    } else {
        return;
    };

    world.set_block_state(&pos, unlit, BlockFlags::NOTIFY_ALL);
    world.play_block_sound(Sound::BlockCandleExtinguish, SoundCategory::Blocks, pos);
    world.emit_game_event(GameEvent::BlockChange.name(), pos.to_centered_f64());
}

/// Hurts water sensitive entities and puts out burning ones within splash range.
pub(crate) fn affect_entities_around(
    potion: &dyn EntityBase,
    world: &Arc<World>,
    stack: &ItemStack,
    owner: Option<&dyn EntityBase>,
) {
    let hurts_water_sensitive = hurts_water_sensitive_entities(stack);
    let extinguishes = potion_has_tag(
        stack,
        crystal_data::tag::Potion::MINECRAFT_EXTINGUISHES_ENTITIES,
    );
    if !hurts_water_sensitive && !extinguishes {
        return;
    }
    let potion_entity = potion.get_entity();
    let potion_pos = potion_entity.pos.load();
    let search_box =
        potion_entity
            .bounding_box
            .load()
            .expand(SPLASH_RANGE, SPLASH_HEIGHT, SPLASH_RANGE);
    for entity in world.get_all_at_box(&search_box) {
        if entity.get_living_entity().is_none()
            || !(entity.is_sensitive_to_water() || entity.is_on_fire())
            || entity
                .get_entity()
                .pos
                .load()
                .squared_distance_to_vec(&potion_pos)
                >= SPLASH_RANGE_SQ
        {
            continue;
        }
        if hurts_water_sensitive && entity.is_sensitive_to_water() {
            entity.damage_with_context(
                entity.as_ref(),
                1.0,
                crystal_data::damage::DamageType::INDIRECT_MAGIC,
                None,
                Some(potion),
                owner,
            );
        }
        // Health counts, so a target the water just killed isn't put out.
        if extinguishes
            && entity.is_on_fire()
            && entity
                .get_living_entity()
                .is_some_and(crate::entity::living::LivingEntity::is_alive)
        {
            entity.extinguish_fire();
        }
    }
}

pub(crate) fn extinguish_fire_if_water_potion(
    world: &Arc<World>,
    hit: &ProjectileHit,
    stack: &ItemStack,
    potion: &dyn EntityBase,
    owner: Option<&dyn EntityBase>,
) {
    if let ProjectileHit::Block { pos, face, .. } = hit
        && potion_has_tag(stack, tag::Potion::MINECRAFT_DOUSES_FIRE)
    {
        let adjacent = pos.offset(face.to_offset());
        douse_fire(world, adjacent, potion, owner);
        douse_fire(world, *pos, potion, owner);
        for neighbor in [
            adjacent.north(),
            adjacent.east(),
            adjacent.south(),
            adjacent.west(),
        ] {
            douse_fire(world, neighbor, potion, owner);
        }
    }
}

impl EntityBase for SplashPotionEntity {
    fn hurt_knockback_direction(&self, hurt: &Entity) -> Option<(f64, f64)> {
        super::knockback_away_from(self.get_entity(), hurt)
    }

    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.thrown.owner)
    }

    fn init_data_tracker(&self) {
        let entity = self.get_entity();
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // Sync the item stack
        entity.set_synced_data(
            crystal_data::tracked_data::splash_potion::ITEM_STACK,
            ItemStackSerializer::from(stack.clone()),
        );
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(item) = stack.to_nbt() {
            nbt.put_compound("Item", item);
        }
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        if let Some(stack) = nbt
            .get_compound("Item")
            .and_then(ItemStack::read_item_stack)
        {
            self.set_item_stack(stack.copy_with_count(1));
            self.init_data_tracker();
        }
    }

    fn remove_custom_nbt(&self, removed: &[Box<str>]) {
        if removed.iter().any(|key| key.as_ref() == "Item") {
            self.set_item_stack(ItemStack::new(1, &Item::SPLASH_POTION));
            self.init_data_tracker();
        }
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        self.thrown.process_tick(caller, server);
    }

    fn get_entity(&self) -> &Entity {
        self.thrown.get_entity()
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }
    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    fn on_hit(&self, hit: ProjectileHit) {
        let entity = self.get_entity();
        let world = entity.world.load();
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        let owner = self.thrown.owner.get(&world);
        extinguish_fire_if_water_potion(&world, &hit, &stack, self, owner.as_deref());
        affect_entities_around(self, &world, &stack, owner.as_deref());
        let search_box =
            entity
                .bounding_box
                .load()
                .expand(SPLASH_RANGE, SPLASH_HEIGHT, SPLASH_RANGE);
        rehydrate_axolotls_around(&world, &stack, &search_box);

        let block_pos = entity.block_pos.load();
        let effects = PotionContents::read_potion_effects(&stack);
        if !effects.is_empty() {
            self.on_hit_as_potion(&world, &hit, &stack, owner.as_deref(), &effects);
        }

        let color = stack
            .get_data_component::<PotionContentsImpl>()
            .and_then(|contents| contents.custom_color)
            .unwrap_or_else(|| {
                let mut rgb = [0; 3];
                let mut total_weight = 0;
                for &(effect, _, amplifier, _, visible, _) in &effects {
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
            });
        let (particles, sound) = if base_potion(&stack).is_some_and(|potion| {
            potion
                .effects
                .iter()
                .any(|effect| effect.effect_type.instantaneous)
        }) {
            (
                WorldEvent::ParticlesInstantPotionSplash,
                WorldEvent::SoundInstantPotionSplash,
            )
        } else {
            (
                WorldEvent::ParticlesSpellPotionSplash,
                WorldEvent::SoundSpellPotionSplash,
            )
        };
        world.sync_world_event(particles, block_pos, color);
        if !entity.is_silent() {
            world.sync_world_event(sound, block_pos, 0);
        }
        world.send_to_tracking_players_bedrock(
            entity,
            &SActorEvent {
                target_runtime_id: (entity.entity_id as u64).into(),
                event_id: ActorEventID::Death,
                data: 0.into(),
                fire_at_position: None,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use crystal_util::math::vector3::Vector3;

    use crystal_data::{
        data_component::DataComponent, data_component_impl::PotionContentsImpl, entity::EntityType,
        item::Item, potion::Potion,
    };

    use super::*;
    use crate::entity::{ai::test_support::world, passive::axolotl::AxolotlEntity};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn potion_stack(potion: &Potion) -> ItemStack {
        ItemStack::new_with_component(
            1,
            &Item::SPLASH_POTION,
            vec![(
                DataComponent::PotionContents,
                Some(Box::new(PotionContentsImpl {
                    potion_id: Some(i32::from(potion.id)),
                    custom_color: None,
                    custom_effects: Vec::new(),
                    custom_name: None,
                }) as Box<_>),
            )],
        )
    }

    fn axolotl_at(world: &Arc<crate::world::World>, x: f64, y: f64) -> Arc<AxolotlEntity> {
        let axolotl = AxolotlEntity::new(Entity::new(
            world.clone(),
            Vector3::new(x, y, 0.0),
            &EntityType::AXOLOTL,
        ));
        axolotl
            .get_entity()
            .air_supply
            .store(100, Ordering::Relaxed);
        world.spawn_entity(axolotl.clone());
        axolotl
    }

    #[tokio::test]
    async fn a_thrown_water_potion_rehydrates_the_axolotls_it_lands_next_to() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let throw = |stack: ItemStack| {
            let potion = SplashPotionEntity::new(Entity::new(
                world.clone(),
                Vector3::new(0.0, 64.0, 0.0),
                &EntityType::SPLASH_POTION,
            ));
            *potion
                .item_stack
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
            potion.on_hit(crate::entity::projectile::ProjectileHit::Block {
                pos: BlockPos(Vector3::new(0, 63, 0)),
                face: crystal_data::BlockDirection::Up,
                hit_pos: Vector3::new(0.0, 64.0, 0.0),
                normal: Vector3::new(0.0, 1.0, 0.0),
                world_border: false,
            });
        };
        let air =
            |axolotl: &Arc<AxolotlEntity>| axolotl.get_entity().air_supply.load(Ordering::Relaxed);
        let near = axolotl_at(&world, 2.0, 64.0);
        let far = axolotl_at(&world, 9.0, 64.0);

        throw(potion_stack(&Potion::AWKWARD));
        let awkward = (air(&near), air(&far));
        throw(potion_stack(&Potion::WATER));
        let water = (air(&near), air(&far));
        near.get_entity().air_supply.store(100, Ordering::Relaxed);
        let lingering = super::super::lingering_potion::LingeringPotionEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::LINGERING_POTION,
        ));
        lingering.set_item_stack(potion_stack(&Potion::WATER));
        lingering.on_hit(crate::entity::projectile::ProjectileHit::Block {
            pos: BlockPos(Vector3::new(0, 63, 0)),
            face: crystal_data::BlockDirection::Up,
            hit_pos: Vector3::new(0.0, 64.0, 0.0),
            normal: Vector3::new(0.0, 1.0, 0.0),
            world_border: false,
        });
        let lingering_water = (air(&near), air(&far));
        world.level.shutdown().await;

        assert_eq!(awkward, (100, 100));
        assert_eq!(water, (1900, 100));
        assert_eq!(lingering_water, (1900, 100));
        Ok(())
    }
}
