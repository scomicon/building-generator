use std::collections::{BTreeMap, VecDeque};

#[cfg(test)]
use mod_api::{BlockMetadata, HostBlockStates};

use crate::model::{BuildStyle, CardinalFacing, MaterialPalette};

/// Canonical block placement emitted by the generator (pure data, game-independent).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedBlock {
    pub block_id: String,
    pub props: Vec<(&'static str, &'static str)>,
}

impl PlannedBlock {
    pub fn simple(block_id: impl Into<String>) -> Self {
        Self {
            block_id: block_id.into(),
            props: Vec::new(),
        }
    }

    pub fn with_props(block_id: impl Into<String>, props: Vec<(&'static str, &'static str)>) -> Self {
        Self {
            block_id: block_id.into(),
            props,
        }
    }
}

/// Complete generated voxel blueprint ready for unit inspection or `edit_blocks` placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LivingEntityKind {
    ArmorStand,
    ItemFrame,
    GlowItemFrame,
    Painting,
    Villager,
    IronGolem,
    Horse,
    Cow,
    Sheep,
    Bee,
    Cat,
    Skeleton,
    Zombie,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedEntity {
    /// Local coordinates `[lx, ly, lz]` relative to `GeneratedBlueprint::origin`.
    pub pos: [i32; 3],
    pub kind: LivingEntityKind,
    pub facing: CardinalFacing,
    /// Item id (`ItemFrame`), villager profession, painting variant, or armor weapon hint.
    pub detail: String,
    /// Secondary customization (e.g. armor tier `"iron"`, `"gold"`, `"chainmail"`, `"leather"`).
    pub sub_detail: String,
    /// `true` for static decor entities (`ArmorStand`, `ItemFrame`, `Painting`), `false` for mobs/NPCs.
    pub is_decor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignPurpose {
    Tavern,
    Bakery,
    Library,
    Forge,
    Apothecary,
    Station,
    Harbor,
    PowerPlant,
    FarmBarn,
    Vineyard,
    Apiary,
    Stables,
    StatuePlaque,
    FountainPlaque,
    StreetCorner,
    DungeonWarning,
    Waypost,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedSign {
    pub pos: [i32; 3],
    pub purpose: SignPurpose,
    pub custom_en: Option<[String; 4]>,
    pub custom_ru: Option<[String; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LecternBookKind {
    LibraryChronicle,
    MageGrimoire,
    ObservatoryStarChart,
    TempleCodex,
    CastleDecree,
    TownCharter,
    EngineeringLog,
    FarmAlmanac,
    DungeonJournal,
    StudyNotes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedLectern {
    pub pos: [i32; 3],
    pub book: LecternBookKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerStyle {
    RoyalCastle,
    TempleSacred,
    GuildCraft,
    HarborNautical,
    ParkBotanical,
    EngineerCog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedBanner {
    pub pos: [i32; 3],
    pub style: BannerStyle,
    pub primary_color: &'static str,
    pub accent_color: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LivingPlan {
    pub signs: Vec<PlannedSign>,
    pub lecterns: Vec<PlannedLectern>,
    pub banners: Vec<PlannedBanner>,
    pub entities: Vec<PlannedEntity>,
}

impl LivingPlan {
    pub(crate) fn merge_offset(&mut self, mut other: Self, dx: i32, dy: i32, dz: i32) {
        for mut s in other.signs.drain(..) {
            s.pos[0] += dx;
            s.pos[1] += dy;
            s.pos[2] += dz;
            self.signs.push(s);
        }
        for mut l in other.lecterns.drain(..) {
            l.pos[0] += dx;
            l.pos[1] += dy;
            l.pos[2] += dz;
            self.lecterns.push(l);
        }
        for mut b in other.banners.drain(..) {
            b.pos[0] += dx;
            b.pos[1] += dy;
            b.pos[2] += dz;
            self.banners.push(b);
        }
        for mut e in other.entities.drain(..) {
            e.pos[0] += dx;
            e.pos[1] += dy;
            e.pos[2] += dz;
            self.entities.push(e);
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeneratedBlueprint {
    pub spec: crate::parser::BlueprintSpec,
    pub origin: [i32; 3],
    pub width: u16,
    pub depth: u16,
    pub height: u16,
    /// Map from local `[lx, ly, lz]` (relative to `origin`) to block state spec.
    pub blocks: BTreeMap<[i32; 3], PlannedBlock>,
    pub door_pos: Option<[i32; 3]>,
    pub living: LivingPlan,
}

impl GeneratedBlueprint {
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn non_air_count(&self) -> usize {
        self.blocks
            .values()
            .filter(|b| b.block_id != "minecraft:air")
            .count()
    }

    /// Aggregates required non-air item counts sorted descending (`_door` and `_bed` count per 2-block item).
    pub fn material_breakdown(&self) -> (usize, Vec<(String, usize)>) {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut total_blocks = 0usize;
        for planned in self.blocks.values() {
            let id = planned.block_id.as_str();
            if id == "minecraft:air" || id == "minecraft:cave_air" || id == "minecraft:void_air" {
                continue;
            }
            total_blocks += 1;
            *counts.entry(id).or_insert(0) += 1;
        }
        let mut list: Vec<(String, usize)> = counts
            .into_iter()
            .map(|(id, raw)| {
                let adj = if id.ends_with("_door") || id.ends_with("_bed") {
                    raw.div_ceil(2)
                } else {
                    raw
                };
                (id.to_owned(), adj)
            })
            .collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        (total_blocks, list)
    }
}

/// Aggregated Survival item requirements for a blueprint (exact 1:1 craftable/held items).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurvivalCostBreakdown {
    pub items: Vec<(String, u32)>,
    pub needs_water_bucket: bool,
    pub total_items: u32,
}

#[inline]
pub fn is_air_like_id(block_id: &str) -> bool {
    matches!(
        block_id,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:structure_void"
    )
}

#[inline]
pub fn is_double_tall_plant_id(block_id: &str) -> bool {
    matches!(
        block_id,
        "minecraft:tall_grass"
            | "minecraft:large_fern"
            | "minecraft:sunflower"
            | "minecraft:lilac"
            | "minecraft:rose_bush"
            | "minecraft:peony"
            | "minecraft:pitcher_plant"
            | "minecraft:tall_seagrass"
    )
}

/// Maps potted plant block IDs (`minecraft:potted_poppy`) to `("minecraft:flower_pot", plant_item)`.
pub fn potted_block_items(block_id: &str) -> Option<(&'static str, String)> {
    let suffix = block_id.strip_prefix("minecraft:potted_")?;
    let plant = match suffix {
        "azalea_bush" => "minecraft:azalea".to_owned(),
        "flowering_azalea_bush" => "minecraft:flowering_azalea".to_owned(),
        other => format!("minecraft:{other}"),
    };
    Some(("minecraft:flower_pot", plant))
}

/// Maps creative-only / exploit-prone blueprint blocks to Survival-safe equivalents (`None` if already fair).
pub fn survival_banned_replacement(block_id: &str) -> Option<&'static str> {
    if block_id.starts_with("minecraft:deepslate_") && block_id.ends_with("_ore") {
        return Some("minecraft:deepslate");
    }
    if block_id.ends_with("_ore") || block_id == "minecraft:ancient_debris" {
        return Some("minecraft:stone");
    }
    if let Some(rest) = block_id.strip_prefix("minecraft:infested_") {
        return Some(match rest {
            "deepslate" => "minecraft:deepslate",
            "cobblestone" => "minecraft:cobblestone",
            "stone_bricks" => "minecraft:stone_bricks",
            "mossy_stone_bricks" => "minecraft:mossy_stone_bricks",
            "cracked_stone_bricks" => "minecraft:cracked_stone_bricks",
            "chiseled_stone_bricks" => "minecraft:chiseled_stone_bricks",
            _ => "minecraft:stone",
        });
    }
    match block_id {
        "minecraft:budding_amethyst" => Some("minecraft:amethyst_block"),
        "minecraft:reinforced_deepslate" => Some("minecraft:polished_deepslate"),
        "minecraft:frosted_ice" => Some("minecraft:ice"),
        "minecraft:petrified_oak_slab" => Some("minecraft:oak_slab"),
        "minecraft:end_portal_frame" => Some("minecraft:end_stone_bricks"),
        "minecraft:bedrock"
        | "minecraft:barrier"
        | "minecraft:light"
        | "minecraft:spawner"
        | "minecraft:trial_spawner"
        | "minecraft:vault"
        | "minecraft:end_portal"
        | "minecraft:end_gateway"
        | "minecraft:nether_portal"
        | "minecraft:command_block"
        | "minecraft:chain_command_block"
        | "minecraft:repeating_command_block"
        | "minecraft:structure_block"
        | "minecraft:jigsaw"
        | "minecraft:dragon_egg" => Some("minecraft:air"),
        _ => None,
    }
}

/// Resolves an engine `ItemKey` to its canonical item ID string using the host backend.
pub fn host_item_id(host: &dyn mod_api::Host, key: mod_api::ItemKey) -> Option<String> {
    if host.backend().is_none() {
        return None;
    }
    let s = key.id(host);
    (!s.is_empty()).then_some(s)
}

/// Resolves an engine `BlockKey` to its canonical block ID string using the host block metadata.
#[cfg(test)]
pub fn host_block_id(host: &dyn mod_api::Host, key: mod_api::BlockKey) -> Option<String> {
    host.block_states()
        .name(key)
        .ok()
        .map(str::to_owned)
        .or_else(|| {
            if host.backend().is_none() {
                return None;
            }
            let s = key.id(host);
            (!s.is_empty()).then_some(s)
        })
}

/// Maps a placed Minecraft block ID to the canonical held item ID required in Survival.
pub fn resolve_block_to_item_id(host: &dyn mod_api::Host, block_id: &str) -> String {
    match block_id {
        "minecraft:dirt_path" | "minecraft:farmland" => return "minecraft:dirt".to_owned(),
        "minecraft:water_cauldron"
        | "minecraft:lava_cauldron"
        | "minecraft:powder_snow_cauldron" => return "minecraft:cauldron".to_owned(),
        "minecraft:wall_torch" => return "minecraft:torch".to_owned(),
        "minecraft:soul_wall_torch" => return "minecraft:soul_torch".to_owned(),
        "minecraft:redstone_wall_torch" => return "minecraft:redstone_torch".to_owned(),
        "minecraft:copper_wall_torch" => return "minecraft:copper_torch".to_owned(),
        "minecraft:bamboo_sapling" => return "minecraft:bamboo".to_owned(),
        "minecraft:wheat" => return "minecraft:wheat_seeds".to_owned(),
        "minecraft:carrots" => return "minecraft:carrot".to_owned(),
        "minecraft:potatoes" => return "minecraft:potato".to_owned(),
        "minecraft:beetroots" => return "minecraft:beetroot_seeds".to_owned(),
        "minecraft:cocoa" => return "minecraft:cocoa_beans".to_owned(),
        "minecraft:sweet_berry_bush" => return "minecraft:sweet_berries".to_owned(),
        "minecraft:melon_stem" => return "minecraft:melon_seeds".to_owned(),
        "minecraft:pumpkin_stem" => return "minecraft:pumpkin_seeds".to_owned(),
        "minecraft:torchflower_crop" => return "minecraft:torchflower_seeds".to_owned(),
        "minecraft:pitcher_crop" => return "minecraft:pitcher_pod".to_owned(),
        "minecraft:kelp_plant" => return "minecraft:kelp".to_owned(),
        "minecraft:big_dripleaf_stem" => return "minecraft:big_dripleaf".to_owned(),
        "minecraft:cave_vines_plant" | "minecraft:cave_vines" => {
            return "minecraft:glow_berries".to_owned();
        }
        "minecraft:twisting_vines_plant" => return "minecraft:twisting_vines".to_owned(),
        "minecraft:weeping_vines_plant" => return "minecraft:weeping_vines".to_owned(),
        _ => {}
    }
    if let Some(stem) = block_id.strip_suffix("_wall_hanging_sign") {
        return format!("{stem}_hanging_sign");
    }
    if let Some(stem) = block_id.strip_suffix("_wall_sign") {
        return format!("{stem}_sign");
    }
    if let Some(stem) = block_id.strip_suffix("_wall_banner") {
        return format!("{stem}_banner");
    }
    if let Some(stem) = block_id.strip_suffix("_wall_head") {
        return format!("{stem}_head");
    }
    if let Some(stem) = block_id.strip_suffix("_wall_skull") {
        return format!("{stem}_skull");
    }
    if let Some(stem) = block_id.strip_suffix("_wall_fan") {
        return format!("{stem}_fan");
    }
    if let Some(bk) = host.block_key(block_id)
        && let Some(ik) = host.block_item(bk)
        && let Some(id) = host_item_id(host, ik)
        && id != "minecraft:air"
    {
        return id;
    }
    block_id.to_owned()
}

/// Computes exact per-position Survival item charges: `Vec<(item_id, count)>` + `needs_water_bucket`.
pub fn resolve_planned_survival_items(
    host: &dyn mod_api::Host,
    block_id: &str,
    props: &[(&str, &str)],
    door_has_lower_partner: bool,
    bed_has_foot_partner: bool,
) -> (Vec<(String, u32)>, bool) {
    if is_air_like_id(block_id)
        || matches!(
            block_id,
            "minecraft:fire" | "minecraft:soul_fire" | "minecraft:bubble_column" | "minecraft:moving_piston"
        )
    {
        return (Vec::new(), false);
    }
    if block_id == "minecraft:water" {
        return (Vec::new(), true);
    }
    if block_id == "minecraft:lava" {
        return (vec![("minecraft:lava_bucket".to_owned(), 1)], false);
    }
    if block_id.ends_with("_door") {
        let is_upper = props.iter().any(|&(k, v)| k == "half" && v == "upper");
        if is_upper || door_has_lower_partner {
            return (Vec::new(), false);
        }
        return (vec![(resolve_block_to_item_id(host, block_id), 1)], false);
    }
    if block_id.ends_with("_bed") {
        let is_head = props.iter().any(|&(k, v)| k == "part" && v == "head");
        if is_head || bed_has_foot_partner {
            return (Vec::new(), false);
        }
        return (vec![(resolve_block_to_item_id(host, block_id), 1)], false);
    }
    if is_double_tall_plant_id(block_id) && props.iter().any(|&(k, v)| k == "half" && v == "upper") {
        return (Vec::new(), false);
    }
    let mult = if block_id.ends_with("_slab") && props.iter().any(|&(k, v)| k == "type" && v == "double") {
        2
    } else {
        1
    };
    if let Some((pot, plant)) = potted_block_items(block_id) {
        return (vec![(pot.to_owned(), mult), (plant, mult)], false);
    }
    match block_id {
        "minecraft:water_cauldron" => (vec![("minecraft:cauldron".to_owned(), mult)], true),
        "minecraft:lava_cauldron" => (
            vec![
                ("minecraft:cauldron".to_owned(), mult),
                ("minecraft:lava_bucket".to_owned(), mult),
            ],
            false,
        ),
        "minecraft:powder_snow_cauldron" => (
            vec![
                ("minecraft:cauldron".to_owned(), mult),
                ("minecraft:powder_snow_bucket".to_owned(), mult),
            ],
            false,
        ),
        _ => (vec![(resolve_block_to_item_id(host, block_id), mult)], false),
    }
}

/// Computes exact Survival item breakdown for a generated blueprint (safe on both client and server hosts).
pub fn compute_blueprint_survival_cost(
    host: &dyn mod_api::Host,
    bp: &GeneratedBlueprint,
) -> SurvivalCostBreakdown {
    compute_blueprint_survival_cost_filtered(host, bp, true)
}

pub fn compute_blueprint_survival_cost_filtered(
    host: &dyn mod_api::Host,
    bp: &GeneratedBlueprint,
    strip_ores_and_banned: bool,
) -> SurvivalCostBreakdown {
    let mut map: BTreeMap<String, u32> = BTreeMap::new();
    let mut needs_water_bucket = false;
    let mut door_raw: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut bed_raw: BTreeMap<String, (u32, u32)> = BTreeMap::new();

    for planned in bp.blocks.values() {
        let mut bid = planned.block_id.as_str();
        let mut props: &[(&str, &str)] = &planned.props;
        if strip_ores_and_banned
            && let Some(rep) = survival_banned_replacement(bid)
        {
            bid = rep;
            props = &[];
        }
        if bid.ends_with("_door") {
            let e = door_raw.entry(resolve_block_to_item_id(host, bid)).or_insert((0, 0));
            e.1 += 1;
            if props.iter().any(|&(k, v)| k == "half" && v == "lower") {
                e.0 += 1;
            }
            continue;
        }
        if bid.ends_with("_bed") {
            let e = bed_raw.entry(resolve_block_to_item_id(host, bid)).or_insert((0, 0));
            e.1 += 1;
            if props.iter().any(|&(k, v)| k == "part" && v == "foot") {
                e.0 += 1;
            }
            continue;
        }
        let (items, water) = resolve_planned_survival_items(host, bid, props, false, false);
        needs_water_bucket |= water;
        for (item_id, cnt) in items {
            *map.entry(item_id).or_insert(0) += cnt;
        }
    }

    for (item_id, (lower_cnt, total_cnt)) in door_raw {
        let cnt = if lower_cnt > 0 { lower_cnt } else { total_cnt.div_ceil(2) };
        if cnt > 0 {
            *map.entry(item_id).or_insert(0) += cnt;
        }
    }
    for (item_id, (foot_cnt, total_cnt)) in bed_raw {
        let cnt = if foot_cnt > 0 { foot_cnt } else { total_cnt.div_ceil(2) };
        if cnt > 0 {
            *map.entry(item_id).or_insert(0) += cnt;
        }
    }

    let mut items: Vec<(String, u32)> = map.into_iter().collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total_items = items.iter().map(|(_, c)| *c).sum();
    SurvivalCostBreakdown {
        items,
        needs_water_bucket,
        total_items,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalGrid {
    pub w: i32,
    pub d: i32,
    pub facing: CardinalFacing,
    pub orig_w: i32,
    pub orig_d: i32,
}

impl LocalGrid {
    pub fn new(width: u16, depth: u16, facing: CardinalFacing) -> Self {
        let orig_w = i32::from(width.clamp(7, 96));
        let orig_d = i32::from(depth.clamp(7, 96));
        let (w, d) = match facing {
            CardinalFacing::North | CardinalFacing::South => (orig_w, orig_d),
            CardinalFacing::East | CardinalFacing::West => (orig_d, orig_w),
        };
        Self {
            w,
            d,
            facing,
            orig_w,
            orig_d,
        }
    }

    pub fn to_local_xz(&self, u: i32, v: i32) -> [i32; 2] {
        match self.facing {
            CardinalFacing::South => [u, v],
            CardinalFacing::North => [self.w - 1 - u, self.d - 1 - v],
            CardinalFacing::East => [v, self.w - 1 - u],
            CardinalFacing::West => [self.d - 1 - v, u],
        }
    }

    pub fn in_bounds(&self, u: i32, v: i32) -> bool {
        u >= 0 && u < self.w && v >= 0 && v < self.d
    }

    pub fn idx(&self, u: i32, v: i32) -> usize {
        (v * self.w + u) as usize
    }

    pub fn dir_front(&self) -> &'static str {
        self.facing.as_mc()
    }

    pub fn dir_back(&self) -> &'static str {
        match self.facing {
            CardinalFacing::North => "south",
            CardinalFacing::South => "north",
            CardinalFacing::East => "west",
            CardinalFacing::West => "east",
        }
    }

    pub fn dir_right(&self) -> &'static str {
        match self.facing {
            CardinalFacing::South => "east",
            CardinalFacing::North => "west",
            CardinalFacing::East => "north",
            CardinalFacing::West => "south",
        }
    }

    pub fn dir_left(&self) -> &'static str {
        match self.facing {
            CardinalFacing::South => "west",
            CardinalFacing::North => "east",
            CardinalFacing::East => "south",
            CardinalFacing::West => "north",
        }
    }

    pub fn uv_to_mc_dir(&self, du: i32, dv: i32) -> &'static str {
        if dv > 0 {
            self.dir_front()
        } else if dv < 0 {
            self.dir_back()
        } else if du > 0 {
            self.dir_right()
        } else {
            self.dir_left()
        }
    }

    pub fn dir_str_to_facing(dir: &str) -> CardinalFacing {
        match dir {
            "north" => CardinalFacing::North,
            "east" => CardinalFacing::East,
            "west" => CardinalFacing::West,
            _ => CardinalFacing::South,
        }
    }

    pub fn uv_to_facing(&self, du: i32, dv: i32) -> CardinalFacing {
        Self::dir_str_to_facing(self.uv_to_mc_dir(du, dv))
    }

    pub fn axis_u(&self) -> &'static str {
        match self.facing {
            CardinalFacing::North | CardinalFacing::South => "x",
            CardinalFacing::East | CardinalFacing::West => "z",
        }
    }

    pub fn axis_v(&self) -> &'static str {
        match self.facing {
            CardinalFacing::North | CardinalFacing::South => "z",
            CardinalFacing::East | CardinalFacing::West => "x",
        }
    }
}

pub(crate) fn is_log_or_pillar(block_id: &str) -> bool {
    block_id.ends_with("_log")
        || block_id.ends_with("_wood")
        || block_id.ends_with("_stem")
        || block_id.ends_with("_hyphae")
        || block_id.ends_with("_pillar")
        || block_id.ends_with("basalt")
        || matches!(
            block_id,
            "minecraft:bamboo_block" | "minecraft:stripped_bamboo_block"
        )
}

pub(crate) fn is_lantern(block_id: &str) -> bool {
    block_id.ends_with("lantern") && block_id != "minecraft:sea_lantern"
}

pub(crate) fn make_block_with_axis(block_id: &str, axis: &'static str) -> PlannedBlock {
    if is_log_or_pillar(block_id) {
        PlannedBlock::with_props(block_id.to_owned(), vec![("axis", axis)])
    } else {
        PlannedBlock::simple(block_id.to_owned())
    }
}

pub(crate) fn make_frame_block_at(
    palette: &MaterialPalette,
    axis: &'static str,
    seed: u64,
    u: i32,
    y: i32,
    v: i32,
) -> PlannedBlock {
    make_block_with_axis(&palette.pick(3, seed, u, y, v), axis)
}

pub(crate) fn make_beam_block_at(
    palette: &MaterialPalette,
    axis: &'static str,
    seed: u64,
    u: i32,
    y: i32,
    v: i32,
) -> PlannedBlock {
    make_block_with_axis(&palette.pick(14, seed, u, y, v), axis)
}

pub(crate) fn make_pillar_block_at(
    palette: &MaterialPalette,
    axis: &'static str,
    seed: u64,
    u: i32,
    y: i32,
    v: i32,
) -> PlannedBlock {
    make_block_with_axis(&palette.pick(15, seed, u, y, v), axis)
}

pub(crate) fn make_wall_sconce(block_id: &str, facing: &'static str) -> PlannedBlock {
    match block_id {
        "minecraft:torch" => PlannedBlock::with_props("minecraft:wall_torch", vec![("facing", facing)]),
        "minecraft:soul_torch" => PlannedBlock::with_props("minecraft:soul_wall_torch", vec![("facing", facing)]),
        "minecraft:copper_torch" => PlannedBlock::with_props("minecraft:copper_wall_torch", vec![("facing", facing)]),
        id if is_lantern(id) => PlannedBlock::with_props(id.to_owned(), vec![("hanging", "false")]),
        "minecraft:end_rod" => PlannedBlock::with_props("minecraft:end_rod", vec![("facing", facing)]),
        id => PlannedBlock::simple(id.to_owned()),
    }
}

pub(crate) fn resolve_slab_id(block_id: &str) -> String {
    MaterialPalette::resolve_slab_id(block_id)
}

pub(crate) fn make_stair(block_id: &str, facing: &'static str, half: &'static str) -> PlannedBlock {
    PlannedBlock::with_props(
        block_id.to_owned(),
        vec![("facing", facing), ("half", half), ("shape", "straight")],
    )
}

pub(crate) fn make_slab(block_id: &str, slab_type: &'static str) -> PlannedBlock {
    PlannedBlock::with_props(resolve_slab_id(block_id), vec![("type", slab_type)])
}

pub(crate) fn make_trapdoor(
    block_id: &str,
    facing: &'static str,
    half: &'static str,
    open: bool,
) -> PlannedBlock {
    PlannedBlock::with_props(
        block_id.to_owned(),
        vec![
            ("facing", facing),
            ("half", half),
            ("open", if open { "true" } else { "false" }),
        ],
    )
}

pub(crate) fn make_leaves(block_id: &str) -> PlannedBlock {
    if block_id.ends_with("_leaves") {
        PlannedBlock::with_props(
            block_id.to_owned(),
            vec![("persistent", "true"), ("distance", "1")],
        )
    } else {
        PlannedBlock::simple(block_id.to_owned())
    }
}

pub(crate) fn set_uv(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    u: i32,
    y: i32,
    v: i32,
    block: PlannedBlock,
) {
    if !grid.in_bounds(u, v) {
        return;
    }
    let [lx, lz] = grid.to_local_xz(u, v);
    blocks.insert([lx, y, lz], block);
}

pub(crate) fn get_uv<'a>(
    blocks: &'a BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    u: i32,
    y: i32,
    v: i32,
) -> Option<&'a PlannedBlock> {
    if !grid.in_bounds(u, v) {
        return None;
    }
    let [lx, lz] = grid.to_local_xz(u, v);
    blocks.get(&[lx, y, lz])
}

pub(crate) fn is_solid_or_occupied(
    blocks: &BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    u: i32,
    y: i32,
    v: i32,
) -> bool {
    get_uv(blocks, grid, u, y, v).is_some_and(|b| b.block_id != "minecraft:air")
}

pub(crate) fn terrain_rel_at(
    terrain_offsets: Option<&[i32]>,
    grid: LocalGrid,
    u: i32,
    v: i32,
) -> i32 {
    if !grid.in_bounds(u, v) {
        return 0;
    }
    let [lx, lz] = grid.to_local_xz(u, v);
    terrain_offsets
        .and_then(|off| off.get((lz * grid.orig_w + lx) as usize).copied())
        .unwrap_or(0)
}

pub(crate) fn water_depth_at(
    water_depths: Option<&[i32]>,
    grid: LocalGrid,
    u: i32,
    v: i32,
) -> i32 {
    if !grid.in_bounds(u, v) {
        return 0;
    }
    let [lx, lz] = grid.to_local_xz(u, v);
    water_depths
        .and_then(|wd| wd.get((lz * grid.orig_w + lx) as usize).copied())
        .unwrap_or(0)
        .max(0)
}

pub(crate) fn fill_rect(
    fp: &mut [bool],
    grid: LocalGrid,
    u0: i32,
    v0: i32,
    u1: i32,
    v1: i32,
    val: bool,
) {
    for v in v0.max(0)..=v1.min(grid.d - 1) {
        for u in u0.max(0)..=u1.min(grid.w - 1) {
            fp[grid.idx(u, v)] = val;
        }
    }
}

pub(crate) fn compute_tight_bounds(grid: LocalGrid, fp: &[bool]) -> [i32; 4] {
    let mut b_u0 = grid.w;
    let mut b_v0 = grid.d;
    let mut b_u1 = 0;
    let mut b_v1 = 0;
    for v in 0..grid.d {
        for u in 0..grid.w {
            if fp[grid.idx(u, v)] {
                b_u0 = b_u0.min(u);
                b_v0 = b_v0.min(v);
                b_u1 = b_u1.max(u);
                b_v1 = b_v1.max(v);
            }
        }
    }
    [b_u0, b_v0, b_u1, b_v1]
}

pub(crate) fn is_fp(grid: LocalGrid, fp: &[bool], u: i32, v: i32) -> bool {
    grid.in_bounds(u, v) && fp[grid.idx(u, v)]
}

pub(crate) fn compute_edge_distance(grid: LocalGrid, fp: &[bool]) -> Vec<i32> {
    let mut dist = vec![i32::MAX; fp.len()];
    let mut queue = VecDeque::new();
    for v in 0..grid.d {
        for u in 0..grid.w {
            let i = grid.idx(u, v);
            if !fp[i] {
                dist[i] = 0;
                queue.push_back((u, v));
            } else if u == 0 || v == 0 || u == grid.w - 1 || v == grid.d - 1 {
                dist[i] = 1;
                queue.push_back((u, v));
            }
        }
    }
    while let Some((u, v)) = queue.pop_front() {
        let d0 = dist[grid.idx(u, v)];
        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nu = u + du;
            let nv = v + dv;
            if grid.in_bounds(nu, nv) {
                let ni = grid.idx(nu, nv);
                if fp[ni] && dist[ni] > d0 + 1 {
                    dist[ni] = d0 + 1;
                    queue.push_back((nu, nv));
                }
            }
        }
    }
    dist
}

pub(crate) fn style_carpet(style: BuildStyle) -> &'static str {
    match style {
        BuildStyle::Gothic | BuildStyle::Medieval | BuildStyle::Classical => "minecraft:red_carpet",
        BuildStyle::Japanese | BuildStyle::Modern | BuildStyle::Desert => "minecraft:white_carpet",
        _ => "minecraft:moss_carpet",
    }
}

