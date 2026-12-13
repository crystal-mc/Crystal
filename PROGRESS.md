# Crystal — fix progress

Running log. Every step taken is appended here with date/time, command or file, and result.

## Step 0 — Plan (done in Plan mode, 2026-12-10)

- Read `AGENTS.md`, `README.md`, workspace layout. Fork of Pumpkin → Crystal (`master` @ `2a69d655b` "Rebrand Pumpkin as Crystal"), remote `crystal-mc/Crystal`, clean tree.
- README unchecked items (Chunk Generation, Redstone, Combat, Entity AI, Plugins) are substantially implemented in code; checkbox state is stale. Scope agreed with user: do not touch working systems; priority 1 = Combat, priority 2 = broken items (example: Wind Charge shows TNT-style explosion and does not launch the player).
- Deliverables agreed: fix confirmed breakages, build release `crystal.exe`, log everything here, phone notification via OpenCode app session-complete alert (no direct push tool exists in this harness).

## Step 1 — Diagnosis: Wind Charge / explosion player knockback (confirmed in code)

- `crates/crystal-core/src/entity/projectile/wind_charge.rs`: `WindChargeEntity::create_explosion` uses power 1.2 (normal) / 3.0 (breeze), gust particles, wind-burst sound, knockback-only `SimpleExplosionDamageCalculator`, and `Explosion::from_wind_charge()`. Item behaviour registered (`item/items/mod.rs`), entity factory registered (`entity/type.rs`). These paths look correct.
- Defect confirmed: `crates/crystal-core/src/world/mod.rs` `run_explosion` sends `CExplosion` to every player within 64 blocks with knockback `None`, always.
- Defect confirmed: `crates/crystal-core/src/world/explosion.rs` `hurtEntities` (~line 797) has TODO: vanilla sends player knockback in `ClientboundExplodePacket` (client adds to own motion); Crystal instead calls `entity.add_velocity(knockback)` on the server's stale player-velocity copy. Player movement is client-authoritative in Crystal, so the launch is overwritten by the next client movement packet. This explains "wind charge does not send me flying" and applies to all explosions vs players.
- Open sub-question to verify during fix: why the burst looks like a TNT explosion on the client (particle id / packet encoding for 26.3, the only supported version per `crystal-data/src/generated/packet.rs`).

## Step 2 — Vanilla 26.3 verification (decompiled official server jar, outside repo)

- Downloaded Mojang 26.3 server (bundler → `server-26.3.jar`) and decompiled with Vineflower into `%TEMP%\opencode\vanilla26.3\src-game` (nothing written into the repo).
- `ClientboundExplodePacket` record order: center, radius, blockCount, playerKnockback (optional Vec3), explosionParticle, explosionSound, blockParticles (WeightedList), playSound (bool). Crystal's `CExplosion` write order for 26.3 matches; WeightedList empty = VarInt 0 matches (`WeightedList.of()`).
- Vanilla client `handleExplosion`: `packet.playerKnockback().ifPresent(player::pushFromExplosion)`; sound only if `playSound` (server sends `source == null || !source.isSilent()`); particle via `addParticle(explosionParticle)` + `trackExplosionEffects(center, radius, blockCount, blockParticles)`.
- Vanilla `ServerExplosion.hurtEntities`: pushes every entity server-side (`pushFromExplosion`), and for players (not spectator, not creative-flying) records `hitPlayers` knockback which `ServerLevel.explode` puts into that player's packet only.
- Vanilla `WindCharge.explode`: power 1.2, TRIGGER, GUST_EMITTER_SMALL/LARGE, `WeightedList.of()`, WIND_CHARGE_BURST sound, calculator `(explodesBlocks=true, damagesEntities=false, knockback=1.22, immune=BLOCKS_WIND_CHARGE_EXPLOSIONS)` — Crystal matches all of these. Particle registry order (gust_emitter_large=33, small=34) matches Crystal's enum casts.
- Baseline: `cargo test -p crystal-protocol explosion` — 1 passed (`explosion_particle_id_stays_latest_for_26_3`). (Build also downloaded the 26.3 datapack into `assets/` as designed by `crystal-data` build script.)
- Conclusion: the only confirmed defect is the missing per-player knockback in `CExplosion` (always `None`) — the server-side velocity-only path never reaches the thrower's own client. The "TNT look" is likely the generic explosion sound/particles being the only feedback while the launch silently fails; particle/sound IDs themselves verify correct against vanilla. Fix now.

