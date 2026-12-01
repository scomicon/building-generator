# Building Generator

**Building Generator** (`building_generator`, `v0.8.0`) is an MIT-licensed bilingual (**English / Russian**) procedural architecture **client-only stealth schematic mod** (`side = "client"`) for **Horizon** (Minecraft: Java Edition `26.3`, Horizon Native Mod API `0.2`).

Because servers never receive a mod list entry (`Side::Client` omitted from `horizon:mod_list`) or payload channel declarations (`payload_handlers` disabled by default) and `/buildgen` runs 100% locally via `RegisterClientCommands` + `Command`, you can safely join any multiplayer Survival or Creative server to project, rotate, slice, budget, and inspect procedural buildings in 3D before hand-building them. *(Need automatic server-side world placement? Full server edition **v0.7.5** remains available on the [v0.7.5 Release](https://github.com/scomicon/building-generator/releases/tag/v0.7.5) and is selected directly inside Horizon Launcher / `horizon-mods` catalog.)*

Generate and preview multi-room buildings, monuments, bridges, airship docks, castles, temples, **Multi-Level Dungeons & Mineshafts**, **Estate & Farm Compounds**, **Engineering / Agricultural / Decor** builds, and **Settlement 2.0** multi-district cities from English or Russian text prompts, local world biomes (`level.client_biome`), noise seeds, **Living Interiors 2.0**, **Walkable Upper Floors**, **Anti-Floating BFS**, **Style-Tied 2-Point Road & Auto-Bridge 3D Previews**, or the 88-structure catalog — complete with an interactive `F8` GUI featuring **1-second hover tooltips**, one-click **EN / RU** switching, **PIN 3D hologram preview**, **5-step local Undo / Redo & Reroll**, **Survival BOM inventory readiness (`BOM: XX%` / `Missing: ON/OFF`)**, **Colls: ON/OFF** collision highlights, and 30-slot custom palettes.

---

## Features

- **Client-Only Stealth Mode (`v0.8.0` — Invisible on Multiplayer Servers):**
  - **Zero Server Detection:** Declared with `side = "client"` and zero `payload_handlers`, so Horizon omits it from client-server mod negotiation (`horizon:mod_list`) and payload channel offers (`horizon:payloads`).
  - **100% Local World Reads & Chat:** Reads client chunks/heightmaps, biome hints (`client_biome`), player inventory, and client-side commands (`/buildgen ...` with `Flow::Cancel`) without placing or editing any server block or sending any network packet.
  - **PIN 3D & 5-Step Local Undo/Redo (`PIN 3D` / `МАКЕТ 3D`):** Click `PIN 3D` (or press `Enter` in `Move 3D` or `/buildgen generate`) to lock a 3D hologram in the world, cycle variants via `Reroll` (`Заново`), revert up to 5 previous designs/positions via `Undo` / `Redo`, or clear via `/buildgen clear`.
  - **Local 2-Point Road & Auto-Bridge 3D Preview:** Pick Start & End blocks (`Pick Start` -> `Pick End`, or `/buildgen road [3..9]`) to pin a terrain-adapted, style-matched 3D road/bridge hologram locally without touching server blocks.
  - **Live Survival BOM & HUD Readiness:** Top header mode badge (`CLIENT 3D` / `CLIENT • SURV ✓` / `CLIENT • SURV`), live readiness percentage button (`BOM: XX%`), `Missing: ON/OFF` shortage filter, per-item green/red `Have / Need` counters, and Water Bucket check help you gather exact materials before building by hand.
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

## Server Edition (`v0.7.5` / `--features server`)

The default `v0.8.0` `.hmod` builds with `side = "client"` and zero server channels so multiplayer servers cannot detect or block it. If you run your own singleplayer world or trusted server and want automatic block placement, Ender Chest withdrawal, `BGH2` disk Undo/Redo, and `config/building_generator.toml`, install **v0.7.5** from the [v0.7.5 Release](https://github.com/scomicon/building-generator/releases/tag/v0.7.5).

---

## Client Commands (`v0.8.0`)

All `/buildgen` commands run purely client-side (`RegisterClientCommands`, `Flow::Cancel`) and never transmit anything to servers:

| Command | Description |
|---|---|
| `/buildgen` or `/buildgen toggle` | Open or close the interactive `F8` 3D Hologram GUI |
| `/buildgen preset <name\|list>` | Load any of the 88 presets (or list names) into the local 3D preview |
| `/buildgen size <w> <d> <h>` | Set bounds (`7..96 × 7..96 × 5..48`) for the local 3D preview |
| `/buildgen generate [text]` | Pin the 3D hologram locally at current/front position & update BOM |
| `/buildgen road [3..9]` | Enter 2-point local Road/Auto-Bridge 3D preview mode (or resize active road preview) |
| `/buildgen reroll` | Pin a fresh seed variation at the same spot (pushes prior state to Undo) |
| `/buildgen undo` / `/buildgen redo` | Step back/forward through up to 5 local pinned 3D variants or road previews |
| `/buildgen clear` | Clear the active 3D hologram and frame (`H` toggles visibility too) |
| `/buildgen status` | Print current local 3D dimensions, pinned coordinates, BOM count & Undo/Redo counts |
| `/buildgen lang <en\|ru>` | Switch UI, tooltips, catalog, BOM & local chat language (`en` / `ru`) |
| `/buildgen help` | Show client command summary in local chat |

---

## Installation

### From Release (`.hmod`)
1. Download `building_generator-0.8.0.hmod` from the release artifacts.
2. Place it in your Horizon instance's `horizon-native-mods/` (or `horizon-mods/`) folder, or install via Horizon Launcher (`scomicon/horizon-mods`).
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
- **Horizon API:** `0.2`, `side = "client"`, `capabilities = ["registries"]`
- **Pinned SDK:** `horizon = 8f83e5c85ae3b9a117f742e8d91170c5c9080a06`, `mixins = e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, plus `uses.json` compatibility table.

---

## License

MIT License — see [LICENSE](LICENSE).