pub(crate) fn style_pot(style: BuildStyle) -> &'static str {
    match style {
        BuildStyle::Japanese => "minecraft:potted_cherry_sapling",
        BuildStyle::Cottage => "minecraft:potted_red_tulip",
        BuildStyle::Nordic | BuildStyle::Gothic => "minecraft:potted_fern",
        BuildStyle::Modern => "minecraft:potted_azalea_bush",
        _ => "minecraft:potted_oak_sapling",
    }
}

fn dir_vec(dir: &str) -> (i32, i32) {
    match dir {
        "north" => (0, -1),
        "east" => (1, 0),
        "south" => (0, 1),
        _ => (-1, 0),
    }
}

fn dir_cw(dir: &str) -> &'static str {
    match dir {
        "north" => "east",
        "east" => "south",
        "south" => "west",
        _ => "north",
    }
}

fn dir_ccw(dir: &str) -> &'static str {
    match dir {
        "north" => "west",
        "west" => "south",
        "south" => "east",
        _ => "north",
    }
}

fn is_full_connect_solid(b: &PlannedBlock) -> bool {
    let id = b.block_id.as_str();
    !matches!(
        id,
        "minecraft:air"
            | "minecraft:water"
            | "minecraft:lava"
            | "minecraft:ladder"
            | "minecraft:torch"
            | "minecraft:lantern"
            | "minecraft:soul_lantern"
            | "minecraft:copper_lantern"
            | "minecraft:flower_pot"
            | "minecraft:cauldron"
            | "minecraft:water_cauldron"
            | "minecraft:lava_cauldron"
            | "minecraft:anvil"
            | "minecraft:lectern"
            | "minecraft:enchanting_table"
            | "minecraft:decorated_pot"
            | "minecraft:iron_chain"
            | "minecraft:lightning_rod"
            | "minecraft:bell"
            | "minecraft:composter"
            | "minecraft:campfire"
            | "minecraft:soul_campfire"
            | "minecraft:cake"
            | "minecraft:sea_pickle"
            | "minecraft:jukebox"
            | "minecraft:ender_chest"
            | "minecraft:glass"
            | "minecraft:copper_grate"
            | "minecraft:iron_bars"
    ) && !id.ends_with("_door")
        && !id.ends_with("_bed")
        && !id.ends_with("_carpet")
        && !id.ends_with("_trapdoor")
        && !id.ends_with("_slab")
        && !id.ends_with("_stairs")
        && !id.ends_with("_fence")
        && !id.ends_with("_fence_gate")
        && !id.ends_with("_wall")
        && !id.ends_with("_shelf")
        && !id.ends_with("glass_pane")
        && !id.ends_with("_leaves")
        && !id.ends_with("_pressure_plate")
        && !id.ends_with("_banner")
        && !id.ends_with("_sign")
        && !id.starts_with("minecraft:potted_")
        && !matches!(id, "minecraft:lever" | "minecraft:tripwire_hook" | "minecraft:daylight_detector")
}

