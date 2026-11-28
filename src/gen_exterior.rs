use std::collections::BTreeMap;

use crate::gen_common::{
    LivingEntityKind, LivingPlan, LocalGrid, PlannedBanner, PlannedBlock, PlannedEntity,
    PlannedSign, SignPurpose, get_uv, is_fp, is_lantern, is_solid_or_occupied,
    make_frame_block_at, make_leaves, make_pillar_block_at, make_slab, make_stair, make_trapdoor,
    set_uv, style_pot, terrain_rel_at, water_depth_at,
};
use crate::gen_interior::{
    banner_theme_for_spec, is_opaque_wall_block, wood_prefix_for_palette,
};
use crate::model::{BuildCategory, BuildStyle, MaterialPalette};
use crate::noise::{NoiseField, SplitMix64};
use crate::parser::{BlueprintSpec, StructureTheme};

/// Anchors a yard pillar, fence post, cauldron, or tree root solidly into local ground/lot foundation.
#[allow(clippy::too_many_arguments)]
fn anchor_yard_foundation(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    u: i32,
    v: i32,
    ground_y: i32,
    top_y: i32,
    pal: &MaterialPalette,
    seed: u64,
    adapt_terrain: bool,
) {
    let min_y = if adapt_terrain {
        (ground_y - 2).clamp(-16, ground_y.min(top_y))
    } else {
        ground_y.min(top_y).min(0)
    };
    for fy in min_y..=top_y {
        set_uv(
            blocks,
            grid,
            u,
            fy,
            v,
            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, u, fy, v)),
        );
    }
}

/// Places terrain-adaptive plinth, optional basement vault, lakeside/hillside stilts, & Japanese Engawa deck.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_foundation_and_basement(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    noise: NoiseField,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
) {
    let y_top = i32::from(spec.foundation_height);
    if spec.on_stilts {
        for v in 0..grid.d {
            for u in 0..grid.w {
                if !fp[grid.idx(u, v)] {
                    continue;
                }
                let is_boundary = !is_fp(grid, fp, u - 1, v)
                    || !is_fp(grid, fp, u + 1, v)
                    || !is_fp(grid, fp, u, v - 1)
                    || !is_fp(grid, fp, u, v + 1);
                let is_corner = (!is_fp(grid, fp, u - 1, v) || !is_fp(grid, fp, u + 1, v))
                    && (!is_fp(grid, fp, u, v - 1) || !is_fp(grid, fp, u, v + 1));

                // Platform joists & timber deck directly beneath the first floor.
                let deck_y = y_top - 1;
                let deck_blk = if is_boundary {
                    make_frame_block_at(
                        pal,
                        if !is_fp(grid, fp, u, v - 1) || !is_fp(grid, fp, u, v + 1) {
                            grid.axis_u()
                        } else {
                            grid.axis_v()
                        },
                        seed,
                        u,
                        deck_y,
                        v,
                    )
                } else {
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, u, deck_y, v))
                };
                set_uv(blocks, grid, u, deck_y, v, deck_blk);

                let is_pier_col = is_corner
                    || (is_boundary && (u % 4 == 0 || v % 4 == 0))
                    || (u % 4 == 0 && v % 4 == 0);
                let terr_rel = terrain_rel_at(terrain_offsets, grid, u, v);
                let wdepth = water_depth_at(water_depths, grid, u, v);
                let solid_ground = terr_rel - wdepth;

                if is_pier_col {
                    let stilt_bottom = (solid_ground - 1).clamp(-14, deck_y - 1);
                    for y in stilt_bottom..=deck_y {
                        let blk = if y <= solid_ground + 1 {
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, u, y, v))
                        } else {
                            make_frame_block_at(pal, "y", seed, u, y, v)
                        };
                        set_uv(blocks, grid, u, y, v, blk);
                    }
                    // Decorative under-deck knee braces flanking pier pilings.
                    if is_boundary && deck_y - 1 > solid_ground {
                        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            if is_fp(grid, fp, u + du, v + dv) && !is_solid_or_occupied(blocks, grid, u + du, deck_y - 1, v + dv) {
                                set_uv(
                                    blocks,
                                    grid,
                                    u + du,
                                    deck_y - 1,
                                    v + dv,
                                    make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u + du, deck_y - 1, v + dv), "top"),
                                );
                            }
                        }
                    }
                } else if is_boundary && deck_y - 1 > solid_ground {
                    set_uv(
                        blocks,
                        grid,
                        u,
                        deck_y - 1,
                        v,
                        make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, deck_y - 1, v), "top"),
                    );
                }
            }
        }
    } else {
        for v in 0..grid.d {
            for u in 0..grid.w {
                if !fp[grid.idx(u, v)] {
                    continue;
                }
                let terrain_rel = terrain_rel_at(terrain_offsets, grid, u, v);
                let wdepth = water_depth_at(water_depths, grid, u, v);
                let seabed_rel = terrain_rel - wdepth;
                let is_boundary = !is_fp(grid, fp, u - 1, v)
                    || !is_fp(grid, fp, u + 1, v)
                    || !is_fp(grid, fp, u, v - 1)
                    || !is_fp(grid, fp, u, v + 1);
                let skirt_bottom = if spec.basement {
                    seabed_rel.clamp(-16, -4).min(-4)
                } else if adapt_terrain {
                    seabed_rel.clamp(-16, 0)
                } else {
                    0
                };

                for y in skirt_bottom..y_top {
                    if spec.basement && !is_boundary && (-3..0).contains(&y) {
                        set_uv(blocks, grid, u, y, v, PlannedBlock::simple("minecraft:air"));
                        continue;
                    }
                    let n = noise.fbm_3d(u as f64 * 0.38, y as f64 * 0.42, v as f64 * 0.38, 3);
                    let blk = if n > (0.90 - f64::from(spec.weathering) * 0.60) {
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL_ACCENT, seed, u, y, v))
                    } else {
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, u, y, v))
                    };
                    set_uv(blocks, grid, u, y, v, blk);
                }
            }
        }
    }

    // Place basement storage props & ceiling lanterns when interior depth >= 3.
    if spec.basement {
        for v in 1..(grid.d - 1) {
            for u in 1..(grid.w - 1) {
                let inner = is_fp(grid, fp, u, v)
                    && is_fp(grid, fp, u - 1, v)
                    && is_fp(grid, fp, u + 1, v)
                    && is_fp(grid, fp, u, v - 1)
                    && is_fp(grid, fp, u, v + 1);
                if !inner {
                    continue;
                }
                let bas_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, u, -1, v);
                if u % 4 == 2 && v % 4 == 2 && is_lantern(&bas_light) {
                    set_uv(
                        blocks,
                        grid,
                        u,
                        -1,
                        v,
                        PlannedBlock::with_props(bas_light, vec![("hanging", "true")]),
                    );
                } else if !is_fp(grid, fp, u - 2, v) && (u + v) % 3 == 0 {
                    set_uv(
                        blocks,
                        grid,
                        u,
                        -3,
                        v,
                        PlannedBlock::with_props("minecraft:barrel", vec![("facing", "up")]),
                    );
                }
            }
        }
    }

    // Japanese wrap-around Engawa veranda deck (grounded on slopes with masonry skirt plinth).
    if spec.style == BuildStyle::Japanese && spec.category != BuildCategory::Tower {
        let engawa_y = i32::from(spec.foundation_height);
        for v in 0..grid.d {
            for u in 0..grid.w {
                if fp[grid.idx(u, v)] {
                    continue;
                }
                let adj = is_fp(grid, fp, u - 1, v)
                    || is_fp(grid, fp, u + 1, v)
                    || is_fp(grid, fp, u, v - 1)
                    || is_fp(grid, fp, u, v + 1);
                if adj {
                    if !spec.on_stilts {
                        let terrain_rel = if adapt_terrain {
                            terrain_rel_at(terrain_offsets, grid, u, v)
                        } else {
                            0
                        };
                        let wdepth = if adapt_terrain {
                            water_depth_at(water_depths, grid, u, v)
                        } else {
                            0
                        };
                        let floor_bot = (terrain_rel - wdepth - 1).clamp(-16, engawa_y - 1);
                        for fy in floor_bot..engawa_y {
                            set_uv(
                                blocks,
                                grid,
                                u,
                                fy,
                                v,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, u, fy, v)),
                            );
                        }
                    }
                    set_uv(
                        blocks,
                        grid,
                        u,
                        engawa_y,
                        v,
                        make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, engawa_y, v), "bottom"),
                    );
                }
            }
        }
    }
}

