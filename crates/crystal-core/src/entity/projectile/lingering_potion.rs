use crate::entity::projectile::owner::ProjectileOwner;
use std::sync::RwLock;

use crate::entity::projectile::splash_potion::{
    affect_entities_around, extinguish_fire_if_water_potion, rehydrate_axolotls_around,
};
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity},
    server::Server,
};
use crystal_data::entity::EntityStatus;
use crystal_data::item_stack::ItemStack;
use crystal_data::world::WorldEvent;
use crystal_protocol::bedrock::server::actor_event::ActorEventID;
use crystal_protocol::java::client::play::CWorldEvent;
use crystal_util::math::position::BlockPos;
use crystal_util::math::vector2::{Vector2, to_chunk_pos};
use crystal_util::math::vector3::Vector3;
use uuid::Uuid;

const GRAVITY: f64 = 0.05;

pub struct LingeringPotionEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl LingeringPotionEntity {
    pub fn new(entity: Entity) -> Self {
        entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(
                1,
                &crystal_data::item::Item::LINGERING_POTION,
            )),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        thrown.entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));
        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(
                1,
                &crystal_data::item::Item::LINGERING_POTION,
            )),
        }
    }

    pub fn set_item_stack(&self, item_stack: ItemStack) {
        let mut write = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *write = item_stack;
    }
}

impl EntityBase for LingeringPotionEntity {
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

        // Sync the item stack so the client renders the correct potion type
        entity.set_synced_data(
            crystal_data::tracked_data::lingering_potion::ITEM_STACK,
            crystal_protocol::codec::item_stack_seralizer::ItemStackSerializer::from(stack.clone()),
        );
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

    #[allow(clippy::too_many_lines)]
    fn on_hit(&self, hit: crate::entity::projectile::ProjectileHit) {
        let world = self.get_entity().world.load();
        let hit_pos = hit.hit_pos();

        // Read stored item stack and compute potion effects
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        // Play impact particles
        world.send_entity_status(self.get_entity(), EntityStatus::Death, ActorEventID::Death);

        let effects = crate::item::potion::PotionContents::read_potion_effects(&stack);

        let owner = self.thrown.owner.get(&world);
        affect_entities_around(self, &world, &stack, owner.as_deref());
        let search_box = self.get_entity().bounding_box.load().expand(4.0, 2.0, 4.0);
        rehydrate_axolotls_around(&world, &stack, &search_box);

        // Play splash/break particles & sound. Vanilla broadcasts these even for
        // effect-less potions; only the cloud is skipped.
        let mut color = 0x385dc6; // default water-like color
        if let Some(pc) =
            stack.get_data_component::<crystal_data::data_component_impl::PotionContentsImpl>()
        {
            if let Some(c) = pc.custom_color {
                color = c;
            } else if !effects.is_empty() {
                let mut r_sum = 0.0;
                let mut g_sum = 0.0;
                let mut b_sum = 0.0;
                let count = effects.len() as f32;
                for (eff, _, _, _, _, _) in &effects {
                    let c = eff.color;
                    r_sum += ((c >> 16) & 0xFF) as f32;
                    g_sum += ((c >> 8) & 0xFF) as f32;
                    b_sum += (c & 0xFF) as f32;
                }
                let r = (r_sum / count) as i32;
                let g = (g_sum / count) as i32;
                let b = (b_sum / count) as i32;
                color = (r << 16) | (g << 8) | b;
            }
        } else if !effects.is_empty() {
            let mut r_sum = 0.0;
            let mut g_sum = 0.0;
            let mut b_sum = 0.0;
            let count = effects.len() as f32;
            for (eff, _, _, _, _, _) in &effects {
                let c = eff.color;
                r_sum += ((c >> 16) & 0xFF) as f32;
                g_sum += ((c >> 8) & 0xFF) as f32;
                b_sum += (c & 0xFF) as f32;
            }
            let r = (r_sum / count) as i32;
            let g = (g_sum / count) as i32;
            let b = (b_sum / count) as i32;
            color = (r << 16) | (g << 8) | b;
        }

        let has_instant = effects.iter().any(|(e, _, _, _, _, _)| {
            e.id == crystal_data::effect::StatusEffect::INSTANT_DAMAGE.id
                || e.id == crystal_data::effect::StatusEffect::INSTANT_HEALTH.id
        });
        let event_id = if has_instant { 2007 } else { 2002 };
        let block_pos = BlockPos(Vector3::new(
            hit_pos.x.floor() as i32,
            hit_pos.y.floor() as i32,
            hit_pos.z.floor() as i32,
        ));
        let chunk_pos = to_chunk_pos(&Vector2::new(block_pos.0.x, block_pos.0.z));
        world.broadcast_to_chunk(
            chunk_pos,
            &CWorldEvent::new(event_id, block_pos, color, false),
        );
        // Vanilla `AbstractThrownPotion.onHit`: break sound 1053/1054 unless silent.
        if !self.get_entity().is_silent() {
            world.sync_world_event(
                if has_instant {
                    WorldEvent::SoundInstantPotionSplash
                } else {
                    WorldEvent::SoundSpellPotionSplash
                },
                block_pos,
                0,
            );
        }

        // Spawn and configure an `AreaEffectCloud` entity
        extinguish_fire_if_water_potion(&world, &hit, &stack, self, owner.as_deref());
        if effects.is_empty() {
            return;
        }

        if let Some(server) = world.server.upgrade() {
            let mut event = crate::plugin::api::events::entity::lingering_potion_splash::LingeringPotionSplashEvent::new(
                self.get_entity().entity_id,
                block_pos,
                stack.item.registry_key.to_string(),
            );
            event = server.plugin_manager.fire_blocking(&server, event);
            if event.cancelled {
                return;
            }
        }

        // Vanilla `ThrownLingeringPotion.onHitAsPotion`: cloud at the hit entity's
        // position on an entity hit, else at the projectile; owner is the thrower.
        let cloud_pos = match &hit {
            crate::entity::projectile::ProjectileHit::Entity { entity, .. } => {
                entity.get_entity().pos.load()
            }
            crate::entity::projectile::ProjectileHit::Block { .. } => self.get_entity().pos.load(),
        };
        let cloud_entity = crate::entity::Entity::from_uuid(
            Uuid::new_v4(),
            world.clone(),
            cloud_pos,
            &crystal_data::entity::EntityType::AREA_EFFECT_CLOUD,
        );
        let cloud = crate::entity::area_effect_cloud::AreaEffectCloudEntity::create(
            cloud_entity,
            stack,
            effects,
            600,
            3.0,
            20,
            10,
            -0.5,
            0,
            owner.as_deref().map(<dyn EntityBase>::get_entity),
        );

        world.spawn_entity(cloud);
    }
}