fn prop_val(b: &PlannedBlock, key: &str) -> Option<&'static str> {
    b.props.iter().find(|&&(k, _)| k == key).map(|&(_, v)| v)
}

pub(crate) fn prune_map_unsupported(blocks: &mut BTreeMap<[i32; 3], PlannedBlock>) {
    crate::generator::prune_unsupported_floating_blocks(blocks);
}

/// Computes exact Minecraft 26.3 mitered stair shapes (`outer_*`/`inner_*`) and
/// `north`/`east`/`south`/`west`/`up` connections for glass panes, fences, iron bars, and walls,
/// because chunk-level `BlockEdit` writes raw states without shape-update neighbor ticks.
pub(crate) fn resolve_connections_and_shapes(blocks: &mut BTreeMap<[i32; 3], PlannedBlock>) {
    let snapshot = blocks.clone();
    let cardinal = [
        ("north", 0i32, -1i32),
        ("east", 1, 0),
        ("south", 0, 1),
        ("west", -1, 0),
    ];

    for (&[x, y, z], blk) in blocks.iter_mut() {
        let id = blk.block_id.as_str();
        if id.ends_with("_stairs") {
            let facing = prop_val(blk, "facing").unwrap_or("north");
            let half = prop_val(blk, "half").unwrap_or("bottom");
            let (fx, fz) = dir_vec(facing);
            let cw = dir_cw(facing);
            let ccw = dir_ccw(facing);
            let (cwx, cwz) = dir_vec(cw);
            let (ccwx, ccwz) = dir_vec(ccw);

            let stair_at = |px: i32, pz: i32| -> Option<&str> {
                let nb = snapshot.get(&[px, y, pz])?;
                if nb.block_id.ends_with("_stairs") && prop_val(nb, "half") == Some(half) {
                    prop_val(nb, "facing")
                } else {
                    None
                }
            };

            let mut shape = "straight";
            if let Some(ff) = stair_at(x + fx, z + fz) {
                if ff == ccw && stair_at(x + cwx, z + cwz) != Some(facing) {
                    shape = "outer_left";
                } else if ff == cw && stair_at(x + ccwx, z + ccwz) != Some(facing) {
                    shape = "outer_right";
                }
            } else if let Some(bf) = stair_at(x - fx, z - fz) {
                if bf == ccw && stair_at(x + ccwx, z + ccwz) != Some(facing) {
                    shape = "inner_left";
                } else if bf == cw && stair_at(x + cwx, z + cwz) != Some(facing) {
                    shape = "inner_right";
                }
            }

            blk.props = vec![
                ("facing", facing),
                ("half", half),
                ("shape", shape),
                ("waterlogged", "false"),
            ];
        } else if id.ends_with("glass_pane") || id == "minecraft:iron_bars" {
            let mut props = Vec::with_capacity(5);
            for (dname, dx, dz) in cardinal {
                let conn = snapshot.get(&[x + dx, y, z + dz]).is_some_and(|nb| {
                    let nid = nb.block_id.as_str();
                    nid.ends_with("glass_pane")
                        || nid == "minecraft:iron_bars"
                        || nid == "minecraft:glass"
                        || nid == "minecraft:copper_grate"
                        || is_full_connect_solid(nb)
                });
                props.push((dname, if conn { "true" } else { "false" }));
            }
            props.push(("waterlogged", "false"));
            blk.props = props;
        } else if id.ends_with("_fence") {
            let is_nether = id == "minecraft:nether_brick_fence";
            let mut props = Vec::with_capacity(5);
            for (dname, dx, dz) in cardinal {
                let conn = snapshot.get(&[x + dx, y, z + dz]).is_some_and(|nb| {
                    let nid = nb.block_id.as_str();
                    (nid.ends_with("_fence") && (nid == "minecraft:nether_brick_fence") == is_nether)
                        || nid.ends_with("_fence_gate")
                        || is_full_connect_solid(nb)
                });
                props.push((dname, if conn { "true" } else { "false" }));
            }
            props.push(("waterlogged", "false"));
            blk.props = props;
        } else if id.ends_with("_wall") {
            let above = snapshot.get(&[x, y + 1, z]);
            let above_solid = above.is_some_and(|a| is_full_connect_solid(a) || a.block_id.ends_with("_wall"));
            let mut props = Vec::with_capacity(6);
            let mut arms = ["none"; 4];
            for (idx, &(dname, dx, dz)) in cardinal.iter().enumerate() {
                let conn = snapshot.get(&[x + dx, y, z + dz]).is_some_and(|nb| {
                    let nid = nb.block_id.as_str();
                    nid.ends_with("_wall") || nid.ends_with("_fence_gate") || is_full_connect_solid(nb)
                });
                let val = if !conn {
                    "none"
                } else if above_solid
                    && snapshot
                        .get(&[x + dx, y + 1, z + dz])
                        .is_some_and(|na| is_full_connect_solid(na) || na.block_id.ends_with("_wall"))
                {
                    "tall"
                } else {
                    "low"
                };
                arms[idx] = val;
                props.push((dname, val));
            }
            let straight_ns = arms[0] != "none" && arms[2] != "none" && arms[1] == "none" && arms[3] == "none";
            let straight_ew = arms[1] != "none" && arms[3] != "none" && arms[0] == "none" && arms[2] == "none";
            let post_up = above.is_some_and(|a| a.block_id != "minecraft:air") || (!straight_ns && !straight_ew);
            props.push(("up", if post_up { "true" } else { "false" }));
            props.push(("waterlogged", "false"));
            blk.props = props;
        }
    }
}