/// Carves entrance doorway, optional double gate, covered porch, and terrain-reaching stair descent.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_entrance_and_porch(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
    rng: &mut SplitMix64,
) -> (Option<(i32, i32)>, Option<[i32; 3]>) {
    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    let span_top = (b_u1 - b_u0 - 2).max(1);
    let preferred_u = if matches!(
        spec.category,
        BuildCategory::Temple | BuildCategory::Castle | BuildCategory::Pavilion
    ) || matches!(spec.theme, StructureTheme::Tavern | StructureTheme::Greenhouse)
    {
        (b_u0 + b_u1) / 2
    } else {
        match rng.range_i32(0, 2) {
            0 => b_u0 + 2.min(span_top),
            1 => (b_u0 + b_u1) / 2,
            _ => (b_u1 - 2).max(b_u0 + 1),
        }
    };

    let mut best_door: Option<(i32, i32)> = None;
    let mut best_score = i32::MAX;
    for u in (b_u0 + 1)..=(b_u1 - 1) {
        for v in (b_v0..=b_v1).rev() {
            if is_fp(grid, fp, u, v) && !is_fp(grid, fp, u, v + 1) {
                let is_side_wall = is_fp(grid, fp, u - 1, v)
                    && is_fp(grid, fp, u + 1, v)
                    && !is_fp(grid, fp, u - 1, v + 1)
                    && !is_fp(grid, fp, u + 1, v + 1);
                if is_side_wall {
                    let score = (u - preferred_u).abs() + (b_v1 - v) * 2;
                    if score < best_score {
                        best_score = score;
                        best_door = Some((u, v));
                    }
                }
                break;
            }
        }
    }

    let mut door_pos = None;
    if let Some((du, dv)) = best_door {
        let door_base_y = i32::from(spec.foundation_height) + 1;
        let is_wide_door = matches!(
            spec.category,
            BuildCategory::Barn | BuildCategory::Castle | BuildCategory::Temple
        ) && is_fp(grid, fp, du + 1, dv)
            && is_fp(grid, fp, du + 2, dv)
            && is_fp(grid, fp, du + 1, dv - 1)
            && !is_fp(grid, fp, du + 1, dv + 1)
            && !is_fp(grid, fp, du + 2, dv + 1);
        let recessed_entry = !is_wide_door
            && spec.porch
            && (b_u1 - b_u0) >= 8
            && (b_v1 - b_v0) >= 8
            && matches!(
                spec.style,
                BuildStyle::Japanese | BuildStyle::Medieval | BuildStyle::Cottage
            )
            && is_fp(grid, fp, du, dv - 1)
            && is_fp(grid, fp, du, dv - 2)
            && is_fp(grid, fp, du - 1, dv - 1)
            && is_fp(grid, fp, du + 1, dv - 1)
            && is_fp(grid, fp, du - 1, dv)
            && is_fp(grid, fp, du + 1, dv);

        let actual_dv = if recessed_entry { dv - 1 } else { dv };
        let right_jamb_u = if is_wide_door { du + 2 } else { du + 1 };
        if recessed_entry {
            set_uv(
                blocks,
                grid,
                du,
                door_base_y - 1,
                dv,
                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, du, door_base_y - 1, dv)),
            );
            set_uv(blocks, grid, du, door_base_y, dv, PlannedBlock::simple("minecraft:air"));
            set_uv(blocks, grid, du, door_base_y + 1, dv, PlannedBlock::simple("minecraft:air"));
            set_uv(
                blocks,
                grid,
                du,
                door_base_y + 2,
                dv,
                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, du, door_base_y + 2, dv), grid.dir_front(), "top"),
            );
            for dy in 0..=1 {
                set_uv(blocks, grid, du - 1, door_base_y + dy, dv, make_frame_block_at(pal, "y", seed, du - 1, door_base_y + dy, dv));
                set_uv(blocks, grid, du + 1, door_base_y + dy, dv, make_frame_block_at(pal, "y", seed, du + 1, door_base_y + dy, dv));
                set_uv(blocks, grid, du - 1, door_base_y + dy, actual_dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du - 1, door_base_y + dy, actual_dv)));
                set_uv(blocks, grid, du + 1, door_base_y + dy, actual_dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du + 1, door_base_y + dy, actual_dv)));
            }
            set_uv(blocks, grid, du - 1, door_base_y + 2, dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du - 1, door_base_y + 2, dv)));
            set_uv(blocks, grid, du + 1, door_base_y + 2, dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du + 1, door_base_y + 2, dv)));
            set_uv(blocks, grid, du - 1, door_base_y + 2, actual_dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du - 1, door_base_y + 2, actual_dv)));
            set_uv(blocks, grid, du + 1, door_base_y + 2, actual_dv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, du + 1, door_base_y + 2, actual_dv)));
        } else {
            for dy in 0..=2 {
                for jamb_u in [du - 1, right_jamb_u] {
                    let is_window_or_empty = get_uv(blocks, grid, jamb_u, door_base_y + dy, actual_dv)
                        .is_none_or(|b| {
                            let id = b.block_id.as_str();
                            id == "minecraft:air"
                                || id.contains("glass")
                                || id.ends_with("_grate")
                                || id == "minecraft:iron_bars"
                        });
                    if dy <= 1 || is_window_or_empty {
                        let blk = if dy <= 1 && is_window_or_empty {
                            make_frame_block_at(pal, "y", seed, jamb_u, door_base_y + dy, actual_dv)
                        } else if dy == 2 && is_window_or_empty {
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, jamb_u, door_base_y + dy, actual_dv))
                        } else {
                            continue;
                        };
                        set_uv(blocks, grid, jamb_u, door_base_y + dy, actual_dv, blk);
                    }
                }
            }
        }

        let entrance_door_id = pal.pick(MaterialPalette::SLOT_DOOR, seed, du, door_base_y, actual_dv);
        set_uv(
            blocks,
            grid,
            du,
            door_base_y,
            actual_dv,
            PlannedBlock::with_props(
                entrance_door_id.clone(),
                vec![
                    ("facing", grid.dir_front()),
                    ("half", "lower"),
                    ("hinge", "left"),
                    ("open", "false"),
                ],
            ),
        );
        set_uv(
            blocks,
            grid,
            du,
            door_base_y + 1,
            actual_dv,
            PlannedBlock::with_props(
                entrance_door_id.clone(),
                vec![
                    ("facing", grid.dir_front()),
                    ("half", "upper"),
                    ("hinge", "left"),
                    ("open", "false"),
                ],
            ),
        );
        set_uv(
            blocks,
            grid,
            du,
            door_base_y + 2,
            actual_dv,
            make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, du, door_base_y + 2, actual_dv), grid.dir_front(), "top"),
        );

        // Wide double entrance for Barn, Castle, and Temple.
        if is_wide_door {
            set_uv(
                blocks,
                grid,
                du + 1,
                door_base_y - 1,
                dv,
                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, du + 1, door_base_y - 1, dv)),
            );
            set_uv(
                blocks,
                grid,
                du + 1,
                door_base_y,
                dv,
                PlannedBlock::with_props(
                    entrance_door_id.clone(),
                    vec![
                        ("facing", grid.dir_front()),
                        ("half", "lower"),
                        ("hinge", "right"),
                        ("open", "false"),
                    ],
                ),
            );
            set_uv(
                blocks,
                grid,
                du + 1,
                door_base_y + 1,
                dv,
                PlannedBlock::with_props(
                    entrance_door_id,
                    vec![
                        ("facing", grid.dir_front()),
                        ("half", "upper"),
                        ("hinge", "right"),
                        ("open", "false"),
                    ],
                ),
            );
            for dy in 0..=1 {
                set_uv(blocks, grid, du + 1, door_base_y + dy, dv - 1, PlannedBlock::simple("minecraft:air"));
                set_uv(blocks, grid, du + 1, door_base_y + dy, dv + 1, PlannedBlock::simple("minecraft:air"));
            }
            if spec.category == BuildCategory::Castle {
                set_uv(blocks, grid, du, door_base_y + 2, dv, PlannedBlock::simple("minecraft:iron_bars"));
                set_uv(blocks, grid, du + 1, door_base_y + 2, dv, PlannedBlock::simple("minecraft:iron_bars"));
            } else {
                set_uv(
                    blocks,
                    grid,
                    du + 1,
                    door_base_y + 2,
                    dv,
                    make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, du + 1, door_base_y + 2, dv), grid.dir_front(), "top"),
                );
            }
        }

        for dy in 0..=1 {
            set_uv(
                blocks,
                grid,
                du,
                door_base_y + dy,
                actual_dv - 1,
                PlannedBlock::simple("minecraft:air"),
            );
            set_uv(blocks, grid, du, door_base_y + dy, dv + 1, PlannedBlock::simple("minecraft:air"));
        }

        let [dlx, dlz] = grid.to_local_xz(du, actual_dv);
        door_pos = Some([dlx, door_base_y, dlz]);

        let step_y = i32::from(spec.foundation_height);
        let door_u1 = if is_wide_door { du + 1 } else { du };
        let use_classical_portico = spec.style == BuildStyle::Classical
            && (b_u1 - b_u0) >= 8
            && grid.in_bounds(du, dv + 2)
            && !is_fp(grid, fp, du, dv + 2)
            && !is_fp(grid, fp, du, dv + 1);
        let porch_depth = if use_classical_portico { 2 } else { 1 };
        let stair_start_v = if (spec.porch || use_classical_portico)
            && grid.in_bounds(du, dv + 1)
            && !is_fp(grid, fp, du, dv + 1)
        {
            for pv_off in 1..=porch_depth {
                let pv = dv + pv_off;
                for pu in (du - 1)..=(door_u1 + 1) {
                    if !grid.in_bounds(pu, pv) || is_fp(grid, fp, pu, pv) {
                        continue;
                    }
                    set_uv(blocks, grid, pu, step_y, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, pu, step_y, pv)));
                    let local_terr = if adapt_terrain {
                        (terrain_rel_at(terrain_offsets, grid, pu, pv)
                            - water_depth_at(water_depths, grid, pu, pv))
                        .clamp(-16, step_y - 1)
                    } else {
                        0
                    };
                    if local_terr < step_y {
                        if spec.on_stilts {
                            if (pu < du || pu > door_u1) && pv_off == porch_depth {
                                for fill_y in local_terr..step_y {
                                    set_uv(blocks, grid, pu, fill_y, pv, make_frame_block_at(pal, "y", seed, pu, fill_y, pv));
                                }
                            }
                        } else {
                            for fill_y in local_terr..step_y {
                                set_uv(
                                    blocks,
                                    grid,
                                    pu,
                                    fill_y,
                                    pv,
                                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, pu, fill_y, pv)),
                                );
                            }
                        }
                    }
                    set_uv(blocks, grid, pu, step_y + 1, pv, PlannedBlock::simple("minecraft:air"));
                    set_uv(blocks, grid, pu, step_y + 2, pv, PlannedBlock::simple("minecraft:air"));
                    let is_outer_post = (pu < du || pu > door_u1) && pv_off == porch_depth;
                    let porch_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, pu, step_y + 2, pv);
                    if is_outer_post {
                        if spec.style == BuildStyle::Classical {
                            set_uv(blocks, grid, pu, step_y + 1, pv, make_pillar_block_at(pal, "y", seed, pu, step_y + 1, pv));
                            set_uv(blocks, grid, pu, step_y + 2, pv, make_pillar_block_at(pal, "y", seed, pu, step_y + 2, pv));
                        } else {
                            set_uv(blocks, grid, pu, step_y + 1, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, pu, step_y + 1, pv)));
                            if spec.garden_lanterns && is_lantern(&porch_light) {
                                set_uv(blocks, grid, pu, step_y + 2, pv, PlannedBlock::simple(porch_light));
                            } else {
                                set_uv(blocks, grid, pu, step_y + 2, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, pu, step_y + 2, pv)));
                            }
                        }
                    } else if (pu < du || pu > door_u1) && spec.style != BuildStyle::Classical {
                        set_uv(blocks, grid, pu, step_y + 1, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, pu, step_y + 1, pv)));
                    }

                    if use_classical_portico {
                        set_uv(blocks, grid, pu, step_y + 3, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_ROOF, seed, pu, step_y + 3, pv)));
                        if (du..=door_u1).contains(&pu) {
                            set_uv(blocks, grid, pu, step_y + 4, pv, make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, pu, step_y + 4, pv), "bottom"));
                        }
                    } else if spec.garden_lanterns && !is_lantern(&pal.light) && (du..=door_u1).contains(&pu) {
                        set_uv(blocks, grid, pu, step_y + 3, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_ROOF, seed, pu, step_y + 3, pv)));
                    } else {
                        set_uv(blocks, grid, pu, step_y + 3, pv, make_slab(&pal.pick_slab(MaterialPalette::SLOT_CEILING, seed, pu, step_y + 3, pv), "top"));
                    }
                }
            }
            dv + porch_depth + 1
        } else {
            dv + 1
        };

        // Adaptive stair cascade (or waterfront boardwalk dock with mooring bollards in stilt/water mode).
        let front_is_water = water_depth_at(water_depths, grid, du, stair_start_v) > 0;
        if spec.on_stilts && (front_is_water || water_depth_at(water_depths, grid, du, dv) > 0) {
            let dock_y = step_y;
            let dock_end_v = (stair_start_v + 3).min(grid.d - 1);
            for pv in stair_start_v..=dock_end_v {
                for pu in (du - 1)..=(door_u1 + 1) {
                    if !grid.in_bounds(pu, pv) || is_fp(grid, fp, pu, pv) {
                        continue;
                    }
                    set_uv(blocks, grid, pu, dock_y, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, pu, dock_y, pv)));
                    set_uv(blocks, grid, pu, dock_y + 1, pv, PlannedBlock::simple("minecraft:air"));
                    set_uv(blocks, grid, pu, dock_y + 2, pv, PlannedBlock::simple("minecraft:air"));
                    if pu == du - 1 || pu == door_u1 + 1 {
                        if pv == dock_end_v {
                            let wd = water_depth_at(water_depths, grid, pu, pv);
                            let bed = terrain_rel_at(terrain_offsets, grid, pu, pv) - wd;
                            for py in (bed - 1).clamp(-14, dock_y - 1)..=dock_y {
                                set_uv(blocks, grid, pu, py, pv, make_frame_block_at(pal, "y", seed, pu, py, pv));
                            }
                            set_uv(blocks, grid, pu, dock_y + 1, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, pu, dock_y + 1, pv)));
                            let dock_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, pu, dock_y + 2, pv);
                            if is_lantern(&dock_light) {
                                set_uv(blocks, grid, pu, dock_y + 2, pv, PlannedBlock::simple(dock_light));
                            }
                        } else if pv < dock_end_v {
                            set_uv(blocks, grid, pu, dock_y + 1, pv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, pu, dock_y + 1, pv)));
                        }
                    }
                }
            }
        } else {
            let initial_ground = if adapt_terrain && stair_start_v < grid.d {
                terrain_rel_at(terrain_offsets, grid, du, stair_start_v).clamp(-16, 12)
            } else {
                0
            };
            if initial_ground > step_y {
                // Hillside above doorway floor: carve ascending terrace stairs up onto natural ground.
                let mut cy = step_y + 1;
                let mut sv = stair_start_v;
                while sv < grid.d && !is_fp(grid, fp, du, sv) {
                    let ground_rel = if adapt_terrain {
                        terrain_rel_at(terrain_offsets, grid, du, sv).clamp(-16, 12)
                    } else {
                        0
                    };
                    if cy > ground_rel.min(step_y + 4) {
                        break;
                    }
                    for step_u in du..=door_u1 {
                        if !grid.in_bounds(step_u, sv) || is_fp(grid, fp, step_u, sv) {
                            continue;
                        }
                        set_uv(
                            blocks,
                            grid,
                            step_u,
                            cy - 1,
                            sv,
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, step_u, cy - 1, sv)),
                        );
                        set_uv(
                            blocks,
                            grid,
                            step_u,
                            cy,
                            sv,
                            make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, step_u, cy, sv), grid.dir_front(), "bottom"),
                        );
                        for ay in (cy + 1)..=(cy + 3) {
                            set_uv(blocks, grid, step_u, ay, sv, PlannedBlock::simple("minecraft:air"));
                        }
                    }
                    cy += 1;
                    sv += 1;
                }
            } else {
                let mut sy = if spec.porch && step_y - initial_ground >= 2 {
                    step_y - 1
                } else {
                    step_y
                };
                let mut sv = stair_start_v;
                let mut last_sv = (stair_start_v - 1).min(grid.d - 1);
                let mut last_sy = step_y;
                while sv < grid.d && !is_fp(grid, fp, du, sv) {
                    let ground_rel = if adapt_terrain {
                        terrain_rel_at(terrain_offsets, grid, du, sv).clamp(-16, 12)
                    } else {
                        0
                    };
                    if sy <= ground_rel {
                        // Flat stone threshold apron flushing stairs smoothly onto ground.
                        for step_u in du..=door_u1 {
                            if !grid.in_bounds(step_u, sv) || is_fp(grid, fp, step_u, sv) {
                                continue;
                            }
                            set_uv(
                                blocks,
                                grid,
                                step_u,
                                ground_rel,
                                sv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, step_u, ground_rel, sv)),
                            );
                            for ay in (ground_rel + 1)..=(ground_rel + 3) {
                                set_uv(blocks, grid, step_u, ay, sv, PlannedBlock::simple("minecraft:air"));
                            }
                        }
                        last_sy = ground_rel;
                        last_sv = sv;
                        break;
                    }
                    for step_u in du..=door_u1 {
                        if !grid.in_bounds(step_u, sv) || is_fp(grid, fp, step_u, sv) {
                            continue;
                        }
                        set_uv(
                            blocks,
                            grid,
                            step_u,
                            sy,
                            sv,
                            make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, step_u, sy, sv), grid.dir_back(), "bottom"),
                        );
                        set_uv(blocks, grid, step_u, sy + 1, sv, PlannedBlock::simple("minecraft:air"));
                        set_uv(blocks, grid, step_u, sy + 2, sv, PlannedBlock::simple("minecraft:air"));
                        set_uv(blocks, grid, step_u, sy + 3, sv, PlannedBlock::simple("minecraft:air"));
                        if sy > ground_rel {
                            if spec.on_stilts {
                                if sy - 1 > ground_rel && (sv - stair_start_v) % 2 == 0 {
                                    for fill_y in (ground_rel.max(-16))..sy {
                                        set_uv(blocks, grid, step_u, fill_y, sv, make_frame_block_at(pal, "y", seed, step_u, fill_y, sv));
                                    }
                                }
                            } else {
                                for fill_y in (ground_rel.max(-16))..sy {
                                    set_uv(
                                        blocks,
                                        grid,
                                        step_u,
                                        fill_y,
                                        sv,
                                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, step_u, fill_y, sv)),
                                    );
                                }
                            }
                        }
                    }
                    last_sy = sy;
                    last_sv = sv;
                    sy -= 1;
                    sv += 1;
                }
                // Lateral switchback steps along `grid.d - 1` if plot border truncated straight descent early.
                let edge_ground = if adapt_terrain && last_sv < grid.d {
                    terrain_rel_at(terrain_offsets, grid, du, last_sv).clamp(-16, 12)
                } else {
                    initial_ground
                };
                if last_sy > edge_ground + 1 && !spec.on_stilts {
                    let lat_dir = if du + 1 < grid.w / 2 { 1 } else { -1 };
                    let mut lat_u = du + lat_dir;
                    let mut lat_y = last_sy - 1;
                    let lat_v = last_sv.clamp(0, grid.d - 1);
                    while lat_y > edge_ground && grid.in_bounds(lat_u, lat_v) && !is_fp(grid, fp, lat_u, lat_v) {
                        let g_at = if adapt_terrain {
                            terrain_rel_at(terrain_offsets, grid, lat_u, lat_v).clamp(-16, 12)
                        } else {
                            0
                        };
                        if lat_y <= g_at {
                            break;
                        }
                        for fy in g_at.max(-16)..lat_y {
                            set_uv(blocks, grid, lat_u, fy, lat_v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, lat_u, fy, lat_v)));
                        }
                        let face = grid.uv_to_mc_dir(-lat_dir, 0);
                        set_uv(
                            blocks,
                            grid,
                            lat_u,
                            lat_y,
                            lat_v,
                            make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, lat_u, lat_y, lat_v), face, "bottom"),
                        );
                        for ay in (lat_y + 1)..=(lat_y + 3) {
                            set_uv(blocks, grid, lat_u, ay, lat_v, PlannedBlock::simple("minecraft:air"));
                        }
                        lat_u += lat_dir;
                        lat_y -= 1;
                    }
                }
            }
        }
    }

    (best_door, door_pos)
}

