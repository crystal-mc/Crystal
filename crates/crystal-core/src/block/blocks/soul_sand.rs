use crystal_macros::crystal_block;

use crate::block::{BlockBehaviour, PathComputationType};

#[crystal_block("minecraft:soul_sand")]
pub struct SoulSandBlock;

impl BlockBehaviour for SoulSandBlock {
    fn is_pathfindable(
        &self,
        _state: &crystal_data::BlockState,
        _computation_type: PathComputationType,
    ) -> bool {
        false
    }
}