/// Clamps `v` into `[lo, hi]` safely without panicking if computed bounds invert (`lo > hi`).
#[inline]
pub(crate) fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if lo >= hi { hi } else { v.clamp(lo, hi) }
}

impl LivingPlan {
    /// Filters signs, banners, and entities according to resolved `living_decor` & `spawn_npcs` flags.
    pub(crate) fn apply_filters(&mut self, living_decor: bool, spawn_npcs: bool) {
        if !living_decor {
            self.signs.clear();
            self.banners.clear();
            self.entities.retain(|e| !e.is_decor);
        }
        if !spawn_npcs {
            self.entities.retain(|e| e.is_decor);
        }
    }

    /// Materializes any placeholder `air` sign/banner marker coordinates into real `*_wall_sign`/`*_sign`
    /// and `*_wall_banner`/`*_banner` blocks attached to adjacent walls or solid floors underneath.
    pub(crate) fn materialize_signs_and_banners(
        &self,
        blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
        wood_prefix: &str,
    ) {
        let wall_dirs = [
            ("south", 0i32, -1i32),
            ("north", 0, 1),
            ("east", -1, 0),
            ("west", 1, 0),
        ];
        let is_wall_back = |blocks: &BTreeMap<[i32; 3], PlannedBlock>, p: [i32; 3]| -> bool {
            blocks
                .get(&p)
                .is_some_and(|b| is_full_connect_solid(b))
        };

        for s in &self.signs {
            let needs_fill = blocks.get(&s.pos).is_none_or(|b| b.block_id == "minecraft:air");
            if !needs_fill {
                continue;
            }
            let [x, y, z] = s.pos;
            if let Some(&(face, _, _)) = wall_dirs
                .iter()
                .find(|&&(_, bx, bz)| is_wall_back(blocks, [x + bx, y, z + bz]))
            {
                blocks.insert(
                    s.pos,
                    PlannedBlock::with_props(
                        format!("minecraft:{wood_prefix}_wall_sign"),
                        vec![("facing", face), ("waterlogged", "false")],
                    ),
                );
            } else if blocks.get(&[x, y - 1, z]).is_some_and(|b| b.block_id != "minecraft:air") {
                blocks.insert(
                    s.pos,
                    PlannedBlock::with_props(
                        format!("minecraft:{wood_prefix}_sign"),
                        vec![("rotation", "0"), ("waterlogged", "false")],
                    ),
                );
            }
        }

        for b_plan in &self.banners {
            let needs_fill = blocks
                .get(&b_plan.pos)
                .is_none_or(|b| b.block_id == "minecraft:air");
            if !needs_fill {
                continue;
            }
            let [x, y, z] = b_plan.pos;
            if let Some(&(face, _, _)) = wall_dirs
                .iter()
                .find(|&&(_, bx, bz)| is_wall_back(blocks, [x + bx, y, z + bz]))
            {
                blocks.insert(
                    b_plan.pos,
                    PlannedBlock::with_props(
                        format!("minecraft:{}_wall_banner", b_plan.primary_color),
                        vec![("facing", face)],
                    ),
                );
            } else if blocks.get(&[x, y - 1, z]).is_some_and(|b| b.block_id != "minecraft:air") {
                blocks.insert(
                    b_plan.pos,
                    PlannedBlock::with_props(
                        format!("minecraft:{}_banner", b_plan.primary_color),
                        vec![("rotation", "0")],
                    ),
                );
            }
        }
    }
}