/// Builds varied windows, arches, shutters, planter flower boxes, and bracketed 2nd-floor balcony.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_windows_and_balcony(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    upper_fp: Option<&[bool]>,
    best_door: Option<(i32, i32)>,
    stairwell_uv: &[(i32, i32)],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    noise: NoiseField,
    rng: &mut SplitMix64,
) -> Vec<(i32, i32)> {
    let mut upper_door_uv = Vec::new();
    let win_rhythm = rng.range_i32(0, 2);
    if spec.window_density > 0.01 && spec.category != BuildCategory::Pavilion {
        for f in 0..i32::from(spec.floors) {
            let cur_fp = if f >= 1 {
                upper_fp.unwrap_or(fp)
            } else {
                fp
            };
            let floor_y = i32::from(spec.foundation_height) + f * i32::from(spec.floor_height);
            let win_y0 = floor_y + 2;
            let win_y1 = if (spec.wide_windows || win_rhythm == 2 || spec.style == BuildStyle::Gothic)
                && spec.floor_height >= 4
            {
                floor_y + 3
            } else {
                floor_y + 2
            };

            for v in 0..grid.d {
                for u in 0..grid.w {
                    if !cur_fp[grid.idx(u, v)] {
                        continue;
                    }
                    let n_out_n = !is_fp(grid, cur_fp, u, v - 1);
                    let n_out_s = !is_fp(grid, cur_fp, u, v + 1);
                    let n_out_w = !is_fp(grid, cur_fp, u - 1, v);
                    let n_out_e = !is_fp(grid, cur_fp, u + 1, v);
                    let out_count = [n_out_n, n_out_s, n_out_w, n_out_e]
                        .into_iter()
                        .filter(|&x| x)
                        .count();
                    if out_count != 1 {
                        continue;
                    }
                    if let Some((du, dv)) = best_door {
                        let door_u_max = if matches!(
                            spec.category,
                            BuildCategory::Barn | BuildCategory::Castle | BuildCategory::Temple
                        ) {
                            du + 1
                        } else {
                            du
                        };
                        if u >= du - 1 && u <= door_u_max + 1 && (v - dv).abs() <= 2 {
                            continue;
                        }
                    }
                    // Keep perimeter walls directly supporting interior ladders or stairwell shafts solid.
                    if stairwell_uv
                        .iter()
                        .any(|&(su, sv)| (su - u).abs() + (sv - v).abs() <= 1)
                    {
                        continue;
                    }
                    let along = if n_out_n || n_out_s { u } else { v };
                    let neighbor_a = if n_out_n || n_out_s {
                        is_fp(grid, cur_fp, u - 1, v) && is_fp(grid, cur_fp, u + 1, v)
                    } else {
                        is_fp(grid, cur_fp, u, v - 1) && is_fp(grid, cur_fp, u, v + 1)
                    };
                    if !neighbor_a {
                        continue;
                    }

                    let (tan_u, tan_v) = if n_out_n || n_out_s { (1, 0) } else { (0, 1) };
                    let (odu, odv) = if n_out_n {
                        (0, -1)
                    } else if n_out_s {
                        (0, 1)
                    } else if n_out_w {
                        (-1, 0)
                    } else {
                        (1, 0)
                    };
                    let ou = u + odu;
                    let ov = v + odv;
                    let max_wy = (floor_y + i32::from(spec.floor_height) - 2).max(win_y0);
                    let clamped_y1 = win_y1.min(max_wy);
                    let window_blocked_outside = grid.in_bounds(ou, ov)
                        && (win_y0..=clamped_y1)
                            .any(|wy| is_solid_or_occupied(blocks, grid, ou, wy, ov));
                    let pier_or_special_wall = ((floor_y + 1)..=(clamped_y1 + 1)).any(|wy| {
                        let self_special = get_uv(blocks, grid, u, wy, v).is_none_or(|b| {
                            let bid = b.block_id.as_str();
                            bid.ends_with("_door")
                                || pal.slot_contains(MaterialPalette::SLOT_DOOR, bid)
                                || (wy >= win_y0
                                    && wy <= clamped_y1
                                    && (bid == "minecraft:air"
                                        || pal.slot_contains(MaterialPalette::SLOT_FRAME, bid)
                                        || pal.slot_contains(MaterialPalette::SLOT_CHIMNEY, bid)))
                        });
                        let adj_door = [
                            (u - tan_u, v - tan_v),
                            (u + tan_u, v + tan_v),
                            (u + odu, v + odv),
                            (u - odu, v - odv),
                        ]
                        .into_iter()
                        .any(|(au, av)| {
                            get_uv(blocks, grid, au, wy, av).is_some_and(|b| {
                                b.block_id.ends_with("_door")
                                    || pal.slot_contains(MaterialPalette::SLOT_DOOR, &b.block_id)
                            })
                        });
                        self_special || adj_door
                    });
                    if window_blocked_outside || pier_or_special_wall {
                        continue;
                    }

                    // Architectural facade clearance: keep corners & wing joints clean by avoiding
                    // windows immediately touching an adjacent wall corner or obstructed bay.
                    let adj_straight_wall = is_fp(grid, cur_fp, u - tan_u, v - tan_v)
                        && !is_fp(grid, cur_fp, u - tan_u + odu, v - tan_v + odv)
                        && is_fp(grid, cur_fp, u + tan_u, v + tan_v)
                        && !is_fp(grid, cur_fp, u + tan_u + odu, v + tan_v + odv)
                        && (win_y0..=clamped_y1).all(|wy| {
                            !is_solid_or_occupied(blocks, grid, ou - tan_u, wy, ov - tan_v)
                                && !is_solid_or_occupied(blocks, grid, ou + tan_u, wy, ov + tan_v)
                        });

                    let wn = noise.fbm_2d(u as f64 * 0.48 + f as f64 * 7.3, v as f64 * 0.48, 2);
                    let period = match win_rhythm {
                        1 => (along % 4 == 1) || (along % 4 == 2),
                        2 => along % 3 != 0,
                        _ => along % 2 == 0,
                    };
                    if !period || !adj_straight_wall || wn < (1.0 - f64::from(spec.window_density)) * 0.72 {
                        // Replace clean blind wall bays (with empty adjacent spans) with timber shelf louvers.
                        if spec.exterior_depth
                            && adj_straight_wall
                            && matches!(
                                spec.style,
                                BuildStyle::Japanese | BuildStyle::Medieval | BuildStyle::Cottage
                            )
                            && (u + v + f) % 4 == 0
                            && grid.in_bounds(ou, ov)
                            && !is_fp(grid, cur_fp, ou, ov)
                            && !(f == 0 && is_fp(grid, fp, ou, ov))
                            && !is_solid_or_occupied(blocks, grid, ou, win_y0, ov)
                            && !is_solid_or_occupied(blocks, grid, ou, win_y0 + 1, ov)
                            && get_uv(blocks, grid, u - tan_u, win_y0, v - tan_v)
                                .is_some_and(|b| !pal.slot_contains(MaterialPalette::SLOT_WINDOW, &b.block_id) && !b.block_id.contains("glass"))
                            && get_uv(blocks, grid, u + tan_u, win_y0, v + tan_v)
                                .is_some_and(|b| !pal.slot_contains(MaterialPalette::SLOT_WINDOW, &b.block_id) && !b.block_id.contains("glass"))
                        {
                            let out_dir = grid.uv_to_mc_dir(odu, odv);
                            let shelf_id = if spec.style == BuildStyle::Japanese || spec.style == BuildStyle::Medieval {
                                "minecraft:spruce_shelf"
                            } else {
                                "minecraft:oak_shelf"
                            };
                            set_uv(
                                blocks,
                                grid,
                                ou,
                                win_y0,
                                ov,
                                PlannedBlock::with_props(
                                    shelf_id,
                                    vec![
                                        ("facing", out_dir),
                                        ("powered", "false"),
                                        ("side_chain", "unconnected"),
                                        ("waterlogged", "false"),
                                    ],
                                ),
                            );
                            if spec.flower_boxes && (u + f) % 2 == 0 {
                                set_uv(
                                    blocks,
                                    grid,
                                    ou,
                                    win_y0 + 1,
                                    ov,
                                    PlannedBlock::simple(style_pot(spec.style)),
                                );
                            }
                        }
                        continue;
                    }

                    let max_wy = (floor_y + i32::from(spec.floor_height) - 2).max(win_y0);
                    let clamped_y1 = win_y1.min(max_wy);
                    let is_kumiko_lattice = matches!(
                        spec.style,
                        BuildStyle::Japanese | BuildStyle::Medieval | BuildStyle::Cottage
                    ) && clamped_y1 > win_y0
                        && (along + f) % 4 == 1;
                    let win_pane_id = pal.pick(MaterialPalette::SLOT_WINDOW, seed, u, win_y0, v);
                    for wy in win_y0..=clamped_y1 {
                        let wblk = if spec.style == BuildStyle::Gothic && wy == clamped_y1 {
                            PlannedBlock::simple("minecraft:iron_bars")
                        } else if is_kumiko_lattice && wy == win_y0 {
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, wy, v))
                        } else {
                            PlannedBlock::simple(win_pane_id.clone())
                        };
                        set_uv(blocks, grid, u, wy, v, wblk);
                    }

                    if !grid.in_bounds(ou, ov)
                        || is_fp(grid, cur_fp, ou, ov)
                        || (f == 0 && is_fp(grid, fp, ou, ov))
                    {
                        continue;
                    }
                    let out_dir = grid.uv_to_mc_dir(odu, odv);
                    let in_dir = grid.uv_to_mc_dir(-odu, -odv);
                    let td_id = pal.pick(MaterialPalette::SLOT_TRAPDOOR, seed, ou, win_y0, ov);

                    let wall_base_solid = get_uv(blocks, grid, u, win_y0 - 1, v).is_some_and(|b| {
                        let bid = b.block_id.as_str();
                        bid != "minecraft:air" && !bid.contains("glass") && !bid.ends_with("_door")
                    });
                    if spec.flower_boxes
                        && !matches!(spec.style, BuildStyle::Gothic | BuildStyle::Modern | BuildStyle::Classical)
                        && td_id != "minecraft:iron_trapdoor"
                        && wall_base_solid
                        && !is_solid_or_occupied(blocks, grid, ou, win_y0 - 1, ov)
                        && !is_solid_or_occupied(blocks, grid, ou, win_y0, ov)
                    {
                        if ((along / 2) + f) % 2 == 0 {
                            set_uv(
                                blocks,
                                grid,
                                ou,
                                win_y0 - 1,
                                ov,
                                make_trapdoor(&td_id, out_dir, "top", false),
                            );
                            let pot_blk = if spec.style == BuildStyle::Japanese && (u + f) % 2 == 0 {
                                "minecraft:potted_bamboo"
                            } else if noise.cell_hash(u + 3, f, v) > 0.55 {
                                "minecraft:potted_flowering_azalea_bush"
                            } else {
                                style_pot(spec.style)
                            };
                            set_uv(blocks, grid, ou, win_y0, ov, PlannedBlock::simple(pot_blk));
                        } else {
                            set_uv(
                                blocks,
                                grid,
                                ou,
                                win_y0 - 1,
                                ov,
                                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, ou, win_y0 - 1, ov), in_dir, "top"),
                            );
                        }
                    } else if spec.exterior_depth
                        && wall_base_solid
                        && !matches!(spec.style, BuildStyle::Modern)
                        && !is_solid_or_occupied(blocks, grid, ou, win_y0 - 1, ov)
                    {
                        let sill_blk = if matches!(spec.style, BuildStyle::Gothic | BuildStyle::Classical)
                            || td_id == "minecraft:iron_trapdoor"
                        {
                            make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, ou, win_y0 - 1, ov), in_dir, "top")
                        } else {
                            make_trapdoor(&td_id, out_dir, "top", false)
                        };
                        set_uv(blocks, grid, ou, win_y0 - 1, ov, sill_blk);
                    }

                    if spec.exterior_depth && !is_solid_or_occupied(blocks, grid, ou, clamped_y1 + 1, ov) {
                        if matches!(spec.style, BuildStyle::Gothic | BuildStyle::Classical) {
                            set_uv(
                                blocks,
                                grid,
                                ou,
                                clamped_y1 + 1,
                                ov,
                                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, ou, clamped_y1 + 1, ov), in_dir, "top"),
                            );
                        } else if spec.style == BuildStyle::Japanese {
                            set_uv(
                                blocks,
                                grid,
                                ou,
                                clamped_y1 + 1,
                                ov,
                                make_slab(&pal.pick_slab(MaterialPalette::SLOT_FLOOR, seed, ou, clamped_y1 + 1, ov), "top"),
                            );
                        } else if spec.shutters
                            && td_id != "minecraft:iron_trapdoor"
                            && !matches!(spec.style, BuildStyle::Modern)
                        {
                            for side in [-1, 1] {
                                let su = u + tan_u * side;
                                let sv = v + tan_v * side;
                                let sou = ou + tan_u * side;
                                let sov = ov + tan_v * side;
                                let side_solid_wall = is_fp(grid, cur_fp, su, sv)
                                    && !is_fp(grid, cur_fp, sou, sov)
                                    && !(f == 0 && is_fp(grid, fp, sou, sov))
                                    && get_uv(blocks, grid, su, win_y0, sv).is_some_and(|b| {
                                        let bid = b.block_id.as_str();
                                        bid != "minecraft:air"
                                            && !bid.contains("glass")
                                            && !bid.ends_with("_door")
                                            && bid != "minecraft:iron_bars"
                                    });
                                if side_solid_wall
                                    && !is_solid_or_occupied(blocks, grid, sou, win_y0, sov)
                                {
                                    set_uv(
                                        blocks,
                                        grid,
                                        sou,
                                        win_y0,
                                        sov,
                                        make_trapdoor(&pal.pick(MaterialPalette::SLOT_TRAPDOOR, seed, sou, win_y0, sov), out_dir, "top", true),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Supported 2nd-floor Balcony with side rail returns, planters & under-brackets!
    if spec.balcony
        && spec.floors >= 2
        && let Some((du, dv)) = best_door
    {
        let upper_mask = upper_fp.unwrap_or(fp);
        if is_fp(grid, upper_mask, du, dv) {
            // Advance `wall_v` outward when `overhang_jetty` projects Floor 2 past ground `dv`.
            let mut wall_v = dv;
            while grid.in_bounds(du, wall_v + 1) && is_fp(grid, upper_mask, du, wall_v + 1) {
                wall_v += 1;
            }
            let balc_y = i32::from(spec.foundation_height) + i32::from(spec.floor_height);
            let bv = wall_v + 1;
            let bv2 = wall_v + 2;
            let can_extend_deep = grid.in_bounds(du, bv2)
                && !is_fp(grid, fp, du, bv2)
                && !is_fp(grid, upper_mask, du, bv2);
            let has_balc_floor = grid.in_bounds(du, bv)
                && !is_fp(grid, fp, du, bv)
                && !is_fp(grid, upper_mask, du, bv);
            if has_balc_floor
                && is_fp(grid, upper_mask, du, wall_v - 1)
                && !stairwell_uv.contains(&(du, wall_v))
                && !stairwell_uv.contains(&(du, wall_v - 1))
            {
                let clear_ground_headroom =
                    balc_y - 1 > i32::from(spec.foundation_height) + 2;
                for bu in (du - 2)..=(du + 2) {
                    if grid.in_bounds(bu, bv)
                        && !is_fp(grid, fp, bu, bv)
                        && !is_fp(grid, upper_mask, bu, bv)
                    {
                        set_uv(
                            blocks,
                            grid,
                            bu,
                            balc_y,
                            bv,
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, bu, balc_y, bv)),
                        );
                        if clear_ground_headroom {
                            set_uv(
                                blocks,
                                grid,
                                bu,
                                balc_y - 1,
                                bv,
                                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, bu, balc_y - 1, bv), grid.dir_back(), "top"),
                            );
                        }
                        let is_side_edge = bu == du - 2 || bu == du + 2;
                        let need_front_rail = !can_extend_deep && bu != du;
                        if is_side_edge || need_front_rail {
                            set_uv(
                                blocks,
                                grid,
                                bu,
                                balc_y + 1,
                                bv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, bu, balc_y + 1, bv)),
                            );
                        } else {
                            set_uv(blocks, grid, bu, balc_y + 1, bv, PlannedBlock::simple("minecraft:air"));
                        }
                        set_uv(blocks, grid, bu, balc_y + 2, bv, PlannedBlock::simple("minecraft:air"));
                        if is_side_edge
                            && !is_solid_or_occupied(blocks, grid, bu, balc_y + 2, bv)
                        {
                            let balc_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, bu, balc_y + 2, bv);
                            let top_pot = if bu < du {
                                "minecraft:potted_flowering_azalea_bush".to_owned()
                            } else if is_lantern(&balc_light) {
                                balc_light
                            } else {
                                style_pot(spec.style).to_owned()
                            };
                            set_uv(blocks, grid, bu, balc_y + 2, bv, PlannedBlock::simple(top_pot));
                        }
                    }
                    if can_extend_deep
                        && (bu - du).abs() <= 1
                        && grid.in_bounds(bu, bv2)
                        && !is_fp(grid, fp, bu, bv2)
                        && !is_fp(grid, upper_mask, bu, bv2)
                    {
                        set_uv(
                            blocks,
                            grid,
                            bu,
                            balc_y,
                            bv2,
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, bu, balc_y, bv2)),
                        );
                        set_uv(
                            blocks,
                            grid,
                            bu,
                            balc_y + 1,
                            bv2,
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, bu, balc_y + 1, bv2)),
                        );
                        set_uv(blocks, grid, bu, balc_y + 2, bv2, PlannedBlock::simple("minecraft:air"));
                    }
                }
                if !can_extend_deep {
                    set_uv(
                        blocks,
                        grid,
                        du,
                        balc_y + 1,
                        bv,
                        PlannedBlock::with_props(
                            pal.pick(MaterialPalette::SLOT_FENCE_GATE, seed, du, balc_y + 1, bv),
                            vec![("facing", grid.dir_front()), ("open", "false")],
                        ),
                    );
                }
                // Place complete 2-high balcony door at `(du, balc_y + 1..=2, wall_v)` with interior & exterior clearance.
                let balc_door_id = pal.pick(MaterialPalette::SLOT_DOOR, seed, du, balc_y + 1, wall_v);
                set_uv(
                    blocks,
                    grid,
                    du,
                    balc_y,
                    wall_v,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR_UPPER, seed, du, balc_y, wall_v)),
                );
                set_uv(
                    blocks,
                    grid,
                    du,
                    balc_y,
                    wall_v - 1,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR_UPPER, seed, du, balc_y, wall_v - 1)),
                );
                for dy in 1..=2 {
                    set_uv(blocks, grid, du, balc_y + dy, wall_v - 1, PlannedBlock::simple("minecraft:air"));
                    set_uv(blocks, grid, du, balc_y + dy, bv, PlannedBlock::simple("minecraft:air"));
                }
                set_uv(
                    blocks,
                    grid,
                    du,
                    balc_y + 1,
                    wall_v,
                    PlannedBlock::with_props(
                        balc_door_id.clone(),
                        vec![
                            ("facing", grid.dir_front()),
                            ("half", "lower"),
                            ("hinge", "left"),
                            ("open", "false"),
                        ],
                    ),
                );
                set_uv(
                    blocks,
                    grid,
                    du,
                    balc_y + 2,
                    wall_v,
                    PlannedBlock::with_props(
                        balc_door_id,
                        vec![
                            ("facing", grid.dir_front()),
                            ("half", "upper"),
                            ("hinge", "left"),
                            ("open", "false"),
                        ],
                    ),
                );
                if balc_y + 3 < i32::from(spec.floor_height) * i32::from(spec.floors) + i32::from(spec.foundation_height) {
                    set_uv(
                        blocks,
                        grid,
                        du,
                        balc_y + 3,
                        wall_v,
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL_UPPER, seed, du, balc_y + 3, wall_v)),
                    );
                }
                upper_door_uv.push((du, wall_v));
                upper_door_uv.push((du, wall_v - 1));
                upper_door_uv.push((du, bv));
            }
        }
    }
    upper_door_uv
}

