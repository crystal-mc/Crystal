use crystal_macros::crystal_block;

use crate::block::BlockBehaviour;

#[crystal_block("minecraft:structure_void")]
pub struct StructureVoidBlock;

impl BlockBehaviour for StructureVoidBlock {}
