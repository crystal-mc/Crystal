<img src="icon.png" width="96" height="96" alt="Crystal logo">

# Crystal

Crystal is a Minecraft server written in Rust and forked from [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin).

[![CI](https://github.com/crystal-mc/Crystal/actions/workflows/rust.yml/badge.svg)](https://github.com/crystal-mc/Crystal/actions/workflows/rust.yml)
[![License: GPL](https://img.shields.io/badge/License-GPLv3-yellow.svg)](LICENSE)

## Quick Start

Install Rust with [rustup](https://rustup.rs/), then build and start Crystal from the repository root.

```sh
cargo build --release --locked -p crystal
./target/release/crystal
```

Crystal creates `crystal.toml` on first startup. To migrate an existing Pumpkin configuration, copy `pumpkin.toml` to `crystal.toml` before starting the server. Prebuilt binaries, when available, are published under [GitHub Releases](https://github.com/crystal-mc/Crystal/releases).

The [Pumpkin documentation](https://docs.pumpkinmc.org/) covers shared server features. Crystal uses `crystal` for its executable and `/crystal` for its server information command.

## Goals

- **Performance**: Leveraging multi-threading for maximum speed and efficiency.
- **Compatibility**: Supports the latest Java & Bedrock Minecraft server version while adhering to vanilla game mechanics.
- **Security**: Prioritizes security by preventing known security exploits.
- **Flexibility**: Highly configurable, with the ability to disable unnecessary features.
- **Extensibility**: Provides a foundation for plugin development.

## Features

- [x] Configuration (toml)
- Protocol
  - [x] Server Status/Ping
  - [x] Encryption
  - [x] Packet Compression
  - [x] Java Edition
  - [x] Bedrock Edition (W.I.P)
  - ...
- World
  - [x] Player Tab-list
  - [x] Scoreboard
  - [x] World Loading
  - [x] World Time
  - [x] World Borders
  - [x] World Saving
  - [x] Lighting
  - [x] Entity Spawning
  - [x] Bossbar
  - [x] Chunk Loading (Vanilla, Linear, Pump)
  - Chunk Generation
  - [x] Chunk Saving (Vanilla, Linear, Pump)
  - Redstone
  - [x] Liquid Physics
  - ...
- Player
  - [x] Skins
  - [x] Teleport
  - [x] Movement
  - [x] Animation
  - [x] Inventory
  - Combat
  - [x] Experience
  - [x] Hunger
  - [X] Off Hand
  - [X] Advancements (W.I.P)
  - [x] Eating
  - ...
- Entities
  - [x] Non-Living (Minecart, Eggs...) (W.I.P)
  - [x] Entity Effects
  - [x] Players
  - [x] Mobs (W.I.P)
  - [x] Animals (W.I.P)
  - Entity AI
  - [x] Boss (W.I.P)
  - [x] Villagers (W.I.P)
  - [X] Entity Saving
- Server
  - Plugins
  - [x] Query
  - [x] [Minecraft Server Management Protocol (MSMP)](https://minecraft.wiki/w/Minecraft_Server_Management_Protocol)
  - [x] Inventories
  - [x] Particles
  - [x] Chat
  - Commands
  - [x] Permissions
  - [x] Translations
- Proxy
  - [x] [BungeeCord](https://github.com/SpigotMC/BungeeCord)
  - [x] [BungeeGuard](https://github.com/lucko/BungeeGuard)
  - [x] [Velocity](https://github.com/PaperMC/Velocity)

## Contributions

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md)

## License & Attribution

* **Crystal Server** (based on Pumpkin by the Pumpkin contributors): Licensed under the [GNU General Public License v3.0 (GPLv3)](LICENSE).
* **Plugin API (`crystal-plugin-api` & `crystal-plugin-wit`)**: Dual-licensed under [MIT](crates/crystal-plugin-api/LICENSE-MIT) OR [Apache-2.0](crates/crystal-plugin-api/LICENSE-APACHE) for maximum flexibility when writing plugins.
* **Third-Party Assets & Data**: Bedrock mappings, protocol conversion data, and Minecraft assets are subject to their respective licenses and attribution terms. See [assets/NOTICE.md](assets/NOTICE.md) for full details.