/// Finds a clear `rw x rd` courtyard rectangle `(left_u, top_v)` outside walls, occupied props, and the front walkway.
fn find_clear_rect(
    blocks: &BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    best_door: Option<(i32, i32)>,
    b_v1: i32,
    rw: i32,
    rd: i32,
) -> Option<(i32, i32)> {
    let mut best: Option<(i32, i32, i32)> = None;
    for v0 in 1..=(grid.d - rd - 1) {
        for u0 in 1..=(grid.w - rw - 1) {
            if let Some((du, dv)) = best_door
                && ((u0..=(u0 + rw - 1)).any(|u| (u - du).abs() <= 2))
                && (v0 + rd - 1) >= dv
            {
                continue;
            }
            let ok = (0..rd).all(|dv| {
                (0..rw).all(|du| {
                    !is_fp(grid, fp, u0 + du, v0 + dv)
                        && !is_solid_or_occupied(blocks, grid, u0 + du, 0, v0 + dv)
                        && !is_solid_or_occupied(blocks, grid, u0 + du, 1, v0 + dv)
                        && !is_solid_or_occupied(blocks, grid, u0 + du, 2, v0 + dv)
                })
            });
            if ok {
                let center_u = u0 + rw / 2;
                let edge_bias = if u0 == 1 || u0 + rw >= grid.w - 1 || v0 == 1 { 2 } else { 0 };
                let score = if v0 > b_v1 { 0 } else { 10 } + edge_bias + (center_u - grid.w / 2).abs();
                if best.is_none_or(|(_, _, bs)| score < bs) {
                    best = Some((u0, v0, score));
                }
            }
        }
    }
    best.map(|(u, v, _)| (u, v))
}

/// Finds a clear 3x3 courtyard pad center outside walls and front door walkway.
fn find_clear_3x3(
    blocks: &BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    best_door: Option<(i32, i32)>,
    b_v1: i32,
) -> Option<(i32, i32)> {
    find_clear_rect(blocks, grid, fp, best_door, b_v1, 3, 3).map(|(u, v)| (u + 1, v + 1))
}

/// Finds a clear `3x2` horizontal strip `(left_u..=left_u+2, v0..=v0+1)` outside walls and door path.
fn find_clear_3x2(
    blocks: &BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    best_door: Option<(i32, i32)>,
    b_v1: i32,
) -> Option<(i32, i32)> {
    find_clear_rect(blocks, grid, fp, best_door, b_v1, 3, 2)
}