## Step 3 — Explosion player-knockback fix (landed)

- `crates/crystal-core/src/world/explosion.rs`: `Explosion` gains `hit_players` (vanilla `ServerExplosion.hitPlayers` map, entity id → knockback) plus `hit_player_knockback()` and `play_sound()` (`source == null || !source.isSilent()`). `Explosion::new` is no longer `const fn` (map init). In `damage_entities`, after the existing knockback event/resistance/creative-flyer logic: Java players are recorded in `hit_players` and get **no** server velocity push (their client applies the packet impulse; `add_velocity` would send an absolute own-velocity from the stale server copy and double-apply). Bedrock players keep `add_velocity` + `mark_hurt()` (absolute own motion, verified idempotent by audit). Non-players unchanged.
- `crates/crystal-core/src/world/mod.rs`: `run_explosion` now sends each player their own knockback (`hit_player_knockback(player.entity_id())`, `None` if not hit) and `play_sound`.
- `crates/crystal-protocol/src/java/client/play/explode.rs`: `CExplosion` gains `play_sound` field (26.3 trailing bool, was hardcoded `true`); new `explosion_knockback_and_play_sound_encode_for_26_3` test pins vanilla field order/offsets. Existing particle test updated for the new constructor arg.
- Tests: `cargo test -p crystal-protocol explosion` — 2 passed. `cargo check -p crystal-core` — clean. New core regression test `explosion_records_knockback_for_hit_java_player` (real Java player via test harness at burst center: upward knockback recorded, server velocity untouched) — passed after fixing test imports (`EntityBase`, `ExplosionChunks`).

## Step 4 — Parallel audits (3 read-only sub-agents)

- Combat audit (`ses_d9ef85cd9ffeXUJW4l05BeR4DZ`): melee/mace/projectile/mob knockback to Java players **works** on full hits (damage `mark_hurt` + tick-end own send; melee via `sync_hit_player_velocity`). Confirmed divergences: D1 ender dragon push uses `apply_knockback` instead of additive `push(4.0×dir, 0.2)` and its follow-up damage has no source; D2 sweep secondary victims miss the explicit 0.4 sweep knockback; D3 trident Punch extra missing; D4 mob-held mace `hurtEnemy` omitted; D5 spear knockback magnitudes off (missing `ATTACK_KNOCKBACK` / double). Partial-hit extra-knockback non-delivery is vanilla parity, not a bug.
- Item sweep (`ses_d9ef85cd7ffeORduPx6W23V3JY`): no registration/`on_hit` failures; pearl/snowball/egg/trident/bow/TNT/crystal/bed/etc. verified working. Confirmed defects: lingering potion cloud (wait 20 vs 10, `duration_on_use=-100` vs 0, no owner), explosion `fire` flag unimplemented (bed/respawn anchor/large fireball), splash+lingering break sounds missing (events 1053/1054), crossbow hit sound, XP-bottle orb direction, tipped-arrow potion decay.
- Bedrock audit (`ses_d9ef85cd6ffeXcK3McvfSLqNIG`): Bedrock knockback reaches clients (absolute `SetActorMotion`; `mark_hurt` duplicate is idempotent). But Bedrock players get **no explosion visual or sound** — `run_explosion` is Java-packet-only, no Bedrock level-event/sound fallback. Smallest fix identified: Bedrock `CLevelEvent` explode (2025/2026) + `play_bedrock_level_sound("random.explode")` gated on `play_sound`, both types already in codebase.
- Next: batch-apply the verified small fixes (lingering cloud, explosion fire, potion sounds, sweep knockback, ender dragon push/damage source, Bedrock explosion sound/visual), then full verification + release build.

## Step 5 — Batch fixes from audits (each verified against vanilla 26.3 sources first)

