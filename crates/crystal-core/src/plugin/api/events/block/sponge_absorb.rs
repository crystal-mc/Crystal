use std::sync::Arc;

use crystal_macros::{Event, cancellable};
use crystal_util::math::position::BlockPos;

use crate::world::World;

/// An event that occurs when a sponge absorbs water.
#[cancellable]
#[derive(Event, Clone)]
pub struct SpongeAbsorbEvent {
    pub world: Arc<World>,
    pub block_pos: BlockPos,
}

impl SpongeAbsorbEvent {
    #[must_use]
    pub const fn new(world: Arc<World>, block_pos: BlockPos) -> Self {
        Self {
            world,
            block_pos,
            cancelled: false,
        }
    }
}