/// Builds terrain-adaptive front pathway, Torii/courtyard gates, flanking lantern posts, roofed well, wheat farmland, pergola, and bushes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_courtyard_and_landscaping(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    noise: NoiseField,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
) {
    if spec.on_stilts {
        return;
    }
    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    let base_y = i32::from(spec.foundation_height);
    let terr_at_uv = |u: i32, v: i32| -> i32 {
        if adapt_terrain {
            terrain_rel_at(terrain_offsets, grid, u, v).clamp(-10, 10)
        } else {
            0
        }
    };

    if let Some((du, dv)) = best_door {
        let mut prev_py = 0i32;
        for pv in (dv + 2)..grid.d {
            let sway = if pv >= dv + 4 && grid.w >= 13 && spec.style != BuildStyle::Modern {
                match (pv + du) % 4 {
                    1 => 1,
                    3 => -1,
                    _ => 0,
                }
            } else {
                0
            };
            let pu = (du + sway).clamp(1, grid.w - 2);
            if !is_fp(grid, fp, pu, pv) && !is_solid_or_occupied(blocks, grid, pu, 1, pv) {
                let raw_t = terr_at_uv(pu, pv);
                let wd = if adapt_terrain {
                    water_depth_at(water_depths, grid, pu, pv)
                } else {
                    0
                };
                let target_py = if wd > 0 { prev_py.max(1) } else { raw_t };
                let py = if target_py > prev_py {
                    prev_py + 1
                } else if target_py < prev_py {
                    prev_py - 1
                } else {
                    target_py
                };
                prev_py = py;
                if wd > 0 {
                    // Mini slab/plank footbridge over courtyard puddles/stream.
                    set_uv(
                        blocks,
                        grid,
                        pu,
                        py,
                        pv,
                        make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, pu, py, pv), "bottom"),
                    );
                    if (pv + pu) % 2 == 0 {
                        let lo = (raw_t - wd).clamp(-12, py - 1);
                        for fy in lo..py {
                            set_uv(
                                blocks,
                                grid,
                                pu,
                                fy,
                                pv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_PILLAR, seed, pu, fy, pv)),
                            );
                        }
                    }
                } else {
                    if py > raw_t {
                        for fy in raw_t.max(-10)..py {
                            set_uv(
                                blocks,
                                grid,
                                pu,
                                fy,
                                pv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, pu, fy, pv)),
                            );
                        }
                    }
                    let p_blk = if spec.style != BuildStyle::Modern && spec.style != BuildStyle::Desert {
                        match (pv - dv).abs() % 3 {
                            0 => pal.pick(MaterialPalette::SLOT_PAVING, seed, pu, py, pv),
                            1 => pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, pu, py, pv),
                            _ => "minecraft:dirt_path".to_owned(),
                        }
                    } else {
                        pal.pick(MaterialPalette::SLOT_PAVING, seed, pu, py, pv)
                    };
                    set_uv(blocks, grid, pu, py, pv, PlannedBlock::simple(p_blk));
                }
                for cy in (py + 1)..=(raw_t.max(py) + 3) {
                    if !is_solid_or_occupied(blocks, grid, pu, cy, pv) {
                        set_uv(blocks, grid, pu, cy, pv, PlannedBlock::simple("minecraft:air"));
                    }
                }
            }
        }
        if spec.garden_lanterns {
            for side in [-1, 1] {
                let lu = du + side * 3;
                let lv = (dv + 2).min(grid.d - 1);
                let ly = terr_at_uv(lu, lv);
                if grid.in_bounds(lu, lv)
                    && !is_fp(grid, fp, lu, lv)
                    && water_depth_at(water_depths, grid, lu, lv) == 0
                    && !is_solid_or_occupied(blocks, grid, lu, ly + 1, lv)
                    && !is_solid_or_occupied(blocks, grid, lu, ly + 2, lv)
                    && !is_solid_or_occupied(blocks, grid, lu, ly + 3, lv)
                {
                    let light_id = pal.pick(MaterialPalette::SLOT_LIGHT, seed, lu, ly + 3, lv);
                    anchor_yard_foundation(blocks, grid, lu, lv, ly, ly, pal, seed, adapt_terrain);
                    set_uv(blocks, grid, lu, ly + 1, lv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, lu, ly + 1, lv)));
                    set_uv(
                        blocks,
                        grid,
                        lu,
                        ly + 2,
                        lv,
                        PlannedBlock::simple(if is_lantern(&light_id) {
                            pal.pick(MaterialPalette::SLOT_FENCE, seed, lu, ly + 2, lv)
                        } else {
                            pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, lu, ly + 2, lv)
                        }),
                    );
                    set_uv(blocks, grid, lu, ly + 3, lv, PlannedBlock::simple(light_id));
                }
            }
        }

        // Japanese Crimson Torii gate framing the front walkway when yard space allows.
        let tv = (dv + 3).min(grid.d - 2);
        let ty_l = terr_at_uv(du - 1, tv);
        let ty_r = terr_at_uv(du + 1, tv);
        let ty_torii = ty_l.max(ty_r);
        if spec.style == BuildStyle::Japanese
            && tv >= dv + 2
            && du >= 2
            && du + 2 < grid.w
            && (ty_l - ty_r).abs() <= 2
            && water_depth_at(water_depths, grid, du - 1, tv) == 0
            && water_depth_at(water_depths, grid, du + 1, tv) == 0
            && (-1..=1).all(|off| {
                !is_fp(grid, fp, du + off, tv)
                    && (1..=4).all(|dy| !is_solid_or_occupied(blocks, grid, du + off, ty_torii + dy, tv))
            })
        {
            for (side, p_ty) in [(-1, ty_l), (1, ty_r)] {
                anchor_yard_foundation(blocks, grid, du + side, tv, p_ty, ty_torii, pal, seed, adapt_terrain);
                set_uv(
                    blocks,
                    grid,
                    du + side,
                    ty_torii + 1,
                    tv,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, du + side, ty_torii + 1, tv)),
                );
                for dy in 2..=3 {
                    set_uv(
                        blocks,
                        grid,
                        du + side,
                        ty_torii + dy,
                        tv,
                        PlannedBlock::simple("minecraft:crimson_planks"),
                    );
                }
            }
            set_uv(
                blocks,
                grid,
                du,
                ty_torii + 3,
                tv,
                PlannedBlock::simple("minecraft:crimson_planks"),
            );
            for off in -2..=2 {
                if grid.in_bounds(du + off, tv)
                    && !is_solid_or_occupied(blocks, grid, du + off, ty_torii + 4, tv)
                {
                    let lintel = if off.abs() == 2 {
                        make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, du + off, ty_torii + 4, tv), "bottom")
                    } else {
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_ROOF, seed, du + off, ty_torii + 4, tv))
                    };
                    set_uv(blocks, grid, du + off, ty_torii + 4, tv, lintel);
                }
            }
        }
    }

    // Perimeter courtyard fence with matching front gate (or trimmed hedges / stone piers on Modern & Classical).
    if b_u0 >= 2
        && b_u1 <= grid.w - 3
        && b_v0 >= 2
        && b_v1 <= grid.d - 3
        && grid.w >= 19
        && grid.d >= 17
        && !matches!(spec.category, BuildCategory::Bridge)
    {
        if matches!(spec.style, BuildStyle::Modern | BuildStyle::Classical) {
            for &(hu, hv) in &[
                (1, grid.d - 2),
                (2, grid.d - 2),
                (grid.w - 3, grid.d - 2),
                (grid.w - 2, grid.d - 2),
                (1, 1),
                (grid.w - 2, 1),
            ] {
                let hy = terr_at_uv(hu, hv);
                if !is_fp(grid, fp, hu, hv)
                    && water_depth_at(water_depths, grid, hu, hv) == 0
                    && best_door.is_none_or(|(du, dv)| (hu - du).abs() > 2 || hv < dv)
                    && !is_solid_or_occupied(blocks, grid, hu, hy + 1, hv)
                {
                    anchor_yard_foundation(blocks, grid, hu, hv, hy, hy, pal, seed, adapt_terrain);
                    let hedge = if (hu == 1 || hu == grid.w - 2) && spec.style == BuildStyle::Classical {
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, hu, hy + 1, hv))
                    } else if (hu + hv) % 2 == 0 {
                        make_leaves(&pal.pick(MaterialPalette::SLOT_LEAVES, seed, hu, hy + 1, hv))
                    } else {
                        make_leaves(&pal.pick(MaterialPalette::SLOT_LEAVES_ALT, seed, hu, hy + 1, hv))
                    };
                    set_uv(blocks, grid, hu, hy + 1, hv, hedge);
                }
            }
        } else {
            for v in 1..=(grid.d - 2) {
                for u in 1..=(grid.w - 2) {
                    let on_ring = u == 1 || u == grid.w - 2 || v == 1 || v == grid.d - 2;
                    let fy = terr_at_uv(u, v);
                    if !on_ring
                        || is_fp(grid, fp, u, v)
                        || is_fp(grid, fp, u - 1, v)
                        || is_fp(grid, fp, u + 1, v)
                        || is_fp(grid, fp, u, v - 1)
                        || is_fp(grid, fp, u, v + 1)
                        || water_depth_at(water_depths, grid, u, v) > 0
                        || is_solid_or_occupied(blocks, grid, u, fy + 1, v)
                        || is_solid_or_occupied(blocks, grid, u, fy + 2, v)
                    {
                        continue;
                    }
                    anchor_yard_foundation(blocks, grid, u, v, fy, fy, pal, seed, adapt_terrain);
                    if v == grid.d - 2
                        && let Some((du, _)) = best_door
                        && u == du
                    {
                        let gate_id = if pal.has_extra(MaterialPalette::SLOT_FENCE_GATE) {
                            pal.pick(MaterialPalette::SLOT_FENCE_GATE, seed, u, fy + 1, v)
                        } else {
                            pal.fence_gate_for_fence().to_owned()
                        };
                        set_uv(
                            blocks,
                            grid,
                            u,
                            fy + 1,
                            v,
                            PlannedBlock::with_props(
                                gate_id,
                                vec![
                                    ("facing", grid.dir_front()),
                                    ("in_wall", "false"),
                                    ("open", "false"),
                                    ("powered", "false"),
                                ],
                            ),
                        );
                        continue;
                    }
                    let is_corner = (u == 1 || u == grid.w - 2) && (v == 1 || v == grid.d - 2);
                    if is_corner {
                        set_uv(blocks, grid, u, fy + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, u, fy + 1, v)));
                        set_uv(blocks, grid, u, fy + 2, v, make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, fy + 2, v), "bottom"));
                    } else {
                        set_uv(blocks, grid, u, fy + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, fy + 1, v)));
                    }
                }
            }
        }
    }

    // Ceremonial flanking approach braziers on Classical & Temple estates.
    if (spec.style == BuildStyle::Classical || spec.category == BuildCategory::Temple)
        && let Some((du, dv)) = best_door
    {
        for side in [-3, 3] {
            let bu = du + side;
            let bv = (dv + 3).min(grid.d - 2);
            let by = terr_at_uv(bu, bv);
            if grid.in_bounds(bu, bv)
                && !is_fp(grid, fp, bu, bv)
                && water_depth_at(water_depths, grid, bu, bv) == 0
                && !is_solid_or_occupied(blocks, grid, bu, by + 1, bv)
                && !is_solid_or_occupied(blocks, grid, bu, by + 2, bv)
            {
                anchor_yard_foundation(blocks, grid, bu, bv, by, by, pal, seed, adapt_terrain);
                set_uv(blocks, grid, bu, by + 1, bv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FOUNDATION, seed, bu, by + 1, bv)));
                set_uv(
                    blocks,
                    grid,
                    bu,
                    by + 2,
                    bv,
                    PlannedBlock::with_props(
                        "minecraft:campfire",
                        vec![("lit", "true"), ("signal_fire", "false"), ("facing", grid.dir_front())],
                    ),
                );
            }
        }
    }

    // Roofed stone well or Modern reflecting pool + poolside lounge seat in clear yard space!
    if spec.courtyard_well
        && let Some((wu, wv)) = find_clear_3x3(blocks, grid, fp, best_door, b_v1)
    {
        let wy = terr_at_uv(wu, wv);
        let dry_flat = (-1..=1).all(|dv| (-1..=1).all(|du| {
            water_depth_at(water_depths, grid, wu + du, wv + dv) == 0
                && (terr_at_uv(wu + du, wv + dv) - wy).abs() <= 2
                && (1..=3).all(|dy| !is_solid_or_occupied(blocks, grid, wu + du, wy + dy, wv + dv))
        }));
        if dry_flat {
            if spec.style == BuildStyle::Modern {
                for dv in -1..=1 {
                    for du in -1..=1 {
                        let u = wu + du;
                        let v = wv + dv;
                        let lt = terr_at_uv(u, v);
                        if (du == 0 && dv == 0) || (du == -1 && dv == 0) {
                            anchor_yard_foundation(blocks, grid, u, v, lt.min(wy - 1), wy - 1, pal, seed, adapt_terrain);
                            set_uv(blocks, grid, u, wy, v, PlannedBlock::with_props("minecraft:water", vec![("level", "0")]));
                            set_uv(blocks, grid, u, wy - 1, v, PlannedBlock::simple("minecraft:sea_lantern"));
                        } else {
                            anchor_yard_foundation(blocks, grid, u, v, lt.min(wy), wy, pal, seed, adapt_terrain);
                        }
                    }
                }
                set_uv(
                    blocks,
                    grid,
                    wu + 1,
                    wy + 1,
                    wv,
                    make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, wu + 1, wy + 1, wv), grid.dir_right(), "bottom"),
                );
                set_uv(
                    blocks,
                    grid,
                    wu + 1,
                    wy + 1,
                    wv - 1,
                    PlannedBlock::simple("minecraft:potted_azalea_bush"),
                );
            } else {
                for dv in -1..=1 {
                    for du in -1..=1 {
                        let u = wu + du;
                        let v = wv + dv;
                        let lt = terr_at_uv(u, v);
                        anchor_yard_foundation(blocks, grid, u, v, lt.min(wy), wy, pal, seed, adapt_terrain);
                        if du == 0 && dv == 0 {
                            set_uv(
                                blocks,
                                grid,
                                u,
                                wy + 1,
                                v,
                                PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]),
                            );
                            set_uv(
                                blocks,
                                grid,
                                u,
                                wy + 2,
                                v,
                                PlannedBlock::with_props("minecraft:iron_chain", vec![("axis", "y")]),
                            );
                            set_uv(blocks, grid, u, wy + 3, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_ROOF, seed, u, wy + 3, v)));
                        } else if du.abs() == 1 && dv.abs() == 1 {
                            set_uv(blocks, grid, u, wy + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, u, wy + 1, v)));
                            set_uv(blocks, grid, u, wy + 2, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, wy + 2, v)));
                            set_uv(blocks, grid, u, wy + 3, v, make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, wy + 3, v), "bottom"));
                        } else {
                            set_uv(blocks, grid, u, wy + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, u, wy + 1, v)));
                            set_uv(blocks, grid, u, wy + 3, v, make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, wy + 3, v), "bottom"));
                        }
                    }
                }
            }
        }
    }

    // Irrigated wheat farmland patch beside barns and windmills.
    if (spec.category == BuildCategory::Barn || spec.theme == StructureTheme::Windmill)
        && let Some((fu, fv)) = find_clear_3x3(blocks, grid, fp, best_door, b_v1)
    {
        let fy = terr_at_uv(fu, fv);
        let dry_flat = (-1..=1).all(|dv| (-1..=1).all(|du| {
            water_depth_at(water_depths, grid, fu + du, fv + dv) == 0
                && (terr_at_uv(fu + du, fv + dv) - fy).abs() <= 2
                && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, fu + du, fy + dy, fv + dv))
        }));
        if dry_flat {
            for dv in -1..=1 {
                for du in -1..=1 {
                    let u = fu + du;
                    let v = fv + dv;
                    let lt = terr_at_uv(u, v);
                    anchor_yard_foundation(blocks, grid, u, v, lt.min(fy - 1), fy - 1, pal, seed, adapt_terrain);
                    if du == 0 && dv == 0 {
                        set_uv(
                            blocks,
                            grid,
                            u,
                            fy,
                            v,
                            PlannedBlock::with_props("minecraft:water", vec![("level", "0")]),
                        );
                    } else {
                        set_uv(
                            blocks,
                            grid,
                            u,
                            fy,
                            v,
                            PlannedBlock::with_props("minecraft:farmland", vec![("moisture", "7")]),
                        );
                        let age = match (u + v).abs() % 3 {
                            0 => "7",
                            1 => "6",
                            _ => "5",
                        };
                        set_uv(
                            blocks,
                            grid,
                            u,
                            fy + 1,
                            v,
                            PlannedBlock::with_props("minecraft:wheat", vec![("age", age)]),
                        );
                    }
                }
            }
        }
    }

    // Flower pergola arbor on spacious Cottage, Medieval, or Pavilion plots.
    if grid.w >= 19
        && grid.d >= 17
        && (matches!(spec.style, BuildStyle::Cottage | BuildStyle::Medieval)
            || spec.category == BuildCategory::Pavilion)
        && let Some((pu, pv)) = find_clear_3x3(blocks, grid, fp, best_door, b_v1)
    {
        let py = terr_at_uv(pu, pv);
        let dry_flat = (-1..=1).all(|dv| (-1..=1).all(|du| {
            water_depth_at(water_depths, grid, pu + du, pv + dv) == 0
                && (terr_at_uv(pu + du, pv + dv) - py).abs() <= 2
                && (1..=3).all(|dy| !is_solid_or_occupied(blocks, grid, pu + du, py + dy, pv + dv))
        }));
        if dry_flat {
            for dv in -1..=1 {
                for du in -1..=1 {
                    let u = pu + du;
                    let v = pv + dv;
                    let lt = terr_at_uv(u, v);
                    if du.abs() == 1 && dv.abs() == 1 {
                        anchor_yard_foundation(blocks, grid, u, v, lt.min(py), py, pal, seed, adapt_terrain);
                        set_uv(blocks, grid, u, py + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, py + 1, v)));
                        set_uv(blocks, grid, u, py + 2, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, py + 2, v)));
                        set_uv(blocks, grid, u, py + 3, v, make_leaves(&pal.pick(MaterialPalette::SLOT_LEAVES, seed, u, py + 3, v)));
                    } else if du == 0 || dv == 0 {
                        set_uv(blocks, grid, u, py + 3, v, make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, py + 3, v), "top"));
                    }
                }
            }
            anchor_yard_foundation(blocks, grid, pu, pv, terr_at_uv(pu, pv).min(py), py, pal, seed, adapt_terrain);
            set_uv(blocks, grid, pu, py + 1, pv, PlannedBlock::simple(style_pot(spec.style)));
            anchor_yard_foundation(blocks, grid, pu - 1, pv, terr_at_uv(pu - 1, pv).min(py), py, pal, seed, adapt_terrain);
            set_uv(
                blocks,
                grid,
                pu - 1,
                py + 1,
                pv,
                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, pu - 1, py + 1, pv), grid.dir_right(), "bottom"),
            );
        }
    }

    // Forge Outdoor Smithing Workyard vs Barn/Windmill Hay & Trough Farmstead vs Tavern Beer Garden.
    if spec.category == BuildCategory::Forge {
        if let Some((su, sv)) = find_clear_3x2(blocks, grid, fp, best_door, b_v1) {
            let fy = terr_at_uv(su + 1, sv);
            if (0..=1).all(|dv| (0..=2).all(|du| water_depth_at(water_depths, grid, su + du, sv + dv) == 0 && !is_solid_or_occupied(blocks, grid, su + du, fy + 1, sv + dv))) {
                for dv in 0..=1 {
                    for du in 0..=2 {
                        let lt = terr_at_uv(su + du, sv + dv);
                        anchor_yard_foundation(blocks, grid, su + du, sv + dv, lt.min(fy), fy, pal, seed, adapt_terrain);
                    }
                }
                set_uv(blocks, grid, su, fy + 1, sv + 1, PlannedBlock::with_props("minecraft:anvil", vec![("facing", grid.dir_front())]));
                set_uv(blocks, grid, su + 1, fy + 1, sv + 1, PlannedBlock::simple("minecraft:lava_cauldron"));
                set_uv(blocks, grid, su + 2, fy + 1, sv + 1, PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]));
                set_uv(blocks, grid, su, fy + 1, sv, PlannedBlock::with_props("minecraft:grindstone", vec![("face", "floor"), ("facing", grid.dir_front())]));
                set_uv(blocks, grid, su + 1, fy + 1, sv, PlannedBlock::with_props("minecraft:dark_oak_log", vec![("axis", "x")]));
                set_uv(blocks, grid, su + 2, fy + 1, sv, PlannedBlock::with_props("minecraft:barrel", vec![("facing", "up")]));
            }
        } else if let Some((su, sv)) = find_clear_rect(blocks, grid, fp, best_door, b_v1, 2, 2) {
            let fy = terr_at_uv(su, sv);
            if (0..=1).all(|dv| (0..=1).all(|du| water_depth_at(water_depths, grid, su + du, sv + dv) == 0 && !is_solid_or_occupied(blocks, grid, su + du, fy + 1, sv + dv))) {
                for dv in 0..=1 {
                    for du in 0..=1 {
                        anchor_yard_foundation(blocks, grid, su + du, sv + dv, terr_at_uv(su + du, sv + dv).min(fy), fy, pal, seed, adapt_terrain);
                    }
                }
                set_uv(blocks, grid, su, fy + 1, sv, PlannedBlock::with_props("minecraft:anvil", vec![("facing", grid.dir_front())]));
                set_uv(blocks, grid, su + 1, fy + 1, sv, PlannedBlock::simple("minecraft:lava_cauldron"));
                set_uv(blocks, grid, su, fy + 1, sv + 1, PlannedBlock::with_props("minecraft:grindstone", vec![("face", "floor"), ("facing", grid.dir_front())]));
                set_uv(blocks, grid, su + 1, fy + 1, sv + 1, PlannedBlock::with_props("minecraft:dark_oak_log", vec![("axis", "x")]));
            }
        }
    } else if spec.category == BuildCategory::Barn || spec.theme == StructureTheme::Windmill {
        if let Some((su, sv)) = find_clear_rect(blocks, grid, fp, best_door, b_v1, 2, 2) {
            let by = terr_at_uv(su, sv);
            if (0..=1).all(|dv| (0..=1).all(|du| water_depth_at(water_depths, grid, su + du, sv + dv) == 0 && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, su + du, by + dy, sv + dv)))) {
                for dv in 0..=1 {
                    for du in 0..=1 {
                        anchor_yard_foundation(blocks, grid, su + du, sv + dv, terr_at_uv(su + du, sv + dv).min(by), by, pal, seed, adapt_terrain);
                    }
                }
                set_uv(blocks, grid, su, by + 1, sv, PlannedBlock::simple("minecraft:composter"));
                set_uv(blocks, grid, su + 1, by + 1, sv, PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]));
                set_uv(blocks, grid, su, by + 1, sv + 1, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su, by + 2, sv + 1, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su + 1, by + 1, sv + 1, PlannedBlock::simple("minecraft:hay_block"));
            }
        } else if let Some((su, sv)) = find_clear_rect(blocks, grid, fp, best_door, b_v1, 3, 1) {
            let by = terr_at_uv(su + 1, sv);
            if (0..=2).all(|du| water_depth_at(water_depths, grid, su + du, sv) == 0 && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, su + du, by + dy, sv))) {
                for du in 0..=2 {
                    anchor_yard_foundation(blocks, grid, su + du, sv, terr_at_uv(su + du, sv).min(by), by, pal, seed, adapt_terrain);
                }
                set_uv(blocks, grid, su, by + 1, sv, PlannedBlock::simple("minecraft:composter"));
                set_uv(blocks, grid, su + 1, by + 1, sv, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su + 1, by + 2, sv, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su + 2, by + 1, sv, PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]));
            }
        } else if let Some((su, sv)) = find_clear_rect(blocks, grid, fp, best_door, b_v1, 1, 3) {
            let by = terr_at_uv(su, sv + 1);
            if (0..=2).all(|dv| water_depth_at(water_depths, grid, su, sv + dv) == 0 && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, su, by + dy, sv + dv))) {
                for dv in 0..=2 {
                    anchor_yard_foundation(blocks, grid, su, sv + dv, terr_at_uv(su, sv + dv).min(by), by, pal, seed, adapt_terrain);
                }
                set_uv(blocks, grid, su, by + 1, sv + 2, PlannedBlock::simple("minecraft:composter"));
                set_uv(blocks, grid, su, by + 1, sv + 1, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su, by + 2, sv + 1, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, su, by + 1, sv, PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]));
            }
        } else if let Some((hu, hv)) = find_clear_rect(blocks, grid, fp, best_door, b_v1, 1, 1) {
            let by = terr_at_uv(hu, hv);
            if water_depth_at(water_depths, grid, hu, hv) == 0 && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, hu, by + dy, hv)) {
                anchor_yard_foundation(blocks, grid, hu, hv, by, by, pal, seed, adapt_terrain);
                set_uv(blocks, grid, hu, by + 1, hv, PlannedBlock::simple("minecraft:hay_block"));
                set_uv(blocks, grid, hu, by + 2, hv, PlannedBlock::simple("minecraft:hay_block"));
            }
        }
    } else if (spec.theme == StructureTheme::Tavern || matches!(spec.category, BuildCategory::House | BuildCategory::Pavilion))
        && grid.w >= 17
        && grid.d >= 15
        && !matches!(spec.style, BuildStyle::Modern | BuildStyle::Desert)
        && let Some((tu0, tv0)) = find_clear_3x2(blocks, grid, fp, best_door, b_v1)
    {
        // Outdoor beer-garden table or shaded courtyard bistro bench!
        let tu = tu0 + 1;
        let tv = tv0 + 1;
        let by = terr_at_uv(tu, tv);
        if (-1..=1).all(|du| water_depth_at(water_depths, grid, tu + du, tv) == 0 && !is_solid_or_occupied(blocks, grid, tu + du, by + 1, tv))
            && water_depth_at(water_depths, grid, tu, tv - 1) == 0
        {
            for u in [tu - 1, tu, tu + 1] {
                anchor_yard_foundation(blocks, grid, u, tv, terr_at_uv(u, tv).min(by), by, pal, seed, adapt_terrain);
            }
            set_uv(blocks, grid, tu, by + 1, tv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, tu, by + 1, tv)));
            set_uv(
                blocks,
                grid,
                tu,
                by + 2,
                tv,
                if spec.theme == StructureTheme::Tavern {
                    PlannedBlock::with_props("minecraft:sea_pickle", vec![("pickles", "2"), ("waterlogged", "false")])
                } else {
                    PlannedBlock::simple(style_pot(spec.style))
                },
            );
            set_uv(blocks, grid, tu - 1, by + 1, tv, make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, tu - 1, by + 1, tv), grid.dir_left(), "bottom"));
            set_uv(blocks, grid, tu + 1, by + 1, tv, make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, tu + 1, by + 1, tv), grid.dir_right(), "bottom"));
            if spec.theme == StructureTheme::Tavern {
                anchor_yard_foundation(blocks, grid, tu, tv - 1, terr_at_uv(tu, tv - 1).min(by), by, pal, seed, adapt_terrain);
                set_uv(blocks, grid, tu, by + 1, tv - 1, PlannedBlock::with_props("minecraft:barrel", vec![("facing", "up")]));
                set_uv(blocks, grid, tu, by + 2, tv - 1, PlannedBlock::with_props("minecraft:cake", vec![("bites", "0")]));
            }
        }
    }

    let _ = base_y;

    // Zen garden spring / pond with lily pad, stepping stones & sugar cane reeds on remaining clear 3x3 plot.
    if grid.w >= 19
        && grid.d >= 17
        && spec.style != BuildStyle::Modern
        && spec.category != BuildCategory::Bridge
        && (spec.courtyard_garden || matches!(spec.style, BuildStyle::Japanese | BuildStyle::Cottage))
        && let Some((pu, pv)) = find_clear_3x3(blocks, grid, fp, best_door, b_v1)
    {
        let py = terr_at_uv(pu, pv);
        let dry_flat = (-1..=1).all(|dv| (-1..=1).all(|du| {
            water_depth_at(water_depths, grid, pu + du, pv + dv) == 0
                && (terr_at_uv(pu + du, pv + dv) - py).abs() <= 2
                && (1..=2).all(|dy| !is_solid_or_occupied(blocks, grid, pu + du, py + dy, pv + dv))
        }));
        if dry_flat {
            for dv in -1..=1 {
                for du in -1..=1 {
                    let u = pu + du;
                    let v = pv + dv;
                    let lt = terr_at_uv(u, v);
                    if du == 0 && dv == 0 {
                        anchor_yard_foundation(blocks, grid, u, v, lt.min(py - 1), py - 1, pal, seed, adapt_terrain);
                        set_uv(blocks, grid, u, py - 1, v, PlannedBlock::simple("minecraft:sea_lantern"));
                        set_uv(
                            blocks,
                            grid,
                            u,
                            py,
                            v,
                            PlannedBlock::with_props("minecraft:water", vec![("level", "0")]),
                        );
                        set_uv(blocks, grid, u, py + 1, v, PlannedBlock::simple("minecraft:lily_pad"));
                    } else {
                        anchor_yard_foundation(blocks, grid, u, v, lt.min(py), py, pal, seed, adapt_terrain);
                        let bank = if spec.style == BuildStyle::Japanese && (du == 0 || dv == 0) {
                            "minecraft:stone_bricks"
                        } else if (du + dv) % 2 == 0 {
                            "minecraft:moss_block"
                        } else {
                            "minecraft:gravel"
                        };
                        set_uv(blocks, grid, u, py, v, PlannedBlock::simple(bank));
                        if spec.style == BuildStyle::Japanese && du == -1 && dv == -1 && !is_solid_or_occupied(blocks, grid, u, py + 1, v) {
                            set_uv(blocks, grid, u, py + 1, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, py + 1, v)));
                            let pond_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, u, py + 2, v);
                            if is_lantern(&pond_light) {
                                set_uv(blocks, grid, u, py + 2, v, PlannedBlock::simple(pond_light));
                            }
                        } else if du == 1 && dv == 1 && !is_solid_or_occupied(blocks, grid, u, py + 1, v) {
                            set_uv(
                                blocks,
                                grid,
                                u,
                                py + 1,
                                v,
                                PlannedBlock::with_props("minecraft:sugar_cane", vec![("age", "0")]),
                            );
                            if !is_solid_or_occupied(blocks, grid, u, py + 2, v) {
                                set_uv(
                                    blocks,
                                    grid,
                                    u,
                                    py + 2,
                                    v,
                                    PlannedBlock::with_props("minecraft:sugar_cane", vec![("age", "0")]),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // Lush planter clusters (moss bases + azalea / bamboo / potted bushes), wildflowers, grass tufts & hanging vines!
    if (spec.courtyard_garden || spec.overgrown)
        && spec.ruin_erosion < 0.1
        && spec.category != BuildCategory::Bridge
    {
        let mut planter_count = 0;
        let mut vine_count = 0;
        for v in 1..(grid.d - 1) {
            for u in 1..(grid.w - 1) {
                if water_depth_at(water_depths, grid, u, v) > 0 {
                    continue;
                }
                let ty = terr_at_uv(u, v);
                let only_engawa_slab = spec.style == BuildStyle::Japanese
                    && get_uv(blocks, grid, u, base_y, v).is_some_and(|b| b.block_id.ends_with("_slab"))
                    && !is_solid_or_occupied(blocks, grid, u, base_y + 1, v)
                    && !is_solid_or_occupied(blocks, grid, u, base_y + 2, v);
                let ground_free = !is_solid_or_occupied(blocks, grid, u, ty + 1, v)
                    && !is_solid_or_occupied(blocks, grid, u, base_y + 1, v);
                if is_fp(grid, fp, u, v) || (!ground_free && !only_engawa_slab) {
                    continue;
                }
                let near_wall = is_fp(grid, fp, u - 1, v)
                    || is_fp(grid, fp, u + 1, v)
                    || is_fp(grid, fp, u, v - 1)
                    || is_fp(grid, fp, u, v + 1);
                if near_wall {
                    if let Some((du, dv)) = best_door
                        && (u - du).abs() <= 2
                        && v >= dv
                    {
                        continue;
                    }
                    if vine_count < 6
                        && (spec.overgrown || spec.style == BuildStyle::Cottage)
                        && (u + v) % 3 == 1
                        && !is_solid_or_occupied(blocks, grid, u, base_y + 2, v)
                    {
                        let wall_adj = [
                            (0, -1, grid.dir_back()),
                            (0, 1, grid.dir_front()),
                            (-1, 0, grid.dir_left()),
                            (1, 0, grid.dir_right()),
                        ]
                        .into_iter()
                        .find(|&(wdu, wdv, _)| {
                            is_fp(grid, fp, u + wdu, v + wdv)
                                && get_uv(blocks, grid, u + wdu, base_y + 2, v + wdv).is_some_and(|b| {
                                    b.block_id != "minecraft:air"
                                        && !b.block_id.contains("glass")
                                        && !b.block_id.ends_with("_door")
                                        && !b.block_id.ends_with("_fence")
                                })
                        });
                        if let Some((_, _, vdir)) = wall_adj {
                            let props = vec![
                                ("north", if vdir == "north" { "true" } else { "false" }),
                                ("south", if vdir == "south" { "true" } else { "false" }),
                                ("east", if vdir == "east" { "true" } else { "false" }),
                                ("west", if vdir == "west" { "true" } else { "false" }),
                                ("up", "false"),
                            ];
                            set_uv(
                                blocks,
                                grid,
                                u,
                                base_y + 2,
                                v,
                                PlannedBlock::with_props("minecraft:vine", props.clone()),
                            );
                            if !is_solid_or_occupied(blocks, grid, u, base_y + 1, v) {
                                set_uv(
                                    blocks,
                                    grid,
                                    u,
                                    base_y + 1,
                                    v,
                                    PlannedBlock::with_props("minecraft:vine", props),
                                );
                            }
                            vine_count += 1;
                            continue;
                        }
                    }
                    if planter_count < 6
                        && (only_engawa_slab || noise.cell_hash(u, 5, v) > 0.72)
                        && !is_solid_or_occupied(blocks, grid, u, ty + 2, v)
                        && !is_solid_or_occupied(blocks, grid, u, base_y + 2, v)
                    {
                        let py = if only_engawa_slab { base_y } else { ty };
                        if !is_solid_or_occupied(blocks, grid, u, py + 1, v) {
                            if !only_engawa_slab {
                                anchor_yard_foundation(blocks, grid, u, v, py, py - 1, pal, seed, adapt_terrain);
                            }
                            set_uv(blocks, grid, u, py, v, PlannedBlock::simple("minecraft:moss_block"));
                            if spec.style == BuildStyle::Japanese && planter_count % 2 == 0 {
                                set_uv(
                                    blocks,
                                    grid,
                                    u,
                                    py + 1,
                                    v,
                                    PlannedBlock::with_props(
                                        "minecraft:bamboo",
                                        vec![("age", "0"), ("leaves", "small"), ("stage", "0")],
                                    ),
                                );
                                if !is_solid_or_occupied(blocks, grid, u, py + 2, v) {
                                    set_uv(
                                        blocks,
                                        grid,
                                        u,
                                        py + 2,
                                        v,
                                        PlannedBlock::with_props(
                                            "minecraft:bamboo",
                                            vec![("age", "0"), ("leaves", "large"), ("stage", "0")],
                                        ),
                                    );
                                }
                            } else {
                                let shrub = if (u + v) % 2 == 0 {
                                    "minecraft:flowering_azalea"
                                } else {
                                    "minecraft:azalea"
                                };
                                set_uv(blocks, grid, u, py + 1, v, PlannedBlock::simple(shrub));
                            }
                            planter_count += 1;
                        }
                    } else if spec.overgrown
                        && ground_free
                        && noise.fbm_2d(u as f64 * 0.55, v as f64 * 0.55, 2) > 0.58
                    {
                        anchor_yard_foundation(blocks, grid, u, v, ty, ty, pal, seed, adapt_terrain);
                        set_uv(blocks, grid, u, ty + 1, v, make_leaves(&pal.pick(MaterialPalette::SLOT_LEAVES, seed, u, ty + 1, v)));
                        if noise.cell_hash(u, 2, v) > 0.65 && !is_solid_or_occupied(blocks, grid, u, ty + 2, v) {
                            set_uv(blocks, grid, u, ty + 2, v, make_leaves(&pal.pick(MaterialPalette::SLOT_LEAVES, seed, u, ty + 2, v)));
                        }
                    }
                } else if ground_free
                    && !is_solid_or_occupied(blocks, grid, u, ty, v)
                    && best_door.is_none_or(|(du, dv)| (u - du).abs() > 2 || v < dv)
                {
                    let fh = noise.cell_hash(u, 7, v);
                    if fh > 0.91 {
                        let dec = if spec.style == BuildStyle::Japanese {
                            PlannedBlock::with_props(
                                "minecraft:pink_petals",
                                vec![("facing", grid.dir_front()), ("flower_amount", "3")],
                            )
                        } else if matches!(spec.style, BuildStyle::Cottage | BuildStyle::Medieval) {
                            PlannedBlock::with_props(
                                "minecraft:wildflowers",
                                vec![("facing", grid.dir_front()), ("flower_amount", "3")],
                            )
                        } else {
                            PlannedBlock::with_props(
                                "minecraft:leaf_litter",
                                vec![("facing", grid.dir_front()), ("segment_amount", "3")],
                            )
                        };
                        set_uv(blocks, grid, u, ty + 1, v, dec);
                    } else if fh > 0.85 {
                        set_uv(blocks, grid, u, ty + 1, v, PlannedBlock::simple("minecraft:fern"));
                    } else if fh > 0.77 {
                        set_uv(blocks, grid, u, ty + 1, v, PlannedBlock::simple("minecraft:short_grass"));
                    }
                }
            }
        }
    }

    let _ = get_uv(blocks, grid, 0, 0, 0);
}

/// Adds a striped cloth street market awning and open counter stall beside the main entrance.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_market_awning_stall(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
) {
    if !spec.market_awning || spec.ruin_erosion >= 0.1 || spec.category == BuildCategory::Bridge {
        return;
    }
    let ground_y = i32::from(spec.foundation_height);
    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    if b_v1 + 2 >= grid.d {
        return;
    }

    let mut stall_anchor: Option<(i32, i32, i32)> = None;
    for width_try in [4, 3] {
        for v in (b_v0 + 2..=b_v1).rev() {
            if v + 2 >= grid.d {
                continue;
            }
            for su in (b_u0 + 1)..=(b_u1 - width_try) {
                let valid_wall = (0..width_try).all(|k| {
                    let u = su + k;
                    is_fp(grid, fp, u, v)
                        && !is_fp(grid, fp, u, v + 1)
                        && !is_fp(grid, fp, u, v + 2)
                        && best_door.is_none_or(|(du, dv)| (u - du).abs() >= 3 || (v - dv).abs() >= 2)
                });
                if !valid_wall {
                    continue;
                }
                let front_clear = (0..width_try).all(|k| {
                    let u = su + k;
                    !is_solid_or_occupied(blocks, grid, u, ground_y + 2, v + 1)
                        && !is_solid_or_occupied(blocks, grid, u, ground_y + 3, v + 1)
                        && !is_solid_or_occupied(blocks, grid, u, ground_y + 2, v + 2)
                        && !is_solid_or_occupied(blocks, grid, u, ground_y + 3, v + 2)
                });
                if front_clear {
                    stall_anchor = Some((su, v, width_try));
                    break;
                }
            }
            if stall_anchor.is_some() {
                break;
            }
        }
        if stall_anchor.is_some() {
            break;
        }
    }

    if let Some((su, sv, aw_w)) = stall_anchor {
        for k in 0..aw_w {
            let u = su + k;
            let wool1 = if pal.has_extra(MaterialPalette::SLOT_AWNING) {
                pal.pick(MaterialPalette::SLOT_AWNING, seed, u, ground_y + 3, sv + 1)
            } else if k % 2 == 0 {
                pal.awning.clone()
            } else {
                "minecraft:white_wool".to_owned()
            };
            let wool2 = if pal.has_extra(MaterialPalette::SLOT_AWNING) {
                pal.pick(MaterialPalette::SLOT_AWNING, seed, u, ground_y + 3, sv + 2)
            } else if k % 2 == 0 {
                pal.awning.clone()
            } else {
                "minecraft:white_wool".to_owned()
            };
            set_uv(blocks, grid, u, ground_y + 3, sv + 1, PlannedBlock::simple(wool1));
            set_uv(blocks, grid, u, ground_y + 3, sv + 2, PlannedBlock::simple(wool2));
            if k == 0 || k == aw_w - 1 {
                let post_terr = if adapt_terrain {
                    terrain_rel_at(terrain_offsets, grid, u, sv + 2).clamp(-16, ground_y)
                } else {
                    0
                };
                anchor_yard_foundation(blocks, grid, u, sv + 2, post_terr, ground_y, pal, seed, adapt_terrain);
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 1,
                    sv + 2,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, ground_y + 1, sv + 2)),
                );
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 2,
                    sv + 2,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, u, ground_y + 2, sv + 2)),
                );
            } else {
                // Open shop pass-through counter along ground wall + hanging awning lanterns + stools!
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 1,
                    sv,
                    make_slab(&pal.pick_slab(MaterialPalette::SLOT_FLOOR, seed, u, ground_y + 1, sv), "top"),
                );
                set_uv(blocks, grid, u, ground_y + 2, sv, PlannedBlock::simple("minecraft:air"));
                let awning_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, u, ground_y + 2, sv + 1);
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 2,
                    sv + 1,
                    if k == 1 && is_lantern(&awning_light) {
                        PlannedBlock::with_props(awning_light, vec![("hanging", "true")])
                    } else {
                        PlannedBlock::simple("minecraft:spore_blossom")
                    },
                );
                let ctr_terr = if adapt_terrain {
                    terrain_rel_at(terrain_offsets, grid, u, sv + 1).clamp(-16, ground_y)
                } else {
                    0
                };
                anchor_yard_foundation(blocks, grid, u, sv + 1, ctr_terr, ground_y, pal, seed, adapt_terrain);
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 1,
                    sv + 1,
                    if k == 1 {
                        make_slab(&pal.pick_slab(MaterialPalette::SLOT_FLOOR, seed, u, ground_y + 1, sv + 1), "bottom")
                    } else {
                        PlannedBlock::with_props("minecraft:barrel", vec![("facing", "up")])
                    },
                );
            }
        }
    }
}

