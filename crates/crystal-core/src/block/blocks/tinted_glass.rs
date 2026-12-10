use crystal_macros::crystal_block;

use crate::block::BlockBehaviour;

#[crystal_block("minecraft:tinted_glass")]
pub struct TintedGlassBlock;

impl BlockBehaviour for TintedGlassBlock {}
