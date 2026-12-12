use crystal_data::{
    Block,
    block_properties::{
        DispenserLikeProperties, EastRedstone, Facing, NorthRedstone, RedstoneWireLikeProperties,
        SouthRedstone, TargetProperties, WestRedstone,
    },
};
use crystal_gametest::{GameTestContext, GameTestResult};
use crystal_util::math::{position::BlockPos, vector3::Vector3};

pub(super) async fn test_target_block_projectile_hit(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 4, 5).await?;
    test.build_floor(5, 5, &Block::STONE).await?;

    let wire_pos = BlockPos::new(2, 1, 1);
    let target_pos = BlockPos::new(2, 1, 2);
    let dispenser_pos = BlockPos::new(2, 1, 3);
    let power_pos = BlockPos::new(1, 1, 3);

    let mut wire_props = RedstoneWireLikeProperties::default(&Block::REDSTONE_WIRE);
    wire_props.north = NorthRedstone::Side;
    wire_props.south = SouthRedstone::Side;
    wire_props.east = EastRedstone::None;
    wire_props.west = WestRedstone::None;
    test.set_block(&wire_pos, wire_props.to_state_id(&Block::REDSTONE_WIRE))
        .await?;
    test.set_block_default(&target_pos, &Block::TARGET).await?;

    let mut dispenser_props = DispenserLikeProperties::default(&Block::DISPENSER);
    dispenser_props.facing = Facing::North;
    test.set_block(
        &dispenser_pos,
        dispenser_props.to_state_id(&Block::DISPENSER),
    )
    .await?;
    test.set_container_item(&dispenser_pos, 0, "minecraft:snowball", 1)
        .await?;

    test.set_block_default(&power_pos, &Block::REDSTONE_BLOCK)
        .await?;

    test.start_sequence()
        .then_idle(6)
        .then_execute(move |test| async move {
            let target_state = test.block_state_id(&target_pos).await;
            let target_props = TargetProperties::from_state_id(target_state);
            test.assert_true(
                target_props.power > 0,
                "expected target block power > 0 after snowball impact",
            )?;

            let wire_state = test.block_state_id(&wire_pos).await;
            let wire_props = RedstoneWireLikeProperties::from_state_id(wire_state);
            test.assert_true(
                wire_props.power > 0,
                "expected redstone wire adjacent to hit target block to be powered (> 0)",
            )
        })
        .then_idle(10)
        .then_execute(move |test| async move {
            let target_state = test.block_state_id(&target_pos).await;
            let target_props = TargetProperties::from_state_id(target_state);
            test.assert_true(
                target_props.power == 0,
                format!(
                    "expected target block power to reset to 0 after scheduled tick, found {}",
                    target_props.power
                ),
            )?;

            let wire_state = test.block_state_id(&wire_pos).await;
            let wire_props = RedstoneWireLikeProperties::from_state_id(wire_state);
            test.assert_true(
                wire_props.power == 0,
                format!(
                    "expected redstone wire to de-energize to 0 after target reset, found {}",
                    wire_props.power
                ),
            )
        })
        .then_succeed();
    Ok(())
}

/// An arrow stuck in a block that is broken falls and sticks in the block below it.
pub(super) async fn test_arrow_falls_onto_block_below(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 4, 5).await?;
    test.build_floor(5, 5, &Block::STONE).await?;
    let support_pos = BlockPos::new(2, 2, 2);
    test.set_block_default(&support_pos, &Block::STONE).await?;
    test.spawn_entity("minecraft:arrow", Vector3::new(2.5, 3.2, 2.5))
        .await?;

    test.start_sequence()
        .then_idle(20)
        .then_execute(move |test| async move {
            test.assert_entity_present_in_box(
                "minecraft:arrow",
                BlockPos::new(0, 3, 0),
                BlockPos::new(5, 4, 5),
            )
            .await?;
            test.set_air(&support_pos).await
        })
        .then_idle(40)
        .then_execute(|test| async move {
            test.assert_entity_present_in_box(
                "minecraft:arrow",
                BlockPos::new(0, 1, 0),
                BlockPos::new(5, 2, 5),
            )
            .await
        })
        .then_succeed();
    Ok(())
}

pub(super) async fn test_tipped_arrow_potion_decay(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 4, 5).await?;
    let position = BlockPos::new(2, 1, 2);
    test.set_block_default(&position, &Block::STONE).await?;
    test.execute_command(
        &position,
        r#"summon minecraft:arrow ~ ~0.25 ~ {inGround:1b,item:{id:"minecraft:tipped_arrow",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:poison"}}}}"#,
    )
    .await?;

    test.start_sequence()
        .then_idle(580)
        .then_execute(move |test| async move {
            let matched = test.execute_command(
                &position,
                r#"execute if data entity @e[type=minecraft:arrow,distance=..2,limit=1] item{id:"minecraft:tipped_arrow"}"#,
            )
            .await?;
            test.assert_true(matched == 1, "expected a tipped arrow before potion decay")
        })
        .then_idle(40)
        .then_execute(move |test| async move {
            let matched = test.execute_command(
                &position,
                r#"execute if data entity @e[type=minecraft:arrow,distance=..2,limit=1] item{id:"minecraft:arrow"}"#,
            )
            .await?;
            test.assert_true(matched == 1, "expected a plain arrow after potion decay")
        })
        .then_succeed();
    Ok(())
}