/// Adds cantilevered upper lantern outrigger cranes extending asymmetrically from upper walls.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_lantern_cranes(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    tall_fp: &[bool],
    tall_bounds: [i32; 4],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    roof_base_y: i32,
    height: u16,
) {
    if spec.ruin_erosion >= 0.1
        || spec.category == BuildCategory::Bridge
        || matches!(spec.style, BuildStyle::Modern | BuildStyle::Desert)
        || !matches!(
            spec.category,
            BuildCategory::House | BuildCategory::Forge | BuildCategory::Castle | BuildCategory::Temple
        )
        || (spec.floors < 2 && height < 12)
    {
        return;
    }

    let ground_y = i32::from(spec.foundation_height);
    let [t_u0, t_v0, t_u1, t_v1] = tall_bounds;
    let crane_y = crate::gen_common::clamp_i32(
        roof_base_y - 2,
        ground_y + 4,
        (i32::from(height) - 3).max(ground_y + 1),
    );
    let mid_v = (t_v0 + t_v1) / 2;

    for (idx, &(wu, dir_u, pref_v, alt_lantern)) in [
        (t_u0, -1, (t_v0 + 2).min(t_v1), "minecraft:soul_lantern"),
        (t_u1, 1, (t_v1 - 2).max(t_v0), "minecraft:copper_lantern"),
    ]
    .iter()
    .enumerate()
    {
        let mut candidates_v: Vec<i32> = (t_v0..=t_v1).collect();
        candidates_v.sort_by_key(|&v| (v - pref_v).abs() + (v - mid_v).abs() / 3);

        for wv in candidates_v {
            if !is_fp(grid, tall_fp, wu, wv) || is_fp(grid, tall_fp, wu + dir_u, wv) {
                continue;
            }
            let anchor_solid = (crane_y - 1..=crane_y).all(|y| {
                get_uv(blocks, grid, wu, y, wv).is_some_and(|b| {
                    let bid = b.block_id.as_str();
                    bid != "minecraft:air" && !bid.contains("glass") && !bid.ends_with("_door")
                })
            });
            if !anchor_solid {
                continue;
            }
            let max_arm = if grid.in_bounds(wu + dir_u * 3, wv)
                && !is_fp(grid, fp, wu + dir_u * 3, wv)
                && (1..=3).all(|s| {
                    (crane_y - 2..=crane_y)
                        .all(|y| !is_solid_or_occupied(blocks, grid, wu + dir_u * s, y, wv))
                }) {
                3
            } else if grid.in_bounds(wu + dir_u * 2, wv)
                && !is_fp(grid, fp, wu + dir_u * 2, wv)
                && (1..=2).all(|s| {
                    (crane_y - 2..=crane_y)
                        .all(|y| !is_solid_or_occupied(blocks, grid, wu + dir_u * s, y, wv))
                }) {
                2
            } else {
                continue;
            };

            let brace_dir = grid.uv_to_mc_dir(-dir_u, 0);
            set_uv(
                blocks,
                grid,
                wu + dir_u,
                crane_y - 1,
                wv,
                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, wu + dir_u, crane_y - 1, wv), brace_dir, "top"),
            );
            for s in 1..max_arm {
                set_uv(
                    blocks,
                    grid,
                    wu + dir_u * s,
                    crane_y,
                    wv,
                    PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, wu + dir_u * s, crane_y, wv)),
                );
            }
            let tip_u = wu + dir_u * max_arm;
            set_uv(blocks, grid, tip_u, crane_y, wv, make_slab(&pal.pick_slab(MaterialPalette::SLOT_FLOOR, seed, tip_u, crane_y, wv), "bottom"));
            set_uv(
                blocks,
                grid,
                tip_u,
                crane_y - 1,
                wv,
                PlannedBlock::with_props("minecraft:iron_chain", vec![("axis", "y")]),
            );
            let lantern_id = if pal.has_extra(MaterialPalette::SLOT_LIGHT) {
                pal.pick(MaterialPalette::SLOT_LIGHT, seed, tip_u, crane_y - 2, wv)
            } else if spec.style == BuildStyle::Japanese && idx == 0 {
                alt_lantern.to_owned()
            } else if spec.style == BuildStyle::Japanese || spec.style == BuildStyle::Steampunk {
                "minecraft:copper_lantern".to_owned()
            } else {
                pal.light.clone()
            };
            let lantern_blk = if is_lantern(&lantern_id) {
                PlannedBlock::with_props(lantern_id, vec![("hanging", "true")])
            } else {
                PlannedBlock::simple(lantern_id)
            };
            set_uv(blocks, grid, tip_u, crane_y - 2, wv, lantern_blk);
            break;
        }
    }
}

