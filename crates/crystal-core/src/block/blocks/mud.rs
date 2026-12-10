use crystal_macros::crystal_block;

use crate::block::{BlockBehaviour, PathComputationType};

#[crystal_block("minecraft:mud")]
pub struct MudBlock;

impl BlockBehaviour for MudBlock {
    fn is_pathfindable(
        &self,
        _state: &crystal_data::BlockState,
        _computation_type: PathComputationType,
    ) -> bool {
        false
    }
}