pub(super) async fn test_splash_potion_hitboxes(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(7, 7, 5).await?;
    test.build_floor(7, 5, &Block::STONE).await?;

    let impact = BlockPos::new(1, 3, 2);
    let target = BlockPos::new(4, 1, 2);
    test.set_block_default(&impact, &Block::STONE).await?;
    test.execute_command(&target, "summon minecraft:cow ~ ~ ~ {NoAI:1b}")
        .await?;
    test.execute_command(
        &impact,
        r#"summon minecraft:splash_potion ~ ~1.5 ~ {Motion:[0.0d,-0.5d,0.0d],Item:{id:"minecraft:splash_potion",count:1,components:{"minecraft:potion_duration_scale":0.5f,"minecraft:potion_contents":{custom_effects:[{id:"minecraft:speed",duration:600},{id:"minecraft:weakness",duration:100}]}}}}"#,
    )
    .await?;

    test.start_sequence()
        .then_idle(3)
        .then_execute(move |test| async move {
            let speed = test.execute_command(
                &target,
                r#"execute if data entity @e[type=minecraft:cow,distance=..1,limit=1] active_effects[{id:"minecraft:speed"}]"#,
            ).await?;
            test.assert_true(speed == 1, "expected the cow's hitbox to catch the splash")?;
            let unaffected = test.execute_command(
                &target,
                r#"execute if entity @e[type=minecraft:cow,distance=..1,limit=1,nbt=!{active_effects:[{id:"minecraft:weakness"}]}]"#,
            ).await?;
            test.assert_true(unaffected == 1, "expected weakness of 20 ticks or less to be skipped")
        })
        .then_succeed();
    Ok(())
}

pub(super) async fn test_lingering_potion_cloud(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(9, 5, 9).await?;
    test.build_floor(9, 9, &Block::STONE).await?;

    let impact = BlockPos::new(4, 1, 4);
    for (pos, tag) in [
        (BlockPos::new(3, 1, 4), "cloud_near"),
        (BlockPos::new(6, 1, 4), "cloud_edge"),
        (BlockPos::new(4, 2, 5), "cloud_above"),
    ] {
        test.execute_command(
            &pos,
            &format!(r#"summon minecraft:cow ~ ~ ~ {{NoAI:1b,NoGravity:1b,Tags:["{tag}"]}}"#),
        )
        .await?;
    }
    test.execute_command(
        &impact,
        r#"summon minecraft:lingering_potion ~ ~1 ~ {Motion:[0.0d,-0.5d,0.0d],Item:{id:"minecraft:lingering_potion",count:1,components:{"minecraft:potion_duration_scale":0.5f,"minecraft:potion_contents":{custom_effects:[{id:"minecraft:speed",duration:200}]}}}}"#,
    )
    .await?;

    test.start_sequence()
        .then_idle(7)
        .then_execute(move |test| async move {
            let cloud = test.execute_command(
                &impact,
                "execute if entity @e[type=minecraft:area_effect_cloud,distance=..1]",
            ).await?;
            test.assert_true(cloud == 1, "expected an effect cloud after the bottle broke")?;
            let unaffected = test.execute_command(
                &impact,
                r#"execute unless entity @e[type=minecraft:cow,distance=..3,nbt={active_effects:[{id:"minecraft:speed"}]}]"#,
            ).await?;
            test.assert_true(unaffected == 1, "the cloud must wait before applying effects")
        })
        .then_idle(23)
        .then_execute(move |test| async move {
            for tag in ["cloud_near", "cloud_edge"] {
                let affected = test.execute_command(
                    &impact,
                    &format!(r#"execute if entity @e[type=minecraft:cow,tag={tag},distance=..3,nbt={{active_effects:[{{id:"minecraft:speed"}}]}}]"#),
                ).await?;
                test.assert_true(affected == 1, format!("expected a lasting effect on {tag}"))?;
            }
            let above = test.execute_command(
                &impact,
                r#"execute if entity @e[type=minecraft:cow,tag=cloud_above,distance=..3,nbt=!{active_effects:[{id:"minecraft:speed"}]}]"#,
            ).await?;
            test.assert_true(above == 1, "the cloud must miss the cow above its hitbox")
        })
        .then_succeed();
    Ok(())
}