/// Projects a walkable 2nd-story 3-wide bay window (`oriel` / эркер) with corbels & cap.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_bay_windows(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    upper_fp: &[bool],
    upper_bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    stairwell_uv: &[(i32, i32)],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
) {
    if spec.floors < 2
        || !spec.exterior_depth
        || spec.ruin_erosion >= 0.1
        || matches!(spec.style, BuildStyle::Modern | BuildStyle::Desert)
        || spec.category == BuildCategory::Pavilion
    {
        return;
    }
    let floor_y = i32::from(spec.foundation_height) + i32::from(spec.floor_height);
    let [u0, _v0, u1, v1] = upper_bounds;
    if u1 - u0 < 6 {
        return;
    }

    // Try finding a 3-wide straight bay on front upper wall (`v == v1`) away from doorway & stairs.
    for bu in (u0 + 2)..=(u1 - 4) {
        let ov = v1 + 1;
        if ov >= grid.d {
            continue;
        }
        let valid_bay = (0..3).all(|k| {
            let u = bu + k;
            is_fp(grid, upper_fp, u, v1)
                && !is_fp(grid, upper_fp, u, ov)
                && !is_fp(grid, fp, u, ov)
                && !stairwell_uv.contains(&(u, v1))
                && best_door.is_none_or(|(du, _)| (u - du).abs() > 2)
                && (floor_y..=floor_y + 3)
                    .all(|y| !is_solid_or_occupied(blocks, grid, u, y, ov))
        });
        if !valid_bay {
            continue;
        }
        for k in 0..3 {
            let u = bu + k;
            set_uv(
                blocks,
                grid,
                u,
                floor_y - 1,
                ov,
                make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, u, floor_y - 1, ov), grid.dir_back(), "top"),
            );
            set_uv(blocks, grid, u, floor_y, ov, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FLOOR, seed, u, floor_y, ov)));
            let bay_win = pal.pick(MaterialPalette::SLOT_WINDOW, seed, u, floor_y + 1, ov);
            if k == 1 {
                set_uv(blocks, grid, u, floor_y + 1, v1, PlannedBlock::simple("minecraft:air"));
                set_uv(blocks, grid, u, floor_y + 2, v1, PlannedBlock::simple("minecraft:air"));
                set_uv(blocks, grid, u, floor_y + 1, ov, PlannedBlock::simple(bay_win.clone()));
                set_uv(blocks, grid, u, floor_y + 2, ov, PlannedBlock::simple(bay_win));
                set_uv(
                    blocks,
                    grid,
                    u,
                    floor_y + 3,
                    ov,
                    make_slab(&pal.pick_slab(MaterialPalette::SLOT_ROOF, seed, u, floor_y + 3, ov), "bottom"),
                );
            } else {
                set_uv(blocks, grid, u, floor_y + 1, ov, make_frame_block_at(pal, "y", seed, u, floor_y + 1, ov));
                set_uv(blocks, grid, u, floor_y + 2, ov, PlannedBlock::simple(bay_win));
                set_uv(
                    blocks,
                    grid,
                    u,
                    floor_y + 3,
                    ov,
                    make_stair(&pal.pick_stair(MaterialPalette::SLOT_ROOF, seed, u, floor_y + 3, ov), grid.dir_front(), "bottom"),
                );
            }
        }
        break;
    }
}

/// Adds vertical rainwater downspouts into cauldrons and hanging facade signs for taverns/shops.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_downspouts_and_signs(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
) {
    if spec.ruin_erosion >= 0.1 || spec.category == BuildCategory::Bridge {
        return;
    }
    let ground_y = i32::from(spec.foundation_height);
    let top_spout_y = ground_y + i32::from(spec.floor_height);
    let [b_u0, b_v0, b_u1, b_v1] = bounds;

    // 1. Rainwater downspout rod into `water_cauldron` beside a wall corner.
    let mut spout_done = false;
    for &(su, sv) in &[(b_u0 - 1, b_v0 + 1), (b_u1 + 1, b_v0 + 1), (b_u0 - 1, b_v1 - 1)] {
        if spout_done
            || !grid.in_bounds(su, sv)
            || is_fp(grid, fp, su, sv)
            || water_depth_at(water_depths, grid, su, sv) > 0
            || best_door.is_some_and(|(du, dv)| (su - du).abs() <= 2 && sv >= dv)
        {
            continue;
        }
        let ty = if adapt_terrain {
            terrain_rel_at(terrain_offsets, grid, su, sv).clamp(-10, ground_y)
        } else {
            0
        };
        if ty + 2 < top_spout_y
            && (ty + 1..=top_spout_y).all(|y| !is_solid_or_occupied(blocks, grid, su, y, sv))
        {
            anchor_yard_foundation(blocks, grid, su, sv, ty, ty, pal, seed, adapt_terrain);
            set_uv(
                blocks,
                grid,
                su,
                ty + 1,
                sv,
                PlannedBlock::with_props("minecraft:water_cauldron", vec![("level", "3")]),
            );
            for y in (ty + 2)..top_spout_y {
                set_uv(
                    blocks,
                    grid,
                    su,
                    y,
                    sv,
                    PlannedBlock::with_props(
                        "minecraft:lightning_rod",
                        vec![("facing", "down"), ("powered", "false"), ("waterlogged", "false")],
                    ),
                );
            }
            spout_done = true;
        }
    }

    // 2. Hanging tavern / forge / shop / estate wooden swing sign beside doorway.
    if (spec.market_awning
        || (spec.courtyard_garden && spec.style != BuildStyle::Modern)
        || matches!(spec.category, BuildCategory::Forge)
        || matches!(spec.theme, StructureTheme::Tavern | StructureTheme::Library))
        && let Some((du, dv)) = best_door
    {
        let door_choice = pal.pick(MaterialPalette::SLOT_DOOR, seed, du, ground_y + 1, dv);
        let sign_id = match door_choice.as_str() {
            "minecraft:spruce_door" => "minecraft:spruce_hanging_sign",
            "minecraft:dark_oak_door" => "minecraft:dark_oak_hanging_sign",
            "minecraft:cherry_door" => "minecraft:cherry_hanging_sign",
            _ => "minecraft:oak_hanging_sign",
        };
        for side in [-3, 3, -4, 4, -2, 2] {
            let su = du + side;
            let sv = dv + 1;
            let inward_u = su + if side < 0 { 1 } else { -1 };
            let anchor_wall_ok = get_uv(blocks, grid, su, ground_y + 3, dv).is_some_and(|b| {
                let bid = b.block_id.as_str();
                bid != "minecraft:air" && !bid.contains("glass") && !bid.ends_with("_door")
            });
            if grid.in_bounds(su, sv)
                && !is_fp(grid, fp, su, sv)
                && is_fp(grid, fp, su, dv)
                && anchor_wall_ok
                && !is_solid_or_occupied(blocks, grid, su, ground_y + 2, sv)
                && get_uv(blocks, grid, inward_u, ground_y + 3, sv)
                    .is_none_or(|b| !b.block_id.ends_with("_fence") && !b.block_id.ends_with("_wall"))
            {
                if !is_solid_or_occupied(blocks, grid, su, ground_y + 3, sv) {
                    set_uv(
                        blocks,
                        grid,
                        su,
                        ground_y + 3,
                        sv,
                        PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, su, ground_y + 3, sv)),
                    );
                }
                set_uv(
                    blocks,
                    grid,
                    su,
                    ground_y + 2,
                    sv,
                    PlannedBlock::with_props(
                        sign_id,
                        vec![
                            ("attached", "true"),
                            ("rotation", "0"),
                            ("waterlogged", "false"),
                        ],
                    ),
                );
                break;
            }
        }
    }
}

/// Grows a stylized crooked sakura, gnarled oak, or spire pine tree in spacious yard corners.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_custom_yard_trees(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    height: u16,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
) {
    if grid.w < 19
        || grid.d < 17
        || !(spec.courtyard_garden || spec.overgrown)
        || spec.ruin_erosion >= 0.1
        || matches!(spec.category, BuildCategory::Bridge | BuildCategory::Pavilion)
        || height < 10
    {
        return;
    }
    let [_b_u0, _b_v0, _b_u1, b_v1] = bounds;
    let max_h_lim = i32::from(height) - 2;
    if max_h_lim < 5 {
        return;
    }
    let terr_at_uv = |u: i32, v: i32| -> i32 {
        if adapt_terrain {
            terrain_rel_at(terrain_offsets, grid, u, v).clamp(-10, 6)
        } else {
            0
        }
    };

    let mut chosen: Option<(i32, i32, i32)> = None;
    let mut best_score = i32::MAX;
    for tv in 1..(grid.d - 1) {
        for tu in 1..(grid.w - 1) {
            if is_fp(grid, fp, tu, tv) || water_depth_at(water_depths, grid, tu, tv) > 0 {
                continue;
            }
            if let Some((du, dv)) = best_door
                && (tu - du).abs() <= 2
                && tv >= dv
            {
                continue;
            }
            let ty = terr_at_uv(tu, tv);
            let top_y = (ty + 7).min(max_h_lim);
            if top_y < ty + 5 {
                continue;
            }
            let base_ok = get_uv(blocks, grid, tu, ty + 1, tv).is_none_or(|b| {
                matches!(
                    b.block_id.as_str(),
                    "minecraft:air"
                        | "minecraft:short_grass"
                        | "minecraft:fern"
                        | "minecraft:wildflowers"
                        | "minecraft:pink_petals"
                        | "minecraft:leaf_litter"
                        | "minecraft:moss_carpet"
                )
            });
            let trunk_air_ok = ((ty + 2)..=top_y)
                .all(|y| !is_solid_or_occupied(blocks, grid, tu, y, tv));
            let ring_cardinal_clear = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .into_iter()
                .filter(|&(du, dv)| {
                    !is_fp(grid, fp, tu + du, tv + dv)
                        && !is_solid_or_occupied(blocks, grid, tu + du, ty + 5, tv + dv)
                })
                .count();
            if base_ok && trunk_air_ok && ring_cardinal_clear >= 2 {
                let clear_4 = if ring_cardinal_clear == 4 { 0 } else { 15 };
                let score = clear_4 + if tv > b_v1 { 0 } else { 8 } + (tu - grid.w / 2).abs();
                if score < best_score {
                    best_score = score;
                    chosen = Some((tu, tv, ty));
                }
            }
        }
    }
    let Some((tu, tv, ty)) = chosen else {
        return;
    };
    let max_clear_y = (ty + 7).min(max_h_lim);

    enum TreeStyle {
        SpruceCone,
        CypressPillar,
        OrnamentalFlat,
        CrookedCanopy,
    }

    let (trunk_id, fixed_leaf, tree_kind) = match spec.style {
        BuildStyle::Japanese => ("minecraft:cherry_log", Some("minecraft:cherry_leaves"), TreeStyle::CrookedCanopy),
        BuildStyle::Nordic => ("minecraft:spruce_log", Some("minecraft:spruce_leaves"), TreeStyle::SpruceCone),
        BuildStyle::Desert | BuildStyle::Classical => ("minecraft:oak_log", Some("minecraft:spruce_leaves"), TreeStyle::CypressPillar),
        BuildStyle::Modern => ("minecraft:birch_log", Some("minecraft:azalea_leaves"), TreeStyle::OrnamentalFlat),
        BuildStyle::Gothic | BuildStyle::Steampunk => ("minecraft:dark_oak_log", None, TreeStyle::CrookedCanopy),
        _ => ("minecraft:oak_log", None, TreeStyle::CrookedCanopy),
    };
    let pick_leaf = |cu: i32, ly: i32, cv: i32| -> String {
        match fixed_leaf {
            Some(fixed) if !pal.has_extra(MaterialPalette::SLOT_LEAVES) => fixed.to_owned(),
            _ => pal.pick(MaterialPalette::SLOT_LEAVES, seed, cu, ly, cv),
        }
    };

    // Anchor tree base firmly into ground/lot terrain so trunks never float on slopes.
    anchor_yard_foundation(blocks, grid, tu, tv, ty, ty, pal, seed, adapt_terrain);

    match tree_kind {
        TreeStyle::SpruceCone => {
            for y in (ty + 1)..=(ty + 6).min(max_clear_y) {
                set_uv(
                    blocks,
                    grid,
                    tu,
                    y,
                    tv,
                    PlannedBlock::with_props(trunk_id, vec![("axis", "y")]),
                );
            }
            for (dy, rad) in [(3i32, 2i32), (4, 1), (5, 1), (6, 1)] {
                let ly = ty + dy;
                if ly > max_clear_y {
                    continue;
                }
                for dv in -rad..=rad {
                    for du in -rad..=rad {
                        if (du == 0 && dv == 0) || (rad == 2 && du.abs() == 2 && dv.abs() == 2) {
                            continue;
                        }
                        if dy == 6 && (du.abs() + dv.abs() > 1) {
                            continue;
                        }
                        let (cu, cv) = (tu + du, tv + dv);
                        if grid.in_bounds(cu, cv)
                            && !is_fp(grid, fp, cu, cv)
                            && !is_solid_or_occupied(blocks, grid, cu, ly, cv)
                        {
                            set_uv(blocks, grid, cu, ly, cv, make_leaves(&pick_leaf(cu, ly, cv)));
                        }
                    }
                }
            }
            if ty + 7 <= max_clear_y && !is_solid_or_occupied(blocks, grid, tu, ty + 7, tv) {
                set_uv(blocks, grid, tu, ty + 7, tv, make_leaves(&pick_leaf(tu, ty + 7, tv)));
            }
        }
        TreeStyle::CypressPillar => {
            // Tall slender Mediterranean cypress spire beside Classical & Desert builds.
            let top_y = (ty + 6).min(max_clear_y);
            for y in (ty + 1)..=top_y.min(ty + 5) {
                set_uv(
                    blocks,
                    grid,
                    tu,
                    y,
                    tv,
                    PlannedBlock::with_props(trunk_id, vec![("axis", "y")]),
                );
            }
            for ly in (ty + 2)..=top_y {
                for (du, dv) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (cu, cv) = (tu + du, tv + dv);
                    if grid.in_bounds(cu, cv)
                        && !is_fp(grid, fp, cu, cv)
                        && !is_solid_or_occupied(blocks, grid, cu, ly, cv)
                    {
                        set_uv(blocks, grid, cu, ly, cv, make_leaves(&pick_leaf(cu, ly, cv)));
                    }
                }
            }
            if top_y + 1 <= max_clear_y && !is_solid_or_occupied(blocks, grid, tu, top_y + 1, tv) {
                set_uv(blocks, grid, tu, top_y + 1, tv, make_leaves(&pick_leaf(tu, top_y + 1, tv)));
            }
        }
        TreeStyle::OrnamentalFlat => {
            for y in (ty + 1)..=(ty + 4).min(max_clear_y) {
                set_uv(
                    blocks,
                    grid,
                    tu,
                    y,
                    tv,
                    PlannedBlock::with_props(trunk_id, vec![("axis", "y")]),
                );
            }
            let crown_y = (ty + 5).min(max_clear_y);
            for dv in -1..=1 {
                for du in -1..=1 {
                    let (cu, cv) = (tu + du, tv + dv);
                    if grid.in_bounds(cu, cv)
                        && !is_fp(grid, fp, cu, cv)
                        && !is_solid_or_occupied(blocks, grid, cu, crown_y, cv)
                    {
                        let l_blk = if du == 0 && dv == 0 && !pal.has_extra(MaterialPalette::SLOT_LEAVES) {
                            "minecraft:flowering_azalea_leaves".to_owned()
                        } else {
                            pick_leaf(cu, crown_y, cv)
                        };
                        set_uv(blocks, grid, cu, crown_y, cv, make_leaves(&l_blk));
                    }
                }
            }
        }
        TreeStyle::CrookedCanopy => {
            let lean_u = if !is_fp(grid, fp, tu - 1, tv)
                && !is_solid_or_occupied(blocks, grid, tu - 1, ty + 4, tv)
                && (tu >= grid.w / 2 || is_fp(grid, fp, tu + 1, tv))
            {
                -1
            } else if !is_fp(grid, fp, tu + 1, tv)
                && !is_solid_or_occupied(blocks, grid, tu + 1, ty + 4, tv)
            {
                1
            } else {
                0
            };
            for y in (ty + 1)..=(ty + 3) {
                set_uv(
                    blocks,
                    grid,
                    tu,
                    y,
                    tv,
                    PlannedBlock::with_props(trunk_id, vec![("axis", "y")]),
                );
            }
            // Keep crooked branch face-connected to trunk at `ty + 3` -> `ty + 4`.
            if lean_u != 0 && !is_solid_or_occupied(blocks, grid, tu, ty + 4, tv) {
                set_uv(
                    blocks,
                    grid,
                    tu,
                    ty + 4,
                    tv,
                    PlannedBlock::with_props(trunk_id, vec![("axis", "y")]),
                );
            }
            set_uv(
                blocks,
                grid,
                tu + lean_u,
                ty + 4,
                tv,
                PlannedBlock::with_props(trunk_id, vec![("axis", if lean_u == 0 { "y" } else { "x" })]),
            );
            for dv in -1..=1 {
                for du in -1..=1 {
                    let cu = tu + lean_u + du;
                    let cv = tv + dv;
                    if grid.in_bounds(cu, cv) && !is_fp(grid, fp, cu, cv) {
                        if !is_solid_or_occupied(blocks, grid, cu, ty + 5, cv) {
                            set_uv(blocks, grid, cu, ty + 5, cv, make_leaves(&pick_leaf(cu, ty + 5, cv)));
                        }
                        if du.abs() + dv.abs() <= 1
                            && ty + 6 <= max_clear_y
                            && !is_solid_or_occupied(blocks, grid, cu, ty + 6, cv)
                        {
                            set_uv(blocks, grid, cu, ty + 6, cv, make_leaves(&pick_leaf(cu, ty + 6, cv)));
                        }
                    }
                }
            }
            let tree_light = pal.pick(MaterialPalette::SLOT_LIGHT, seed, tu + lean_u, ty + 4, tv + 1);
            if grid.in_bounds(tu + lean_u, tv + 1)
                && !is_fp(grid, fp, tu + lean_u, tv + 1)
                && !is_solid_or_occupied(blocks, grid, tu + lean_u, ty + 4, tv + 1)
                && is_solid_or_occupied(blocks, grid, tu + lean_u, ty + 5, tv + 1)
                && is_lantern(&tree_light)
            {
                set_uv(
                    blocks,
                    grid,
                    tu + lean_u,
                    ty + 4,
                    tv + 1,
                    PlannedBlock::with_props(tree_light, vec![("hanging", "true")]),
                );
            }
        }
    }

    // Scattered petals / wildflowers / leaf litter collar beneath tree roots over clear ground.
    for (du, dv) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let cu = tu + du;
        let cv = tv + dv;
        let cy = terr_at_uv(cu, cv);
        if grid.in_bounds(cu, cv)
            && (cy - ty).abs() <= 1
            && !is_fp(grid, fp, cu, cv)
            && !is_solid_or_occupied(blocks, grid, cu, cy + 1, cv)
            && water_depth_at(water_depths, grid, cu, cv) == 0
        {
            let dec = match spec.style {
                BuildStyle::Japanese => PlannedBlock::with_props(
                    "minecraft:pink_petals",
                    vec![("facing", grid.dir_front()), ("flower_amount", "3")],
                ),
                BuildStyle::Cottage | BuildStyle::Medieval => PlannedBlock::with_props(
                    "minecraft:wildflowers",
                    vec![("facing", grid.dir_front()), ("flower_amount", "3")],
                ),
                _ => PlannedBlock::with_props(
                    "minecraft:leaf_litter",
                    vec![("facing", grid.dir_front()), ("segment_amount", "3")],
                ),
            };
            set_uv(blocks, grid, cu, cy + 1, cv, dec);
        }
    }
}

