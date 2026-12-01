# Building Generator

**Building Generator** (`building_generator`, `v0.7.5`) is an MIT-licensed bilingual (**English / Russian**) procedural architecture native mod for **Horizon** (Minecraft: Java Edition `26.3`, Horizon Native Mod API `0.2`) engineered for both **Creative Architects** and **Fair-Play Survival Multiplayer Servers**.

Generate detailed multi-room buildings, monuments, bridges, airship docks, castles, temples, **Multi-Level Dungeons & Mineshafts**, **Estate & Farm Compounds**, **Engineering / Agricultural / Decor** builds, and **Settlement 2.0** multi-district cities from English or Russian text prompts, world biomes, noise seeds, **Living Interiors 2.0**, **Smooth Radial Terrain Blending**, **Style-Tied 2-Point Road & Auto-Bridge Connector**, or the 88-structure catalog — complete with an interactive `F8` GUI featuring **1-second hover tooltips**, one-click **EN / RU** switching (`Lang: EN` / `Язык: RU`), **live translucent bluish 3D hologram preview**, **Survival BOM inventory readiness (`BOM: XX%` / `Missing: ON/OFF`)**, **0–100% Wear/Ruin & Overgrowth**, 30-slot block lists, two-phase construction, **world-saved persistent `BGH2` Undo/Redo**, and **Survival Fair-Play + anti-exploit server protections**.

---

## Features

- **Survival Fair-Play & Multiplayer Anti-Exploit (`v0.7.5`):**
  - **1:1 Material Consumption:** Survival players pay exact item costs calculated atomically from their Main Inventory, Offhand, and (configurable) Ender Chest (`allow_survival_ender_chest`). If any item is missing, the build aborts cleanly with zero world or inventory changes, listing missing items (`Missing: ...`). Early-game friendly fallback automatically substitutes `dirt` when lacking Silk Touch `grass_block` (consuming player `dirt`).
  - **Zero Free Wealth or Grievable Blocks:** Automatically strips free chest/barrel/furnace loot tables, free entity/NPC/livestock spawning, free readable lectern books, banner patterns, naturally-generated ores (`*_ore`, `ancient_debris`), bedrock, barriers, spawners, vaults, portals, and command/structure blocks in Survival.
  - **World, Claim & Block Protection:** Enforces Adventure/Spectator denial, spawn/claim checks (`may_build`, `may_use_item_at`), configurable max reach distance, max bounding box & volume limits, cooldowns, and skips overwriting existing Bedrock, Obsidian, End Portal Frames, Ores, and storage containers.
  - **Anti-Dupe Persistent Undo/Redo (`BGH2`):** World-saved Undo snapshots refund and restore **only untouched matching blocks** (never duplicating manually mined blocks or destroying non-empty player-used containers) within the configurable time window (`max_survival_undo_seconds`). Survival Redo re-verifies and deducts items before re-placing.
  - **Live Survival HUD & BOM Check:** Top header mode badge (`CREATIVE` / `SURVIVAL ✓` / `SURVIVAL` / `NO SURV`), live readiness percentage button (`BOM: XX%`), `Missing: ON/OFF` shortage filter, per-item green/red `Have / Need` counters, Water Bucket readiness check, and `>MAX` server cap warning.
- **Structural Integrity & Navigation (`v0.7.1`, `v0.7.4`):**
  - **Connected-Component Anti-Floating BFS (`v0.7.1`):** Automatically prunes disconnected floating clusters across buildings, settlements, engawa decks, ruins, and spaced streetlamps, and anchors steep-slope edges cleanly.
  - **Walkable Multi-Floor Guarantee (`v0.7.4`):** Automatically verifies and opens stairwell/corridor/balcony connectivity across upper floors so elevated entrances and upper rooms are always reachable on foot.
- **Bilingual UI & Chat Commands (English & Russian):**
  - Starts in **English** by default; click **`Lang: EN` / `Язык: RU`** in the top header bar (or `/buildgen lang <en|ru>`) to switch the GUI, catalog, material slots, BOM estimate, HUD overlays, BossBar progress, and chat feedback instantaneously.
  - Language selection persists locally in `.horizon-mod-data/building_generator/lang.txt`; prompt parser, catalog search, and block search accept English and Russian queries simultaneously.
