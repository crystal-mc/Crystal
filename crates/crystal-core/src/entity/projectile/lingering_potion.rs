use std::sync::{Arc, RwLock};

use crystal_data::{entity::EntityType, item::Item, item_stack::ItemStack};
use crystal_nbt::compound::NbtCompound;
use crystal_protocol::codec::item_stack_seralizer::ItemStackSerializer;

use super::{
    ProjectileHit, ThrownItemEntity,
    owner::ProjectileOwner,
    splash_potion::{apply_water_potion_effects, play_potion_break},
};
use crate::{
    entity::{Entity, EntityBase, area_effect_cloud::AreaEffectCloudEntity},
    item::potion::{PotionContents, PotionEffect},
    plugin::api::events::entity::lingering_potion_splash::LingeringPotionSplashEvent,
    server::Server,
    world::World,
};

const GRAVITY: f64 = 0.05;

pub struct LingeringPotionEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl LingeringPotionEntity {
    pub fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::LINGERING_POTION)),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::LINGERING_POTION)),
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
        world: &Arc<World>,
        hit: &ProjectileHit,
        stack: &ItemStack,
        effects: &[PotionEffect],
        owner: Option<&dyn EntityBase>,
    ) {
        let block_pos = self.get_entity().block_pos.load();
        if world.cancelled_by_plugin(|| {
            LingeringPotionSplashEvent::new(
                self.get_entity().entity_id,
                block_pos,
                stack.item.registry_key.to_string(),
            )
        }) {
            return;
        }

        let cloud_pos = match hit {
            ProjectileHit::Entity { entity, .. } => entity.get_entity().pos.load(),
            ProjectileHit::Block { .. } => self.get_entity().pos.load(),
        };
        let cloud_entity = Entity::new(world.clone(), cloud_pos, &EntityType::AREA_EFFECT_CLOUD);
        let cloud = AreaEffectCloudEntity::create_lingering(
            cloud_entity,
            stack.clone(),
            effects.to_vec(),
            owner
                .and_then(EntityBase::get_living_entity)
                .map(|living| &living.entity),
        );
        world.spawn_entity(cloud);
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

        entity.set_synced_data(
            crystal_data::tracked_data::lingering_potion::ITEM_STACK,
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
            self.set_item_stack(ItemStack::new(1, &Item::LINGERING_POTION));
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
        apply_water_potion_effects(self, &world, &hit, &stack, owner.as_deref());

        let effects = PotionContents::read_potion_effects(&stack);
        if !effects.is_empty() {
            self.on_hit_as_potion(&world, &hit, &stack, &effects, owner.as_deref());
        }
        play_potion_break(&world, entity, &stack, &effects);
    }
}