fn sign_purpose_for_spec(spec: &BlueprintSpec) -> SignPurpose {
    match (spec.theme, spec.category) {
        (StructureTheme::Tavern, _) => SignPurpose::Tavern,
        (StructureTheme::WineryBakery, _) => SignPurpose::Bakery,
        (StructureTheme::Library | StructureTheme::Academy, _) => SignPurpose::Library,
        (StructureTheme::Apothecary, _) => SignPurpose::Apothecary,
        (StructureTheme::TrainStation | StructureTheme::RailwayRoundhouse, _) => SignPurpose::Station,
        (StructureTheme::ShipyardDock | StructureTheme::CanalLock, _) => SignPurpose::Harbor,
        (_, BuildCategory::Forge) => SignPurpose::Forge,
        (_, BuildCategory::Barn) => SignPurpose::FarmBarn,
        _ => SignPurpose::Waypost,
    }
}

/// Adds Living Interiors 2.0 exterior signage, facade banners, inverted-daylight streetlamps,
/// and optional yard livestock/golems/bees.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decorate_living_exteriors(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    best_door: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    adapt_terrain: bool,
    terrain_offsets: Option<&[i32]>,
    water_depths: Option<&[i32]>,
) -> LivingPlan {
    let mut living = LivingPlan::default();
    if spec.ruin_erosion >= 0.1 || (!spec.living_decor && !spec.spawn_npcs) {
        return living;
    }

    let ground_y = i32::from(spec.foundation_height);
    let terr_at_uv = |u: i32, v: i32| -> i32 {
        if adapt_terrain {
            terrain_rel_at(terrain_offsets, grid, u, v).clamp(-10, 10)
        } else {
            0
        }
    };
    let sign_purpose = sign_purpose_for_spec(spec);

    if spec.living_decor {
        // 1. Register any existing hanging shop/tavern/forge sign already placed on the facade.
        for (&pos, blk) in blocks.iter() {
            if blk.block_id.ends_with("_hanging_sign") || blk.block_id.ends_with("_wall_sign") {
                living.signs.push(PlannedSign {
                    pos,
                    purpose: sign_purpose,
                    custom_en: None,
                    custom_ru: None,
                });
            }
        }

        // 2. Ensure a readable facade wall sign & flanking exterior banners near main entrance.
        if let Some((du, dv)) = best_door {
            let fv = dv + 1;
            if grid.in_bounds(du, fv) && !is_fp(grid, fp, du, fv) {
                if living.signs.is_empty() {
                    let sign_id = format!("minecraft:{}_wall_sign", wood_prefix_for_palette(pal));
                    for side in [2, -2, 1, -1] {
                        let su = du + side;
                        if grid.in_bounds(su, fv)
                            && !is_fp(grid, fp, su, fv)
                            && get_uv(blocks, grid, su, ground_y + 2, dv).is_some_and(is_opaque_wall_block)
                            && get_uv(blocks, grid, su, ground_y + 2, fv).is_none_or(|b| b.block_id == "minecraft:air")
                        {
                            set_uv(
                                blocks,
                                grid,
                                su,
                                ground_y + 2,
                                fv,
                                PlannedBlock::with_props(
                                    sign_id,
                                    vec![("facing", grid.dir_front()), ("waterlogged", "false")],
                                ),
                            );
                            let [lx, lz] = grid.to_local_xz(su, fv);
                            living.signs.push(PlannedSign {
                                pos: [lx, ground_y + 2, lz],
                                purpose: sign_purpose,
                                custom_en: None,
                                custom_ru: None,
                            });
                            break;
                        }
                    }
                }

                if matches!(
                    spec.category,
                    BuildCategory::Castle | BuildCategory::Tower | BuildCategory::Temple | BuildCategory::Forge
                ) || matches!(
                    spec.theme,
                    StructureTheme::Tavern | StructureTheme::TownHall | StructureTheme::Academy
                ) {
                    let (b_style, pri, acc) = banner_theme_for_spec(spec);
                    let w_banner = format!("minecraft:{pri}_wall_banner");
                    for side in [-2, 2] {
                        let bu = du + side;
                        if grid.in_bounds(bu, fv)
                            && !is_fp(grid, fp, bu, fv)
                            && get_uv(blocks, grid, bu, ground_y + 3, dv).is_some_and(is_opaque_wall_block)
                            && get_uv(blocks, grid, bu, ground_y + 3, fv).is_none_or(|b| b.block_id == "minecraft:air")
                        {
                            set_uv(
                                blocks,
                                grid,
                                bu,
                                ground_y + 3,
                                fv,
                                PlannedBlock::with_props(w_banner.clone(), vec![("facing", grid.dir_front())]),
                            );
                            let [lx, lz] = grid.to_local_xz(bu, fv);
                            living.banners.push(PlannedBanner {
                                pos: [lx, ground_y + 3, lz],
                                style: b_style,
                                primary_color: pri,
                                accent_color: acc,
                            });
                        }
                    }
                }
            }

            // 3. Automated Night Streetlight (`daylight_detector[inverted=true]` + `redstone_lamp`) in spacious front/side yard.
            if !spec.on_stilts && grid.w >= 13 && grid.d >= 15 {
                let mut candidates: Vec<(i32, i32)> = Vec::new();
                for dv_off in [4, 3, 2, 5, 1, 6, -2] {
                    let lv = (dv + dv_off).clamp(1, grid.d - 2);
                    for side in [-3, 3, -4, 4, -5, 5, -2, 2, -6, 6] {
                        let lu = du + side;
                        if (lu - du).abs() >= 2 || (lv - dv).abs() >= 2 {
                            candidates.push((lu, lv));
                        }
                    }
                }
                for v in (1..=grid.d - 2).rev() {
                    for u in 1..=grid.w - 2 {
                        if (u - du).abs() >= 2 {
                            candidates.push((u, v));
                        }
                    }
                }
                for require_spaced in [true, false] {
                    let mut placed = false;
                    for &(lu, lv) in &candidates {
                        if !grid.in_bounds(lu, lv)
                            || is_fp(grid, fp, lu, lv)
                            || water_depth_at(water_depths, grid, lu, lv) > 0
                        {
                            continue;
                        }
                        let ty = terr_at_uv(lu, lv);
                        let near_other_post = require_spaced && (-1..=1).any(|dv_p| {
                            (-1..=1).any(|du_p| {
                                (1..=4).any(|dy| {
                                    get_uv(blocks, grid, lu + du_p, ty + dy, lv + dv_p).is_some_and(|b| {
                                        let id = b.block_id.as_str();
                                        id.ends_with("_wall")
                                            || id.ends_with("_fence")
                                            || is_lantern(id)
                                            || id == "minecraft:redstone_lamp"
                                            || id == "minecraft:daylight_detector"
                                    })
                                })
                            })
                        });
                        if near_other_post {
                            continue;
                        }
                        if (1..=5).all(|dy| !is_solid_or_occupied(blocks, grid, lu, ty + dy, lv)) {
                            anchor_yard_foundation(blocks, grid, lu, lv, ty, ty, pal, seed, adapt_terrain);
                            set_uv(
                                blocks,
                                grid,
                                lu,
                                ty + 1,
                                lv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_TRIM_WALL, seed, lu, ty + 1, lv)),
                            );
                            set_uv(
                                blocks,
                                grid,
                                lu,
                                ty + 2,
                                lv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, lu, ty + 2, lv)),
                            );
                            set_uv(
                                blocks,
                                grid,
                                lu,
                                ty + 3,
                                lv,
                                PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_FENCE, seed, lu, ty + 3, lv)),
                            );
                            set_uv(
                                blocks,
                                grid,
                                lu,
                                ty + 4,
                                lv,
                                PlannedBlock::with_props("minecraft:redstone_lamp", vec![("lit", "false")]),
                            );
                            set_uv(
                                blocks,
                                grid,
                                lu,
                                ty + 5,
                                lv,
                                PlannedBlock::with_props(
                                    "minecraft:daylight_detector",
                                    vec![("inverted", "true"), ("power", "0")],
                                ),
                            );
                            placed = true;
                            break;
                        }
                    }
                    if placed {
                        break;
                    }
                }
            }
        }
    }

    // 4. Optional Exterior Guards, Livestock & Pollinator Bees (`spawn_npcs`).
    if spec.spawn_npcs && !spec.on_stilts {
        let find_yard_spot = |prefer_front: bool| -> Option<(i32, i32, i32)> {
            let v_iter: Vec<i32> = if prefer_front {
                (1..grid.d - 1).rev().collect()
            } else {
                (1..grid.d - 1).collect()
            };
            for v in v_iter {
                for u in 1..(grid.w - 1) {
                    if is_fp(grid, fp, u, v) || water_depth_at(water_depths, grid, u, v) > 0 {
                        continue;
                    }
                    let ty = terr_at_uv(u, v);
                    if !is_solid_or_occupied(blocks, grid, u, ty + 1, v)
                        && !is_solid_or_occupied(blocks, grid, u, ty + 2, v)
                    {
                        return Some((u, ty + 1, v));
                    }
                }
            }
            None
        };

        if matches!(spec.category, BuildCategory::Barn) || matches!(spec.theme, StructureTheme::Windmill) {
            if let Some((u, y, v)) = find_yard_spot(false) {
                let [lx, lz] = grid.to_local_xz(u, v);
                living.entities.push(PlannedEntity {
                    pos: [lx, y, lz],
                    kind: LivingEntityKind::Cow,
                    facing: grid.facing,
                    detail: String::new(),
                    sub_detail: String::new(),
                    is_decor: false,
                });
            }
            if let Some((u, y, v)) = find_yard_spot(true) {
                let [lx, lz] = grid.to_local_xz(u, v);
                living.entities.push(PlannedEntity {
                    pos: [lx, y, lz],
                    kind: LivingEntityKind::Sheep,
                    facing: grid.facing,
                    detail: String::new(),
                    sub_detail: String::new(),
                    is_decor: false,
                });
            }
        } else if matches!(spec.category, BuildCategory::Castle | BuildCategory::Tower)
            || matches!(spec.theme, StructureTheme::TownHall)
        {
            if let Some((u, y, v)) = find_yard_spot(true) {
                let [lx, lz] = grid.to_local_xz(u, v);
                living.entities.push(PlannedEntity {
                    pos: [lx, y, lz],
                    kind: LivingEntityKind::IronGolem,
                    facing: grid.facing,
                    detail: String::new(),
                    sub_detail: String::new(),
                    is_decor: false,
                });
            }
        } else if (spec.courtyard_garden || matches!(spec.theme, StructureTheme::Greenhouse | StructureTheme::Apothecary))
            && let Some((u, y, v)) = find_yard_spot(false)
        {
            let [lx, lz] = grid.to_local_xz(u, v);
            living.entities.push(PlannedEntity {
                pos: [lx, y + 1, lz],
                kind: LivingEntityKind::Bee,
                facing: grid.facing,
                detail: String::new(),
                sub_detail: String::new(),
                is_decor: false,
            });
        }
    }

    living
}