- **73 Architectural Themes & 88 Built-in Presets (across 14 Categories):**
  - **Multi-Level Subterranean Dungeons & Mineshafts (`Dungeon` — `dungeon`, `mine`):** Carves 1–3 branching underground vaults connected by walkable switchback stairs (`>= 3` headroom), surface ruined/crypt gatehouse entrances, corner libraries/armories, lava foundry sanctums, and timbered mineshafts (with ore generation disabled in Survival).
  - **Rural Estate & Farm Compounds (`Estate` — `estate`, `vineyard_estate`):** Fenced countryside manor homesteads with Manor House, Timber Barn, optional Windmill (`>= 34×34`), irrigated crops, fenced livestock paddock, orchard trees, and lantern-lit crossroads.
  - **Houses, Taverns & Civic:** tea houses, medieval taverns, French mansards, modern villas, treehouses, libraries, apothecaries, bakeries/wineries, town halls, opera houses, museums, marble banks/vaults, magical academies.
  - **Ancient & Eastern Monuments:** Roman Pantheon, Parthenon, Colosseum amphitheater, Egyptian Pyramids & Ziggurats, Great Sphinx, Hanging Gardens, Ishtar Gate, Angkor Wat, Mosque & Minaret Palace, Itsukushima Water Shrine & Torii avenue, Triumphal Arch / Obelisk.
  - **Fortresses, Castles & Guilds:** Gothic citadels, Concentric Motte & Bailey castles, Barbican city gates, monasteries & cloisters, jousting arenas, outposts, Vauban star forts, Japanese Tenshu castles, Big Ben clock towers, steampunk observatories, lighthouses, windmills, watermills.
  - **Bridges, Transport & Maritime (`gen_bridge`, `gen_civic_transport`):** 9 bridge archetypes (single arch, multi-arch viaduct, Gothic ribbed, Roman aqueduct, cable-stayed suspension, covered timber, Japanese Taiko moon bridge, fortified gate bridge, pontoon pier), 3-masted galleons, shipyards, train stations, airship docks, hydroelectric dams, circus big tops.
  - **Industrial, Modern & Fantasy:** skyscrapers, saw-tooth steampunk factories, stadiums, bunkers, rocket launchpads, offshore oil rigs, archmage towers, Hobbit holes, mushroom cottages, catacombs, dwarven halls, dragon sanctuaries, Stonehenge portals, Viking longhouses, alpine chalets, Moroccan kasbahs.
  - **Engineering & Transport (`Engineering`):** `canal_lock`, `roundhouse`, `drydock`, `substation`.
  - **Agricultural (`Agricultural`):** `vineyard`, `silo_farm`, `apiary`, `stables`.
  - **Decor & Art (`DecorArt`):** `fountain`, `statue`, `hedge_maze`, `zen_garden`.
  - **Procedural Settlements 2.0 (`gen_settlement`):** Up to `96×96×48`, smooth road slope grading, ring avenues up to 8–12 districts, automatic river bridges, perimeter ramparts with corner bastions & gatehouses, pocket parks & lakeside piers, plus Venetian Floating Village (`venice`).
- **Interactive In-Game UI (`F8`) with 1-Second Hover Tooltips (`v0.7.3`):**
  - Hovering over any functional button, tab, category, or toggle for 1 second displays a concise EN/RU explanation tooltip (material slots and block picker tiles are kept uncluttered).
  - **Header (`BOM` & Mode Badge):** Real-time stack breakdown, Survival inventory readiness (`Have / Need`), `Missing: ON/OFF` toggle, and one-click **Copy List**.
  - **1. Size & Area:** `7..96 × 7..96 × 5..48` bounds, `-Y`/`+Y` nudging, in-world selection (`R` rotate facing, `PgUp`/`PgDn` height), terrain adaptation, **Air Only**, `favorites.txt`, `BG2:...` share codes, and real-time **3D architectural hologram** with `[H]` / `Frame: ON/OFF`, `Hide@Build`, **`Colls: ON/OFF`** collision highlights, cutaway slice `[`/`]`, and **`Move 3D`** mode.
  - **2. Style & Noise + 88-Preset Catalog:** category/style/roof overrides, **Biome Auto**, **Wear % (`0–100%`)**, **Overgrowth % (`0–100%`)**, 5 tri-state toggles (porch, balcony, cellar, awning, garden), seed history, quick arrows `◀` / `▶`, and full searchable **Preset Catalog**.
  - **3. Materials (30 Architectural Slots):** scrollable 30-slot list, per-slot ordered block lists (`Patches` / `Scatter` / `Stripes` / `Checker`), and searchable block picker (`Rec.` / `All` world blocks).
  - **4. World & Decor (`Living 2.0`, Radial Blend & Style-Tied Roads):** Living Interiors/Exteriors, optional NPC/livestock spawning (Creative/OP), Euclidean **Radial Terrain Blend (`0..=10`)**, and interactive **2-Point Road & Auto-Bridge Connector** (`Pick Start` -> `Pick End`, width `R`, cycle style `[`/`]`, live preview, tied to current architectural style/biome/palette per `v0.7.2`).