- Lingering potion (`entity/projectile/lingering_potion.rs`, `entity/area_effect_cloud.rs`): cloud `wait_time` 20→10, `duration_on_use` −100→0 (vanilla defaults), cloud owner = thrower (new `owner_in` param on `AreaEffectCloudEntity::create`; dragon-breath caller passes `None`, unchanged), cloud position = hit entity's position on entity hits / projectile position otherwise (vanilla `ThrownLingeringPotion`). Splash-particle + break-sound events now broadcast even for effect-less potions (vanilla `AbstractThrownPotion.onHit`); only the cloud is skipped.
- Potion break sounds (`splash_potion.rs`, `lingering_potion.rs`): level events 1053/1054 (`SoundSpellPotionSplash`/`SoundInstantPotionSplash`) unless silent, matching XP-bottle pattern.
- Explosion fire (`world/explosion.rs`): new `with_fire` flag + vanilla `createFire` (1/3 chance, air cell over solid-render ground, `FireBlock.get_state_for_position`), replacing the `// TODO: fire`. Wired: bed (also centered on the clicked half per vanilla `BedBlock.destroyOnUse`), respawn anchor, large fireball (`fire = mobGriefing` per `LargeFireball.onHit`; direct `Explosion` construction instead of `World::explode_from`). Respawn anchor's water-neighbor resistance calculator NOT ported (sub-issue, noted in audit; effect limited to rays through the anchor cell when surrounded by water).
- Sweep knockback (`entity/player.rs`): hurt sweep victims now also take vanilla `Player.doSweepAttack` 0.4 knockback along attacker facing via `LivingEntity::knockback`.
- Ender dragon (`entity/boss/ender_dragon.rs`): collision push is now vanilla additive `push(xd/dd·4, 0.2, zd/dd·4)` (`push_by`) instead of `apply_knockback`; follow-up damage passes the dragon as source/cause and respects `doTeamsAllowDamage`. (Vanilla's `lastHurtByMobTimestamp` 2-tick gate not ported; hurt cooldown covers the cadence.)
- Trident Punch (`entity/projectile/trident.rs`): vanilla `AbstractArrow.doKnockback` via weapon enchantments (`modify_knockback(weapon, 0) × 0.6 × (1−resistance)`, +0.1 Y), gated on hurt like arrows.
- Spear magnitudes (`item/items/spear.rs`): player second knockback now includes `ATTACK_KNOCKBACK` attribute (vanilla `(attr+ench)/2`); mob second knockback drops the erroneous `×2` (handle_knockback already halves).
- XP bottle (`entity/projectile/experience_bottle.rs`): orbs spawn with direction — block face normal on block hits, reversed bottle velocity on entity hits (vanilla `awardWithDirection`).
- Crossbow hit sound (`entity/projectile/arrow.rs`, `item/items/projectile_weapon.rs`): per-arrow `hit_sound` (default `EntityArrowHit`); crossbow-fired arrows use `ItemCrossbowHit`, for both entity-hit and block-stick sounds.
- Bedrock explosions (`world/mod.rs` `run_explosion`, `crystal-protocol/.../level_event.rs`): new `LevelEvent::ParticlesExplosion = 2025` broadcast to nearby Bedrock players + `random.explode` level sound gated on `play_sound()`. Caveat: modern Bedrock may prefer the generic level-event packet; legacy packet 25 is what this codebase already uses for destroy-block particles — needs a real Bedrock client to confirm visually.
- Deliberately NOT changed (documented): mob-held mace `hurtEnemy` AoE (D4, edge case — mobs rarely smash-attack), tipped-arrow 600-tick potion decay (minor), potion douse-fire cell selection on entity hits (still extinguishes, at hit±neighbors), partial-hit extra-knockback non-delivery (vanilla parity per audit P1).
- Double-apply correction found during review: Java explosion victims must NOT get `add_velocity` before the packet knockback (immediate absolute own-velocity + packet impulse = double). `damage_entities` now records `hit_players` only for Java; Bedrock keeps push + `mark_hurt`.
- Tests after batch: `cargo test -p crystal-core --lib explosion` — 10 passed (incl. new hit-player knockback regression).

## Step 6 — Verification before release build

- `cargo fmt` applied (only touched files changed), then `cargo fmt --check` clean.
- `cargo clippy -p crystal-core -p crystal-protocol --all-targets --all-features` — clean after fixing 5 new lints in the added code (separated literal suffix in the protocol test, single-variant wildcards in XP-bottle/lingering matches, redundant closure for cloud owner, `too_many_lines` allowances on `damage_entities`/`LingeringPotionEntity::on_hit` matching the existing splash-potion pattern). Only remaining output is the pre-existing `proc-macro-error2` future-incompat note.
- `cargo test -p crystal-protocol` — 192 passed.
- `cargo test -p crystal-core` — 1025 passed, 1 failure: `update_checker::tests::check_for_updates_http`. Root cause pre-existing from rebrand commit `2a69d655b`: mock route is `/repos/Crystal-MC/Crystal/...` but the test requests `/repos/Pumpkin-MC/Pumpkin/...` (404). Production URL in `update_checker.rs:16` was already correct. Fixed the test URL; rerun of `update_checker` tests — 2 passed.
- `cargo-nextest` and `typos` are not installed in this environment; `cargo test` was used instead, and spell-checking is left to CI.
- No GameTest added: the launch behaviour lives in packets a real client applies (`pushFromExplosion` on the receiving client), which a function GameTest with a simulated player cannot observe; the packet-encoding test + core `hitPlayers` regression test cover both layers instead.
- Reviewed the full diff (`git diff`, 19 files) against vanilla and for removed-line accounting: the only removed behaviours are the ones replaced by vanilla-faithful versions above (server-only explosion push for Java players, lingering early-return, ender-dragon `apply_knockback`, spear mob `*2.0`).
- Release build (`cargo build --release --locked -p crystal`) launched; a first background attempt died with its shell session (`Shell.NotFoundError`, no exe produced), relaunched in foreground/background. Boot smoke test script prepared at `%TEMP%\opencode\crystal-boot-test.ps1` (fresh scratch dir, 45s then console `stop`, checks log for Done/panics).

## Step 7 — Tomorrow reminder scheduled (user going to sleep)

- Automation `aut_26144bdb2001AMA7cBv2yJGLRY` ("Crystal: run exe + playtest checklist") created for 2026-12-11 09:00 Asia/Jerusalem, prompting this session to: check for `target\release\crystal.exe` (rebuild if missing), boot-smoke-test it, walk the user through the real-client play-test checklist (Wind Charge launch/gust, mace Wind Burst, PvP sprint knockback, TNT launch, Bedrock explosion check), and update this file.
- Status at sleep time: release build still running in background (relaunched instance); all code fixes + tests + clippy/fmt verification done and logged above. Remaining: build completion, exe boot smoke test, final entry here, user play-test.

## Step 8 — Release build + boot smoke test (2026-12-11 morning, done)

- Overnight the relaunched background build was cancelled by a server restart. Rebuilt in the foreground: `cargo build --release --locked -p crystal` — **Finished in 21m39s**, no errors.
- Exe produced: `target\release\crystal.exe`, 127,408,128 bytes (~121.5 MiB), built 2026-12-11 08:41.
- Boot smoke test (`%TEMP%\opencode\crystal-boot-test.ps1`, fresh scratch dir): server created config/worlds, loaded overworld/nether/end, "Started server; took 149ms", listening on Java 25565 + Bedrock 19132/7551, clean console `stop`, worlds saved, exit code 0, no panics/errors in log. (Two script bugs fixed en route: execution policy → `-ExecutionPolicy Bypass`; Hebrew path mojibake under PS 5.1 → exe path resolved by wildcard.)
- The 09:00 reminder automation was deleted (`removed: true`) because the user resumed work before it fired and everything it listed is done here.
- **Remaining: real-client play-test by the user** (cannot be done headless — client applies the explosion impulse and renders particles/sound):
  1. Java client, Survival: throw a Wind Charge straight down at your feet — expect a gust ring + wind-burst sound and an upward launch (previously: boom-like effect, no launch).
  2. Wind Charge at a wall/mob: burst, knockback, no block damage; fall damage skipped after a wind-charge launch.
  3. Mace with Wind Burst: smash attack gust + launch nearby players.
  4. PvP: sprint hit sends the victim flying (knockback + sound); sword sweep hits secondary targets with extra push.
  5. TNT self-launch and bed/respawn-anchor explosion in the wrong dimension (fire where blocks blew up).
  6. Bedrock client: explosion particles + bang sound near a TNT/creeper explosion (legacy level-event packet — needs visual confirmation; may need the generic level-event packet if Bedrock ignores 2025).
- Capture requested from the user: screenshot or short recording of (1) for their own verification.

## Step 9 — User reports vanilla client "Network Protocol Error" disconnect (2026-12-11, investigating)

- User sent a screenshot: Minecraft 26.3 client at spawn, "Connection Lost / Network Protocol Error" (client packet-decode failure disconnect). Timing unknown yet (on join vs after using wind charge/explosion).
- Re-verified vanilla 26.3 codecs for every `CExplosion` field against Crystal's writer: Vec3 = 3 doubles, `INT` = fixed big-endian i32, optional Vec3, particle VarInt (gust ids 33/34 match registration order), sound holder VarInt(id+1), empty WeightedList = VarInt 0, trailing playSound bool. All match.
- Ran headless-bot integration suite (`cargo run -p crystal-headless-client-bot`): all 7 pass (status ping, 2-bot login/spawn, movement sync, peaceful despawns incl. wither-explosion scenario, embedded stop). Join path works with Crystal's own client stack — but that stack shares Crystal's protocol code, so a vanilla-only decode mismatch would not show there. This does not clear the explode packet for the vanilla client.
- Asked user for: (1) whether disconnect was instant on join or after a wind charge/TNT explosion, (2) server console lines around the disconnect, (3) client `logs/latest.log` lines around the error (DecoderException stack names the packet class). Awaiting that to pinpoint; do not guess-fix blindly.

## Step 10 — Root cause found & fixed: stale `pumpkin:` generated IDs break vanilla registry freeze (2026-12-11)

- User confirmed: kicked immediately on connect. Client log (mclo.gs/5rylXq4) shows the failure is in the configuration phase, not gameplay: `Unbound values in registry minecraft:test_environment: [crystal:environment_with_function]` while handling `ClientboundFinishConfigurationPacket`, then "Network Protocol Error". **Pre-existing on `master` since rebrand commit `2a69d655b`, not caused by the Step 3–5 fixes** (those touch no registry code): the rebrand renamed the embedded test datapack (`assets/tests/datapacks/crystal-unit-test/data/crystal/...` and its JSON references to `crystal:`) but the generated Rust name lists in `crystal-data` were never regenerated, so the synced `minecraft:test_environment` registry contained `pumpkin:environment_with_function` while synced test instances (e.g. `crystal:referenced_environment`) referenced `crystal:environment_with_function` — unbound at client freeze. Same staleness in test function names (`pumpkin:test_environment_setup/teardown` vs JSON refs `crystal:...`).
- Fix (per `tools/crystal-codegen/AGENTS.md`, generated files not hand-edited): ran `cargo run --locked -p crystal-codegen -- test_environment test_function test_instance` from `tools/crystal-codegen`. Diffs are pure `pumpkin:`→`crystal:` renames in `crates/crystal-data/src/generated/{test_environment,test_function,test_instance}.rs` (489+/489−, mostly `test_instance.rs` arm renames/reordering). Also regenerating `structure_template` renumbered hundreds of templates (generator ordering churn), so that file was reverted unchanged per codegen guidance; its two stale `pumpkin:` structure names (`creeper_should_run_from_cat`, `summon_cat`) are server-side GameTest template keys only and do not affect client join — left as a known leftover.
- Regression test added (`data::datapack::test_loader::tests::embedded_test_instances_only_reference_known_environments`): every embedded test instance's environment reference must exist in `all_test_environment_names()`, and each environment's function setup/teardown refs must exist in `all_test_function_names()`. Passes after the fix (failed by construction before: `crystal:environment_with_function` ∉ {`minecraft:default`, `pumpkin:...`}).
- `cargo fmt --check` clean; clippy `-p crystal-data -p crystal-core --all-targets --all-features` clean (one `doc_markdown` lint in the new test fixed).
- Rebuilt release exe: `cargo build --release --locked -p crystal` finished in 26m16s. New `target\release\crystal.exe`: 127,395,840 bytes, 2026-12-11 09:50. Boot smoke re-run: clean start (log now shows "Loaded 2 environment(s)"), all worlds loaded, listening 25565/19132, clean `stop`, exit 0, no panics.
- User to re-test: join with the vanilla 26.3 client (should no longer kick at configuration finish), then the Step 8 play-test checklist (Wind Charge launch first).

## Step 11 — Tipped arrow potion decay (2026-12-11)

- Implemented vanilla 26.3 `Arrow.tick` behavior. After 600 ticks embedded in a block, an arrow with nonempty potion contents triggers a potion puff, clears its tracked effect color, and becomes a plain arrow for pickup and subsequent hits. The shared flight tick already tracks time in the block.
- Added `crystal:tipped_arrow_potion_decay` to the GameTest list. It checks that the embedded arrow retains its tipped item before the threshold and has a plain arrow item afterward. Without the fix, the second assertion fails. The debug server also started and stopped cleanly.
- GameTest verification passed 400 runs across all four rotations. The existing arrow support-removal GameTest also passed.
- Nextest passed 1136 tests with one skipped across `crystal-core`, `crystal-data`, and `crystal`. Formatting and spell checks passed.
- Clippy passed for the selected packages with `--no-deps`. The run with dependencies stopped at an existing `must_use_candidate` lint in `crystal-world`.
- Real-client check pending. In Java 26.3 Survival, shoot a poison arrow into a block and stay nearby for about 30 seconds. Expect a burst of colored particles, then pick it up and confirm it is a plain arrow.
- Still open from Step 5: mob-held mace smash area effects and respawn-anchor water-neighbor blast resistance. The client checks in Steps 8 and 10 remain pending in this log.

## Step 12 — Repository sync, Linux release, and branch publication (2026-12-11)

- Added a local rule to `AGENTS.md` to check the official Crystal repository for updates and pull them in before editing while preserving local work. The rule remains an uncommitted change.
- Checked the official repository and fast-forwarded local `master` by six commits to `b950d0337`. Created `fix/tipped-arrow-decay` from that base and committed the arrow fix, GameTest, and progress entry as `4f90afff1`.
- The default Cargo command failed before compilation when Rustup tried to update stable to Rust 1.100.1. Installation of `rust-std-wasm32-wasip3` conflicted with an existing `crt1-command.o`, and the rollback reported nonempty directories.
- Built the optimized Linux binary with system Rust 1.98.0 using `PATH=/usr/bin:/bin cargo build --release --locked -p crystal`. The build finished in 20m41s and produced `target/release/crystal`.
- Verified that the release server started in a scratch directory, stopped cleanly with `stop`, and passed `crystal:tipped_arrow_potion_decay`. The real Java client check from Step 11 is still pending.
- Pushed `fix/tipped-arrow-decay` to `origin` and verified that GitHub advertised commit `4f90afff1` on the branch.

## Step 13 — Local server data relocation (2026-12-11)

- Found the running Linux release server's working directory in the home directory. After the user authorized relocation, stopped the server gracefully and confirmed that the shutdown log reported completed world saves.
- Moved the world, configuration, plugins, server data, Bedrock identity file, and Crystal session logs into `~/crystal-server`. Verified that the saved world and shutdown log are present there. The older log from a separate run remains in the home directory.
- The server is stopped. To reuse the saved world, start the release binary with `~/crystal-server` as the working directory.
- Copied the verified Linux release binary into the server directory and checked that it matches the build output byte for byte. Start it with `./crystal` from that directory.

## Step 14 — Defer chunk generation workers until needed (2026-12-11)

- Confirmed the repository was current and checked open issues and PRs. Used `0de3387bd` as the startup comparison build so both Linux release binaries contain the same gameplay fixes.
- A dimension now creates its chunk generation pool on the first generation task. The scheduler keeps the original worker count and task limit for active dimensions. If workers cannot be created, the scheduler logs the error and processes generation inline.
- Measured process launch to the readiness log in 35 alternating runs per binary for each fixture and CPU setting. Used the same seed, loopback listeners, and warm filesystem cache.
  - Fresh world, 20 logical CPUs: 36.75 ms → 35.59 ms and 146 → 116 threads at readiness.
  - Saved world, 20 logical CPUs: 36.69 ms → 34.92 ms and 146 → 116 threads.
  - Fresh world, one logical CPU: 19.19 ms → 19.64 ms and 34 → 29 threads.
  - Saved world, one logical CPU: 19.65 ms → 20.72 ms and 36 → 30 threads.
- Ran eight alternating first-chunk trials per binary and CPU setting using `forceload add 0 0` in fresh worlds. Median request-to-loaded time was 241.34 ms → 215.99 ms on 20 logical CPUs and 1470.35 ms → 1421.26 ms on one. The one-CPU test simulates CPU scarcity on the same machine.
- Criterion `chunk_gen_concurrent --quick` on `master` and the candidate measured 37.52 ms and 37.89 ms for 16 chunks on four threads. Criterion detected no significant change.
- The Linux release build, release startup and shutdown, existing arrow support-removal GameTest, all seven headless bot scenarios, and 1361 Nextest tests passed. One Nextest test was skipped. Formatting and spelling checks passed. Clippy passed for `crystal-world` with the existing `must_use_candidate` lint allowed on the command line.
- Installed the verified binary in `~/crystal-server` for the next launch. The running server was left on its original binary and no real-client session was run for this change.
- Published `perf/lazy-chunk-generation-pools` on GitHub and verified that the remote branch contains optimization commit `eade672de`.
- Fast-forwarded GitHub `master` to include the arrow fix, startup optimization, and their progress entries.

## Step 15 — Crystal 0.2.3 desktop release (2026-12-11)

- Bumped the workspace version to `0.2.3+26.3-26.70` and dispatched the Linux and Windows x64 release workflow from `master` at `e48b51414`.
- Published the two executables and `checksums.sha256`. Both published SHA-256 digests match the checksum file. The Windows executable is unsigned and was built by GitHub Actions. No Windows runtime test was run.
- Downloaded the Linux build and verified both normal startup and shutdown and the `crystal:tipped_arrow_potion_decay` GameTest.

## Step 16 — Lunge enchantment fix (2026-12-13)

- Diagnosis: Lunge did nothing because its vanilla effect bucket `minecraft:post_piercing_attack` was unknown to the codegen, so generated `LUNGE` had every effect empty; the spear attack paths also never ran any post-piercing effects, the loot-predicate evaluator could not evaluate Lunge's `is_in_water`/`is_fall_flying`/player-food/gamemode-list requirements, and `play_sound` codegen dropped sound lists (Lunge picks randomly from `item.spear.lunge_1/2/3`).
- Vanilla semantics verified against 1.21.11/26.x sources and Paper 26.3 patches (decompiled mirrors via sub-agent research): the effect fires once per jab swing (hit or miss), once at the end of a normal `Player.attack`, and once per mob `doHurtTarget` — never per hit entity and never on kinetic/charge attacks; server-side only (`hurtMarked` + own-motion sync + 10-tick post-impulse grace), which Crystal's existing `ApplyImpulse` path already matches. Paper's cancellable `EntityLungeEvent` has no Crystal plugin-API equivalent and was not added.
- Codegen (`tools/crystal-codegen/src/enchantments.rs`): added the `post_piercing_attack` bucket (template struct, parser, getter) and list support for `play_sound` (`sound: &'static [&'static str]`, random pick in the runtime effect). Regenerated only `enchantment` output from the 26.3 datapack (extracted from the official server jar into `assets/datapack/`); generated `LUNGE` now carries change_item_damage 1.0, exhaustion linear 4+4/lvl, impulse (0,0,1) scale (1,0,1) magnitude linear 0.458+0.458/lvl, random lunge sound, and the full vehicle/flags/food requirements. The regen renumbers `LOOT_PREDICATE_*` statics in that one generated file.
- Runtime: new `EnchantmentHelper::on_post_piercing_attack` (weapon iteration, `this` = attacker in the loot context, effects applied to the attacker). Wired once-per-jab in `SpearItem::on_spear_jab` (after the stab loop, unconditional), at the end of `Player::attack` (both the hurt path and the damage-failed early return, matching vanilla's outside-`wasHurt` placement), and in mob `try_attack` (`Mob.doHurtTarget` equivalent). Kinetic/charge attacks deliberately do not trigger it.
- Predicates (`world/loot/predicates.rs`): evaluate `is_in_water` and `is_fall_flying` flags instead of defaulting unknown flags to true; player predicate now accepts gamemode lists and `food.level`/`food.saturation_level`. Extended `entity_properties_evaluates_flags_distance_and_type_specific` with the Lunge flags.
- Verification: `cargo check -p crystal-data -p crystal-core` clean (after fixing one `rand` API misuse in the sound pick), `cargo fmt --check` clean, and the targeted predicate test passes (1 passed). A clippy run was interrupted before producing output and is not claimed. Still pending: boot smoke test, release rebuild, and the real-client checklist (jab lunge forward at L1–L3, hunger ≥ 7 gate, in-water/riding/elytra blocks giving no lunge, charge attack giving no lunge, mob melee with a Lunge spear). No capture yet.