---

## Server Configuration (`config/building_generator.toml`)

Generated automatically on first load inside your world/server `config/building_generator.toml` directory and hot-reloadable with `/buildgen reload`:

```toml
allow_survival_builds = true         # Allow non-OP Survival players to generate builds using their own items
allow_survival_undo = true           # Allow anti-dupe Survival Undo/Redo (refunding untouched blocks)
allow_survival_roads = true          # Allow Survival 2-point roads/bridges
allow_survival_ender_chest = true    # Allow pulling & refunding materials from Ender Chest
allow_survival_excavation = true     # Allow clearing non-protected terrain blocks inside footprint
forbid_survival_ores_and_loot = true # Strip chests' loot, NPCs, ores, books, banner patterns & special blocks
creative_requires_op = true          # Require OP level 2+ for free Creative placements
max_survival_width = 48              # Max Survival build width (7..96)
max_survival_depth = 48              # Max Survival build depth (7..96)
max_survival_height = 32             # Max Survival build height (5..48)
max_survival_blocks = 8192           # Max non-air blocks placed per Survival build
max_survival_reach = 64              # Max Euclidean reach distance (blocks) from player to build box
max_survival_road_span = 80          # Max X/Z span per Survival road segment
max_survival_undo_seconds = 600      # Expiry window (seconds) for Survival Undo
survival_cooldown_seconds = 3        # Per-player cooldown between Survival builds
```

---

## Commands

| Command | Permission | Description |
|---|---|---|
| `/buildgen` | All | Open the interactive mod menu (or press `F8`) |
| `/buildgen status` | All | Show active build mode (Creative Free vs Survival Fair-Play) & server Survival limits |
| `/buildgen lang <en\|ru>` | All | Switch GUI & chat feedback language between English (`en`) and Russian (`ru`) |
| `/buildgen preset <name>` | OP 2+ (Creative) / All (Survival)* | Instantly build any of the 88 presets (Tab completion & EN/RU lookup) |
| `/buildgen generate <text>` | OP 2+ (Creative) / All (Survival)* | Generate a building from an EN/RU prompt in front of you |
| `/buildgen size <w> <d> <h> <text>` | OP 2+ (Creative) / All (Survival)* | Generate with explicit dimensions (`7..96 × 7..96 × 5..48`, capped in Survival) |
| `/buildgen road <x1> <z1> <x2> <z2> [width] [style]` | OP 2+ (Creative) / All (Survival)* | Build a style-matched, terrain-smoothed road with automatic bridges |
| `/buildgen connect` | OP 2+ (Creative) / All (Survival)* | Connect your current position to the last build origin with a styled road |
| `/buildgen reroll` | OP 2+ (Creative) / All (Survival)* | Undo last build and regenerate with a fresh seed (disabled cleanly when disallowed) |
| `/buildgen undo` | OP 2+ (Creative) / All (Survival)* | Revert your last build (anti-dupe block verification & item refund in Survival) |
| `/buildgen redo` | OP 2+ (Creative) / All (Survival)* | Re-apply the last undone edit (re-deducting items in Survival) |
| `/buildgen reload` | OP 2+ | Reload `config/building_generator.toml` live without restarting the server |
| `/buildgen help` | All | Show command and keybind summary |

\* *When `allow_survival_builds = true` in `building_generator.toml`, Survival players may build within limits using their own inventory items (Adventure & Spectator are always denied). When `creative_requires_op = true`, free Creative building requires OP level 2+.*

---

## Installation

### From Release (`.hmod`)
1. Download `building_generator-0.7.5.hmod` from the release artifacts.
2. Place it in your Horizon instance's `horizon-native-mods/` (or `horizon-mods/`) folder, or add it via the Horizon Launcher Native Mods tab.
3. Rebuild the instance with native code trusted (`--trust-native-code`) in Horizon Launcher:
   ```sh
   horizon-launcher native-build --instance horizon --trust-native-code
   ```

### From Source
```sh
horizon-launcher native-build . --instance horizon --trust-native-code
```

---

## Requirements & Compatibility

- **Minecraft:** Java Edition `26.3` (Horizon Rust)
- **Horizon API:** `0.2`, `side = "both"`, `capabilities = ["registries"]`
- **Pinned SDK:** `horizon = 8f83e5c85ae3b9a117f742e8d91170c5c9080a06`, `mixins = e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, plus `uses.json` compatibility table.

---

## License

MIT License — see [LICENSE](LICENSE).
