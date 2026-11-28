use std::collections::{BTreeMap, BTreeSet};

use crate::gen_common::{
    BannerStyle, LecternBookKind, LivingEntityKind, LivingPlan, LocalGrid, PlannedBanner,
    PlannedBlock, PlannedEntity, PlannedLectern, get_uv, is_fp, is_lantern, is_solid_or_occupied,
    make_beam_block_at, make_frame_block_at, make_slab, make_stair, make_trapdoor, make_wall_sconce,
    set_uv, style_carpet, style_pot,
};
use crate::model::{BuildCategory, BuildStyle, CardinalFacing, MaterialPalette};
use crate::noise::SplitMix64;
use crate::parser::{BlueprintSpec, StructureTheme};

fn shelf_id_for_palette(pal: &MaterialPalette) -> &'static str {
    let key = format!("{} {} {}", pal.door, pal.fence, pal.floor);
    if key.contains("cherry") {
        "minecraft:cherry_shelf"
    } else if key.contains("birch") || key.contains("bamboo") {
        "minecraft:birch_shelf"
    } else if key.contains("pale_oak") || key.contains("quartz") || key.contains("sandstone") {
        "minecraft:pale_oak_shelf"
    } else {
        "minecraft:dark_oak_shelf"
    }
}

fn bed_id_for_style(style: BuildStyle) -> &'static str {
    match style {
        BuildStyle::Modern | BuildStyle::Japanese => "minecraft:white_bed",
        BuildStyle::Gothic => "minecraft:purple_bed",
        BuildStyle::Cottage => "minecraft:green_bed",
        BuildStyle::Nordic => "minecraft:light_blue_bed",
        BuildStyle::Desert | BuildStyle::Steampunk => "minecraft:yellow_bed",
        BuildStyle::Medieval | BuildStyle::Classical | BuildStyle::Auto => "minecraft:red_bed",
    }
}

/// Checks whether `(u, v)` is strictly interior to `mask` (has all 4 cardinal neighbors in `mask`).
fn is_strict_interior(grid: LocalGrid, mask: &[bool], u: i32, v: i32) -> bool {
    is_fp(grid, mask, u, v)
        && is_fp(grid, mask, u - 1, v)
        && is_fp(grid, mask, u + 1, v)
        && is_fp(grid, mask, u, v - 1)
        && is_fp(grid, mask, u, v + 1)
}

/// Builds walkable straight stairs, spiral tower stairs, upper guardrails, and basement descent.
/// Returns `(reserved_uv_cells, stair_headroom_columns)` where each `(u, step_top_y, v)` guarantees
/// at least 3 blocks of unobstructed headroom above `step_top_y`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_staircases(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    upper_fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    upper_doors_uv: &[(i32, i32)],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    roof_base_y: i32,
    rng: &mut SplitMix64,
) -> (Vec<(i32, i32)>, Vec<(i32, i32, i32)>) {
    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    let mut stairwell_uv: Vec<(i32, i32)> = Vec::new();
    let mut stair_headroom: Vec<(i32, i32, i32)> = Vec::new();
    let ground_y = i32::from(spec.foundation_height);
    let mut basement_u_opt: Option<i32> = None;
    let mut basement_uv: BTreeSet<(i32, i32)> = BTreeSet::new();

    // Pre-compute straight multi-floor staircase column so compact basement ladder shafts never collide with stair runs.
    let rand_stair_right = rng.next_f64() < 0.5;
    let place_stair_right_pre = match best_door {
        Some((du, _)) => du < (b_u0 + b_u1) / 2,
        None => rand_stair_right,
    };
    let margin_in_pre = if (b_u1 - b_u0) >= 9 { 3 } else { 2 };
    let reserved_stair_u = if spec.floors >= 2 && spec.category != BuildCategory::Tower {
        Some(if place_stair_right_pre {
            (b_u1 - margin_in_pre).max(b_u0 + 2)
        } else {
            (b_u0 + margin_in_pre).min(b_u1 - 2)
        })
    } else {
        None
    };

    // Optional basement descent: spacious walkable stone staircase on wide houses, ladder shaft on compact plots.
    if spec.basement {
        let is_inner = |u: i32, v: i32| is_strict_interior(grid, fp, u, v);
        let wide_stair = if (b_u1 - b_u0) >= 7 && (b_v1 - b_v0) >= 8 {
            (b_v0 + 2..=b_v1 - 6)
                .flat_map(|v| (b_u0 + 3..=b_u1 - 3).map(move |u| (u, v)))
                .find(|&(u, v)| {
                    (0..=5).all(|step| is_inner(u, v + step))
                        && best_door.is_none_or(|(du, dv)| (u - du).abs() > 2 || v + 5 < dv)
                })
                .or_else(|| {
                    (b_v0 + 2..=b_v1 - 5)
                        .flat_map(|v| (b_u0 + 3..=b_u1 - 3).map(move |u| (u, v)))
                        .find(|&(u, v)| {
                            (0..=4).all(|step| is_inner(u, v + step))
                                && best_door.is_none_or(|(du, dv)| (u - du).abs() > 2 || v + 4 < dv)
                        })
                })
        } else {
            None
        };
        if let Some((bu, bv)) = wide_stair {
            basement_u_opt = Some(bu);
            // Keep top entry landing `(bu, bv - 1)` spacious & open.
            stairwell_uv.push((bu, bv - 1));
            basement_uv.insert((bu, bv - 1));
            stair_headroom.push((bu, ground_y, bv - 1));

            let max_s = (ground_y + 3).clamp(3, 6);
            for s in 0..=max_s {
                let sv = bv + s;
                if !is_fp(grid, fp, bu, sv) {
                    break;
                }
                let step_y = ground_y - s;
                if step_y < -3 {
                    break;
                }
                stairwell_uv.push((bu, sv));
                basement_uv.insert((bu, sv));
                stair_headroom.push((bu, step_y, sv));
                set_uv(blocks, grid, bu, -4, sv, PlannedBlock::simple(pal.foundation.clone()));
                for cy in (step_y + 1)..=(ground_y + 3) {
                    set_uv(blocks, grid, bu, cy, sv, PlannedBlock::simple("minecraft:air"));
                }
                set_uv(
                    blocks,
                    grid,
                    bu,
                    step_y,
                    sv,
                    make_stair("minecraft:cobblestone_stairs", grid.dir_back(), "bottom"),
                );
            }
            let landing_v = bv + max_s + 1;
            if is_inner(bu, landing_v) {
                stairwell_uv.push((bu, landing_v));
                basement_uv.insert((bu, landing_v));
                set_uv(blocks, grid, bu, -4, landing_v, PlannedBlock::simple(pal.foundation.clone()));
                for cy in -3..=0 {
                    set_uv(blocks, grid, bu, cy, landing_v, PlannedBlock::simple("minecraft:air"));
                }
                stair_headroom.push((bu, -4, landing_v));
            }
        } else {
            let avoids_main_stairs = |u: i32| reserved_stair_u != Some(u);
            let shaft = (b_v0 + 1..b_v1)
                .flat_map(|v| (b_u0 + 1..b_u1).map(move |u| (u, v)))
                .find(|&(u, v)| {
                    avoids_main_stairs(u)
                        && is_fp(grid, fp, u, v)
                        && is_fp(grid, fp, u, v - 1)
                        && !is_fp(grid, fp, u, v - 2)
                        && is_inner(u, v + 1)
                        && !is_solid_or_occupied(blocks, grid, u, ground_y + 1, v + 1)
                        && !is_solid_or_occupied(blocks, grid, u, ground_y + 2, v + 1)
                        && best_door.is_none_or(|(du, dv)| (u - du).abs() + (v - dv).abs() > 3)
                })
                .or_else(|| {
                    (b_v0 + 1..b_v1)
                        .flat_map(|v| (b_u0 + 1..b_u1).map(move |u| (u, v)))
                        .find(|&(u, v)| {
                            avoids_main_stairs(u)
                                && is_inner(u, v)
                                && is_inner(u, v + 1)
                                && !is_solid_or_occupied(blocks, grid, u, ground_y + 1, v + 1)
                                && !is_solid_or_occupied(blocks, grid, u, ground_y + 2, v + 1)
                                && best_door.is_none_or(|(du, dv)| (u - du).abs() + (v - dv).abs() > 3)
                        })
                })
                .or_else(|| {
                    (b_v0 + 1..b_v1)
                        .flat_map(|v| (b_u0 + 1..b_u1).map(move |u| (u, v)))
                        .find(|&(u, v)| {
                            is_inner(u, v)
                                && is_inner(u, v + 1)
                                && !is_solid_or_occupied(blocks, grid, u, ground_y + 1, v + 1)
                                && !is_solid_or_occupied(blocks, grid, u, ground_y + 2, v + 1)
                                && best_door.is_none_or(|(du, dv)| (u - du).abs() + (v - dv).abs() > 3)
                        })
                });
            if let Some((bu, bv)) = shaft {
                stairwell_uv.push((bu, bv));
                stairwell_uv.push((bu, bv + 1));
                basement_uv.insert((bu, bv));
                basement_uv.insert((bu, bv + 1));
                stair_headroom.push((bu, ground_y, bv));
                stair_headroom.push((bu, ground_y, bv + 1));
                if is_inner(bu, bv - 1) {
                    // Solid masonry pier behind ladder shaft inside basement so ladder is never floating in air.
                    for py in -3..ground_y {
                        set_uv(blocks, grid, bu, py, bv - 1, PlannedBlock::simple(pal.foundation.clone()));
                    }
                }
                set_uv(
                    blocks,
                    grid,
                    bu,
                    ground_y,
                    bv,
                    make_trapdoor(&pal.trapdoor, grid.dir_front(), "top", true),
                );
                for cy in (ground_y + 1)..=(ground_y + 3) {
                    set_uv(blocks, grid, bu, cy, bv, PlannedBlock::simple("minecraft:air"));
                    if cy <= ground_y + 2 {
                        set_uv(blocks, grid, bu, cy, bv + 1, PlannedBlock::simple("minecraft:air"));
                    }
                }
                for ly in -3..ground_y {
                    set_uv(
                        blocks,
                        grid,
                        bu,
                        ly,
                        bv,
                        PlannedBlock::with_props("minecraft:ladder", vec![("facing", grid.dir_front())]),
                    );
                    if ly < 0 {
                        set_uv(blocks, grid, bu, ly, bv + 1, PlannedBlock::simple("minecraft:air"));
                    }
                }
            }
        }
    }

    if spec.floors <= 1 || matches!(spec.category, BuildCategory::Pavilion | BuildCategory::Bridge) {
        return (stairwell_uv, stair_headroom);
    }

    // Tower spiral stairs with full 3x3 diagonal corner turning headroom.
    if spec.category == BuildCategory::Tower && (b_u1 - b_u0) >= 4 && (b_v1 - b_v0) >= 4 {
        let cu = (b_u0 + b_u1) / 2;
        let cv = (b_v0 + b_v1) / 2;
        let ring: [(i32, i32, i32, i32); 4] = [
            (cu + 1, cv, 0, -1),
            (cu, cv - 1, -1, 0),
            (cu - 1, cv, 0, 1),
            (cu, cv + 1, 1, 0),
        ];
        if ring
            .iter()
            .all(|&(u, v, _, _)| is_fp(grid, fp, u, v) && is_fp(grid, upper_fp, u, v))
        {
            let steps = i32::from(spec.floor_height);
            // Keep ground-floor entry diagonal `(cu + 1, cv + 1)` open to step onto `s = 0`.
            let entry_cu = cu + 1;
            let entry_cv = cv + 1;
            if is_fp(grid, fp, entry_cu, entry_cv) {
                stairwell_uv.push((entry_cu, entry_cv));
                stair_headroom.push((entry_cu, ground_y, entry_cv));
                set_uv(blocks, grid, entry_cu, ground_y, entry_cv, PlannedBlock::simple(pal.floor.clone()));
                for clear_y in (ground_y + 1)..=(ground_y + (steps - 1).clamp(2, 3)) {
                    set_uv(blocks, grid, entry_cu, clear_y, entry_cv, PlannedBlock::simple("minecraft:air"));
                }
            }
            for f in 0..(i32::from(spec.floors) - 1) {
                let floor_y = ground_y + f * steps;
                let next_floor_y = floor_y + steps;
                for s in 0..steps {
                    let (su, sv, fdu, fdv) = ring[(s as usize) % 4];
                    let sy = floor_y + 1 + s;
                    stairwell_uv.push((su, sv));
                    stair_headroom.push((su, sy, sv));
                    set_uv(blocks, grid, cu, sy, cv, make_frame_block_at(pal, "y", seed, cu, sy, cv));
                    set_uv(
                        blocks,
                        grid,
                        su,
                        sy,
                        sv,
                        make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, su, sy, sv), grid.uv_to_mc_dir(fdu, fdv), "bottom"),
                    );
                    for clear_y in (sy + 1)..=(sy + 3).max(next_floor_y + 2) {
                        set_uv(blocks, grid, su, clear_y, sv, PlannedBlock::simple("minecraft:air"));
                    }
                    // Place flush corner landing at `y = sy` so diagonal turns require at most a 1-block step.
                    let (nu, nv, _, _) = ring[((s + 1) as usize) % 4];
                    let diag_u = su + nu - cu;
                    let diag_v = sv + nv - cv;
                    if is_fp(grid, fp, diag_u, diag_v) {
                        stairwell_uv.push((diag_u, diag_v));
                        set_uv(
                            blocks,
                            grid,
                            diag_u,
                            sy,
                            diag_v,
                            PlannedBlock::simple(pal.floor_upper.clone()),
                        );
                        let head_h = if steps <= 3 { 2 } else { 3 };
                        for clear_y in (sy + 1)..=(sy + head_h) {
                            set_uv(blocks, grid, diag_u, clear_y, diag_v, PlannedBlock::simple("minecraft:air"));
                        }
                        if steps >= 4 {
                            stair_headroom.push((diag_u, sy, diag_v));
                        }
                    }
                }
            }
            return (stairwell_uv, stair_headroom);
        }
    }

    // Standard multi-floor staircase solver:
    // Tries preferred straight flight first, parallel switchback flights on multi-story builds,
    // general orthogonal straight runs across interior cells, and guaranteed wall/pillar ladder fallback.
    let place_stair_right = match (best_door, basement_u_opt) {
        (_, Some(bu)) => bu < (b_u0 + b_u1) / 2,
        (Some((du, _)), None) => du < (b_u0 + b_u1) / 2,
        _ => rand_stair_right,
    };
    let margin_in = if (b_u1 - b_u0) >= 9 { 3 } else { 2 };
    let stair_u = if place_stair_right {
        (b_u1 - margin_in).max(b_u0 + 2)
    } else {
        (b_u0 + margin_in).min(b_u1 - 2)
    };
    let stair_v0 = b_v0 + 2;
    let steps = i32::from(spec.floor_height);
    let mut prev_pit_uv: BTreeSet<(i32, i32)> = BTreeSet::new();
    let mut last_flight: Option<(i32, i32, i32, i32)> = None; // (start_u, start_v, du, dv)

    let avoids_doors = |u: i32, v: i32, f: i32| -> bool {
        let ok_ground = f > 0
            || best_door.is_none_or(|(du, dv)| (u - du).abs() + (v - dv).abs() > 1);
        let ok_upper = !upper_doors_uv
            .iter()
            .any(|&(udu, udv)| (u - udu).abs() + (v - udv).abs() <= 1);
        ok_ground && ok_upper
    };

    for f in 0..(i32::from(spec.floors) - 1) {
        let floor_y = ground_y + f * steps;
        let next_floor_y = floor_y + steps;
        let cur_mask = if f == 0 { fp } else { upper_fp };

        // Candidate list: (start_u, start_v, du, dv)
        let mut candidates: Vec<(i32, i32, i32, i32)> = Vec::new();
        if f == 0 {
            candidates.push((stair_u, stair_v0, 0, 1));
        } else if let Some((ps_u, ps_v, p_du, p_dv)) = last_flight {
            // Switchback parallel flight right alongside the previous flight's exit landing.
            let ortho = if p_du == 0 {
                let pref = if ps_u <= (b_u0 + b_u1) / 2 { 1 } else { -1 };
                [(pref, 0), (-pref, 0)]
            } else {
                let pref = if ps_v <= (b_v0 + b_v1) / 2 { 1 } else { -1 };
                [(0, pref), (0, -pref)]
            };
            let prev_end_u = ps_u + (steps - 1) * p_du;
            let prev_end_v = ps_v + (steps - 1) * p_dv;
            for (ou, ov) in ortho {
                candidates.push((prev_end_u + ou, prev_end_v + ov, -p_du, -p_dv));
            }
        }
        // Exhaustive orthogonal interior runs (`+v`, `-v`, `+u`, `-u`), ordered from preferred side inward.
        let mut u_order: Vec<i32> = (b_u0 + 1..b_u1).collect();
        u_order.sort_by_key(|&u| (u - stair_u).abs());
        let mut v_order: Vec<i32> = (b_v0 + 1..b_v1).collect();
        v_order.sort_by_key(|&v| (v - stair_v0).abs());
        for &u in &u_order {
            for &v in &v_order {
                for (du, dv) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    candidates.push((u, v, du, dv));
                }
            }
        }

        let valid_flight = candidates.into_iter().find(|&(su, sv, du, dv)| {
            let entry_u = su - du;
            let entry_v = sv - dv;
            let top_u = su + (steps - 1) * du;
            let top_v = sv + (steps - 1) * dv;
            let exit_u = su + steps * du;
            let exit_v = sv + steps * dv;
            if !is_strict_interior(grid, cur_mask, entry_u, entry_v)
                || !is_strict_interior(grid, upper_fp, exit_u, exit_v)
                || prev_pit_uv.contains(&(entry_u, entry_v))
                || basement_uv.contains(&(entry_u, entry_v))
                || prev_pit_uv.contains(&(exit_u, exit_v))
                || basement_uv.contains(&(exit_u, exit_v))
                || !avoids_doors(entry_u, entry_v, f)
                || !avoids_doors(exit_u, exit_v, f)
            {
                return false;
            }
            let entry_has_room = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(ou, ov)| {
                let nu = entry_u + ou;
                let nv = entry_v + ov;
                (nu, nv) != (su, sv)
                    && is_strict_interior(grid, cur_mask, nu, nv)
                    && !prev_pit_uv.contains(&(nu, nv))
                    && !basement_uv.contains(&(nu, nv))
            });
            let exit_has_room = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(ou, ov)| {
                let nu = exit_u + ou;
                let nv = exit_v + ov;
                (nu, nv) != (top_u, top_v)
                    && is_strict_interior(grid, upper_fp, nu, nv)
                    && !prev_pit_uv.contains(&(nu, nv))
                    && !basement_uv.contains(&(nu, nv))
            });
            if !entry_has_room || !exit_has_room {
                return false;
            }
            (0..steps).all(|s| {
                let cu = su + s * du;
                let cv = sv + s * dv;
                is_strict_interior(grid, cur_mask, cu, cv)
                    && is_strict_interior(grid, upper_fp, cu, cv)
                    && !prev_pit_uv.contains(&(cu, cv))
                    && !basement_uv.contains(&(cu, cv))
                    && !stairwell_uv.contains(&(cu, cv))
                    && avoids_doors(cu, cv, f)
            })
        });

        if let Some((su, sv, du, dv)) = valid_flight {
            let entry_u = su - du;
            let entry_v = sv - dv;
            let exit_u = su + steps * du;
            let exit_v = sv + steps * dv;
            let rail_du = if du == 0 {
                if su > (b_u0 + b_u1) / 2 { -1 } else { 1 }
            } else {
                0
            };
            let rail_dv = if dv == 0 {
                if sv > (b_v0 + b_v1) / 2 { -1 } else { 1 }
            } else {
                0
            };
            let stair_face = grid.uv_to_mc_dir(du, dv);
            let back_face = grid.uv_to_mc_dir(-du, -dv);

            stairwell_uv.push((entry_u, entry_v));
            stair_headroom.push((entry_u, floor_y, entry_v));
            set_uv(
                blocks,
                grid,
                entry_u,
                floor_y,
                entry_v,
                PlannedBlock::simple(if f == 0 {
                    pal.floor.clone()
                } else {
                    pal.floor_upper.clone()
                }),
            );
            for clear_y in (floor_y + 1)..=(floor_y + 3) {
                set_uv(blocks, grid, entry_u, clear_y, entry_v, PlannedBlock::simple("minecraft:air"));
            }

            for s in 0..steps {
                let cu = su + s * du;
                let cv = sv + s * dv;
                let sy = floor_y + 1 + s;
                stairwell_uv.push((cu, cv));
                prev_pit_uv.insert((cu, cv));
                stair_headroom.push((cu, sy, cv));
                set_uv(
                    blocks,
                    grid,
                    cu,
                    sy,
                    cv,
                    make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, cu, sy, cv), stair_face, "bottom"),
                );
                if s >= 1 && sy - 1 > floor_y {
                    set_uv(
                        blocks,
                        grid,
                        cu,
                        sy - 1,
                        cv,
                        make_stair(&pal.pick_stair(MaterialPalette::SLOT_STAIR_BLOCK, seed, cu, sy - 1, cv), back_face, "top"),
                    );
                }
                for clear_y in (sy + 1)..=(sy + 3).max(next_floor_y + 2) {
                    set_uv(blocks, grid, cu, clear_y, cv, PlannedBlock::simple("minecraft:air"));
                }
                let ru = cu + rail_du;
                let rv = cv + rail_dv;
                if s + 1 < steps
                    && is_strict_interior(grid, upper_fp, ru, rv)
                    && next_floor_y < roof_base_y
                    && !stairwell_uv.contains(&(ru, rv))
                    && !prev_pit_uv.contains(&(ru, rv))
                    && !upper_doors_uv.contains(&(ru, rv))
                    && !is_solid_or_occupied(blocks, grid, ru, next_floor_y + 1, rv)
                {
                    set_uv(
                        blocks,
                        grid,
                        ru,
                        next_floor_y + 1,
                        rv,
                        PlannedBlock::simple(pal.fence.clone()),
                    );
                }
            }
            let r0_u = su + rail_du;
            let r0_v = sv + rail_dv;
            if is_strict_interior(grid, cur_mask, r0_u, r0_v)
                && !stairwell_uv.contains(&(r0_u, r0_v))
                && !upper_doors_uv.contains(&(r0_u, r0_v))
                && best_door.is_none_or(|(d_u, d_v)| (r0_u - d_u).abs() + (r0_v - d_v).abs() > 1)
                && !is_solid_or_occupied(blocks, grid, r0_u, floor_y + 1, r0_v)
            {
                set_uv(
                    blocks,
                    grid,
                    r0_u,
                    floor_y + 1,
                    r0_v,
                    PlannedBlock::simple(pal.fence.clone()),
                );
                if floor_y + 2 < next_floor_y
                    && !is_solid_or_occupied(blocks, grid, r0_u, floor_y + 2, r0_v)
                {
                    set_uv(
                        blocks,
                        grid,
                        r0_u,
                        floor_y + 2,
                        r0_v,
                        PlannedBlock::with_props(
                            "minecraft:candle",
                            vec![("candles", "1"), ("lit", "true"), ("waterlogged", "false")],
                        ),
                    );
                }
            }

            stairwell_uv.push((exit_u, exit_v));
            set_uv(blocks, grid, exit_u, next_floor_y, exit_v, PlannedBlock::simple(pal.floor_upper.clone()));
            stair_headroom.push((exit_u, next_floor_y, exit_v));
            for clear_y in (next_floor_y + 1)..=(next_floor_y + 3) {
                set_uv(blocks, grid, exit_u, clear_y, exit_v, PlannedBlock::simple("minecraft:air"));
            }
            last_flight = Some((su, sv, du, dv));
            continue;
        }

        // Guaranteed Ladder Fallback:
        // Pass 1: find an interior cell adjacent to a solid perimeter wall (any cardinal side), with open interior exit.
        // Pass 2: if perimeter is irregular/windowed/doored everywhere, place an interior frame pillar backing a ladder.
        let mut ladder_choice: Option<(i32, i32, i32, i32, bool)> = None; // (lu, lv, bdu, bdv, needs_pillar)
        for needs_pillar in [false, true] {
            if ladder_choice.is_some() {
                break;
            }
            for v in (b_v0 + 1)..b_v1 {
                if ladder_choice.is_some() {
                    break;
                }
                for u in (b_u0 + 1)..b_u1 {
                    if !is_strict_interior(grid, cur_mask, u, v)
                        || !is_strict_interior(grid, upper_fp, u, v)
                        || stairwell_uv.contains(&(u, v))
                        || prev_pit_uv.contains(&(u, v))
                        || basement_uv.contains(&(u, v))
                        || !avoids_doors(u, v, f)
                    {
                        continue;
                    }
                    // Prefer attaching to `-v` rear wall, then sides, then `+v`.
                    for (bdu, bdv) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
                        let bu = u + bdu;
                        let bv = v + bdv;
                        let exu = u - bdu;
                        let exv = v - bdv;
                        if !is_fp(grid, cur_mask, bu, bv)
                            || !is_fp(grid, upper_fp, bu, bv)
                            || !is_strict_interior(grid, cur_mask, exu, exv)
                            || !is_strict_interior(grid, upper_fp, exu, exv)
                            || stairwell_uv.contains(&(exu, exv))
                            || prev_pit_uv.contains(&(exu, exv))
                            || !avoids_doors(exu, exv, f)
                        {
                            continue;
                        }
                        if best_door == Some((bu, bv))
                            || upper_doors_uv.contains(&(bu, bv))
                        {
                            continue;
                        }
                        let is_perimeter_wall = !is_strict_interior(grid, cur_mask, bu, bv)
                            && !is_strict_interior(grid, upper_fp, bu, bv);
                        if (!needs_pillar && is_perimeter_wall)
                            || (needs_pillar && !prev_pit_uv.contains(&(bu, bv)) && !basement_uv.contains(&(bu, bv)))
                        {
                            ladder_choice = Some((u, v, bdu, bdv, needs_pillar));
                            break;
                        }
                    }
                    if ladder_choice.is_some() {
                        break;
                    }
                }
            }
        }

        if let Some((lu, lv, bdu, bdv, _needs_pillar)) = ladder_choice {
            let bu = lu + bdu;
            let bv = lv + bdv;
            let exu = lu - bdu;
            let exv = lv - bdv;
            let lad_face = grid.uv_to_mc_dir(-bdu, -bdv);
            stairwell_uv.push((lu, lv));
            stairwell_uv.push((exu, exv));
            stairwell_uv.push((bu, bv));
            prev_pit_uv.insert((lu, lv));
            stair_headroom.push((lu, floor_y, lv));
            stair_headroom.push((lu, next_floor_y, lv));
            stair_headroom.push((exu, floor_y, exv));
            stair_headroom.push((exu, next_floor_y, exv));
            set_uv(
                blocks,
                grid,
                lu,
                floor_y,
                lv,
                PlannedBlock::simple(if f == 0 {
                    pal.floor.clone()
                } else {
                    pal.floor_upper.clone()
                }),
            );
            set_uv(
                blocks,
                grid,
                exu,
                floor_y,
                exv,
                PlannedBlock::simple(if f == 0 {
                    pal.floor.clone()
                } else {
                    pal.floor_upper.clone()
                }),
            );
            // Solid wall/pillar backing behind the entire ladder run so windows never detach the ladder.
            for ly in (floor_y + 1)..=next_floor_y {
                set_uv(blocks, grid, bu, ly, bv, make_frame_block_at(pal, "y", seed, bu, ly, bv));
                set_uv(
                    blocks,
                    grid,
                    lu,
                    ly,
                    lv,
                    PlannedBlock::with_props("minecraft:ladder", vec![("facing", lad_face)]),
                );
            }
            set_uv(blocks, grid, exu, next_floor_y, exv, PlannedBlock::simple(pal.floor_upper.clone()));
            for clear_y in (floor_y + 1)..=(floor_y + 3) {
                set_uv(blocks, grid, exu, clear_y, exv, PlannedBlock::simple("minecraft:air"));
            }
            for clear_y in (next_floor_y + 1)..=(next_floor_y + 3) {
                set_uv(blocks, grid, lu, clear_y, lv, PlannedBlock::simple("minecraft:air"));
                set_uv(blocks, grid, exu, clear_y, exv, PlannedBlock::simple("minecraft:air"));
            }
        }
    }

    (stairwell_uv, stair_headroom)
}

/// Builds inward-facing stone fireplace hearth, chimney flue, and smoking campfire cap.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_fireplace_and_chimney(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    stairwell_uv: &[(i32, i32)],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    max_placed_roof_y: i32,
    height: u16,
    rng: &mut SplitMix64,
) -> Option<(i32, i32)> {
    if !spec.chimney {
        return None;
    }
    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    let candidates = [
        (b_u1 - 2, b_v0 + 1, 0, 1),
        (b_u0 + 2, b_v0 + 1, 0, 1),
        (b_u0 + 1, (b_v0 + b_v1) / 2, 1, 0),
        (b_u1 - 1, (b_v0 + b_v1) / 2, -1, 0),
    ];
    let idx0 = rng.range_i32(0, 3) as usize;
    let (cu, cv, idu, idv) = (0..4)
        .map(|k| candidates[(idx0 + k) % 4])
        .find(|&(cu, cv, idu, idv)| {
            is_fp(grid, fp, cu, cv)
                && !stairwell_uv.iter().any(|&(su, sv)| {
                    (su - cu).abs() + (sv - cv).abs() <= 1
                        || (su == cu + idu && sv == cv + idv)
                })
                && best_door.is_none_or(|(du, dv)| (cu - du).abs() + (cv - dv).abs() > 2)
        })?;

    let top_y = (max_placed_roof_y + rng.range_i32(1, 2)).min(i32::from(height) - 2);
    let base_y = i32::from(spec.foundation_height);
    for y in base_y..=top_y {
        set_uv(
            blocks,
            grid,
            cu,
            y,
            cv,
            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_CHIMNEY, seed, cu, y, cv)),
        );
    }

    // Place campfire hearth visible toward the room interior!
    let hu = if is_fp(grid, fp, cu + idu, cv + idv) {
        cu + idu
    } else {
        cu
    };
    let hv = if is_fp(grid, fp, cu + idu, cv + idv) {
        cv + idv
    } else {
        cv
    };
    let face_room = grid.uv_to_mc_dir(idu, idv);
    set_uv(
        blocks,
        grid,
        hu,
        base_y + 1,
        hv,
        PlannedBlock::with_props(
            if spec.style == BuildStyle::Gothic {
                "minecraft:soul_campfire"
            } else {
                "minecraft:campfire"
            },
            vec![("lit", "true"), ("signal_fire", "false"), ("facing", face_room)],
        ),
    );
    set_uv(
        blocks,
        grid,
        hu,
        base_y + 2,
        hv,
        make_stair(&pal.roof_stairs, grid.uv_to_mc_dir(-idu, -idv), "top"),
    );
    if is_fp(grid, fp, cu, cv) && base_y + 3 < i32::from(height) {
        set_uv(
            blocks,
            grid,
            cu,
            base_y + 3,
            cv,
            make_trapdoor(&pal.trapdoor, face_room, "bottom", true),
        );
    }

    if top_y + 1 < i32::from(height) {
        // Hay block tucked inside trapdoor collar boosts rising chimney smoke plume!
        set_uv(blocks, grid, cu, top_y, cv, PlannedBlock::simple("minecraft:hay_block"));
        set_uv(
            blocks,
            grid,
            cu,
            top_y + 1,
            cv,
            PlannedBlock::with_props(
                "minecraft:campfire",
                vec![("lit", "true"), ("signal_fire", "true"), ("facing", grid.dir_front())],
            ),
        );
        for (tdu, tdv) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            if grid.in_bounds(cu + tdu, cv + tdv) {
                set_uv(
                    blocks,
                    grid,
                    cu + tdu,
                    top_y + 1,
                    cv + tdv,
                    make_trapdoor(&pal.trapdoor, grid.uv_to_mc_dir(tdu, tdv), "bottom", true),
                );
            }
        }
    }
    Some((cu, cv))
}

/// Generates ceiling chandeliers, arched room partitions, themed furniture zones, and bedrooms.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_interior_zoning(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    tall_fp_opt: Option<&[bool]>,
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    stairwell_uv: &[(i32, i32)],
    upper_doors_uv: &[(i32, i32)],
    chimney_uv: Option<(i32, i32)>,
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
    rng: &mut SplitMix64,
) {
    if !spec.furnished
        || spec.ruin_erosion >= 0.1
        || (spec.category == BuildCategory::Pavilion && spec.theme != StructureTheme::Greenhouse)
    {
        return;
    }

    let [b_u0, b_v0, b_u1, b_v1] = bounds;
    let interior_cells: BTreeSet<(i32, i32)> = (b_v0 + 1..b_v1)
        .flat_map(|v| (b_u0 + 1..b_u1).map(move |u| (u, v)))
        .filter(|&(u, v)| {
            is_fp(grid, fp, u, v)
                && is_fp(grid, fp, u - 1, v)
                && is_fp(grid, fp, u + 1, v)
                && is_fp(grid, fp, u, v - 1)
                && is_fp(grid, fp, u, v + 1)
        })
        .collect();
    let upper_fp = tall_fp_opt.unwrap_or(fp);
    let upper_cells: BTreeSet<(i32, i32)> = (0..grid.d)
        .flat_map(|v| (0..grid.w).map(move |u| (u, v)))
        .filter(|&(u, v)| {
            is_fp(grid, upper_fp, u, v)
                && is_fp(grid, upper_fp, u - 1, v)
                && is_fp(grid, upper_fp, u + 1, v)
                && is_fp(grid, upper_fp, u, v - 1)
                && is_fp(grid, upper_fp, u, v + 1)
        })
        .collect();

    let is_clear_prop_spot = |u: i32, v: i32| -> bool {
        if !interior_cells.contains(&(u, v)) {
            return false;
        }
        if stairwell_uv.contains(&(u, v))
            || stairwell_uv
                .iter()
                .any(|&(su, sv)| (su - u).abs() <= 1 && (sv - v).abs() <= 1)
        {
            return false;
        }
        if chimney_uv == Some((u, v)) {
            return false;
        }
        if let Some((du, dv)) = best_door
            && (du - u).abs() <= 2
            && (dv - v).abs() <= 2
        {
            return false;
        }
        true
    };

    let beam_axis = if matches!(grid.uv_to_mc_dir(1, 0), "east" | "west") {
        "x"
    } else {
        "z"
    };
    let effective_sconce = if !pal.light_accent.is_empty() {
        pal.light_accent.as_str()
    } else if matches!(spec.style, BuildStyle::Gothic | BuildStyle::Japanese) {
        "minecraft:soul_torch"
    } else {
        "minecraft:torch"
    };

    // Chandeliers on `iron_chain`, exposed ceiling rafters, and warm perimeter wall sconces.
    for f in 0..i32::from(spec.floors) {
        let floor_cells = if f == 0 { &interior_cells } else { &upper_cells };
        let floor_fp = if f == 0 { fp } else { upper_fp };
        let floor_y = i32::from(spec.foundation_height) + f * i32::from(spec.floor_height);
        let ceil_y = floor_y + i32::from(spec.floor_height) - 1;
        let cu = (b_u0 + b_u1) / 2;
        let cv = (b_v0 + b_v1) / 2;
        if floor_cells.contains(&(cu, cv))
            && ceil_y > floor_y + 2
            && !stairwell_uv.contains(&(cu, cv))
            && !is_solid_or_occupied(blocks, grid, cu, ceil_y, cv)
        {
            let light_id = pal.pick(MaterialPalette::SLOT_LIGHT, seed, cu, ceil_y, cv);
            let wide_hall = (b_u1 - b_u0) >= 9 && (b_v1 - b_v0) >= 9 && ceil_y >= floor_y + 5;
            if wide_hall && is_lantern(&light_id) {
                set_uv(
                    blocks,
                    grid,
                    cu,
                    ceil_y,
                    cv,
                    PlannedBlock::with_props("minecraft:iron_chain", vec![("axis", "y")]),
                );
                if !is_solid_or_occupied(blocks, grid, cu, ceil_y - 1, cv) {
                    set_uv(
                        blocks,
                        grid,
                        cu,
                        ceil_y - 1,
                        cv,
                        PlannedBlock::simple(pal.fence.clone()),
                    );
                }
                for &(du, dv) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let au = cu + du;
                    let av = cv + dv;
                    if floor_cells.contains(&(au, av))
                        && !stairwell_uv.contains(&(au, av))
                        && !is_solid_or_occupied(blocks, grid, au, ceil_y - 1, av)
                    {
                        set_uv(
                            blocks,
                            grid,
                            au,
                            ceil_y - 1,
                            av,
                            PlannedBlock::with_props(light_id.clone(), vec![("hanging", "true")]),
                        );
                    }
                }
            } else if spec.floor_height >= 5
                && is_lantern(&light_id)
                && !is_solid_or_occupied(blocks, grid, cu, ceil_y - 1, cv)
            {
                set_uv(
                    blocks,
                    grid,
                    cu,
                    ceil_y,
                    cv,
                    PlannedBlock::with_props("minecraft:iron_chain", vec![("axis", "y")]),
                );
                set_uv(
                    blocks,
                    grid,
                    cu,
                    ceil_y - 1,
                    cv,
                    PlannedBlock::with_props(light_id, vec![("hanging", "true")]),
                );
            } else {
                let light_blk = if is_lantern(&light_id) {
                    PlannedBlock::with_props(light_id, vec![("hanging", "true")])
                } else {
                    PlannedBlock::simple(light_id)
                };
                set_uv(blocks, grid, cu, ceil_y, cv, light_blk);
            }
        }

        if spec.floor_height >= 5
            && !matches!(spec.style, BuildStyle::Modern | BuildStyle::Desert)
            && spec.theme != StructureTheme::Greenhouse
            && ceil_y > floor_y + 3
        {
            for rv in (b_v0 + 2)..=(b_v1 - 2) {
                if (rv - b_v0) % 2 != 0 {
                    continue;
                }
                for ru in (b_u0 + 1)..b_u1 {
                    if floor_cells.contains(&(ru, rv))
                        && !(ru == cu && rv == cv)
                        && !stairwell_uv.contains(&(ru, rv))
                        && !is_solid_or_occupied(blocks, grid, ru, ceil_y, rv)
                    {
                        set_uv(blocks, grid, ru, ceil_y, rv, make_beam_block_at(pal, beam_axis, seed, ru, ceil_y, rv));
                    }
                }
            }
        }

        let sconce_y = (floor_y + 3).min(ceil_y - 1);
        if sconce_y > floor_y + 1 {
            let mut placed_sconces = 0;
            for &(u, v) in floor_cells {
                if placed_sconces >= 4
                    || (u + v) % 4 != 0
                    || stairwell_uv.contains(&(u, v))
                    || upper_doors_uv
                        .iter()
                        .any(|&(du, dv)| (du - u).abs() + (dv - v).abs() <= 1)
                    || best_door.is_some_and(|(du, dv)| (du - u).abs() + (dv - v).abs() <= 1)
                {
                    continue;
                }
                if !is_solid_or_occupied(blocks, grid, u, floor_y, v)
                    || is_solid_or_occupied(blocks, grid, u, sconce_y, v)
                {
                    continue;
                }
                let candidates = [
                    (u, v - 1, grid.dir_front()),
                    (u - 1, v, grid.dir_right()),
                    (u + 1, v, grid.dir_left()),
                ];
                for (wu, wv, face) in candidates {
                    if !floor_cells.contains(&(wu, wv)) && is_fp(grid, floor_fp, wu, wv) {
                        let solid_wall = get_uv(blocks, grid, wu, sconce_y, wv).is_some_and(|b| {
                            let bid = b.block_id.as_str();
                            bid != "minecraft:air"
                                && !bid.contains("glass")
                                && !bid.ends_with("_door")
                                && !bid.ends_with("_trapdoor")
                                && !bid.ends_with("_stairs")
                                && !bid.ends_with("_slab")
                                && !bid.ends_with("_fence")
                                && bid != "minecraft:iron_bars"
                        });
                        if solid_wall {
                            let sconce_id = if !pal.light_accent.is_empty() {
                                pal.pick(MaterialPalette::SLOT_LIGHT_ACCENT, seed, u, sconce_y, v)
                            } else {
                                effective_sconce.to_owned()
                            };
                            set_uv(
                                blocks,
                                grid,
                                u,
                                sconce_y,
                                v,
                                make_wall_sconce(&sconce_id, face),
                            );
                            placed_sconces += 1;
                            break;
                        }
                    }
                }
            }
        }
    }

    let ground_y = i32::from(spec.foundation_height);

    // Room partition walls on ground floor (2-3 rooms with open interior doors!) cleanly avoiding stairs & exterior doors.
    let mut split_u_opt = None;
    let mut split_v_opt = None;
    let mut door_clearance_uv: Vec<(i32, i32)> = Vec::new();
    let check_partition_safe = |u: i32, v: i32| -> bool {
        !stairwell_uv
            .iter()
            .any(|&(su, sv)| (su - u).abs() <= 1 && (sv - v).abs() <= 1)
            && best_door.is_none_or(|(du, dv)| (du - u).abs() > 2 || (dv - v).abs() > 2)
    };
    let is_walk_clear = |u: i32, v: i32| -> bool {
        !stairwell_uv.contains(&(u, v))
            && chimney_uv != Some((u, v))
            && best_door != Some((u, v))
    };
    let find_partition_door_v = |blocks: &BTreeMap<[i32; 3], PlannedBlock>,
                                 u: i32,
                                 v_lo: i32,
                                 v_hi: i32,
                                 pref_v: i32,
                                 floor_y: i32,
                                 cells: &BTreeSet<(i32, i32)>|
     -> Option<i32> {
        let mut candidates = vec![pref_v];
        for delta in 1..=((v_hi - v_lo) / 2 + 2) {
            candidates.push(pref_v - delta);
            candidates.push(pref_v + delta);
        }
        candidates.into_iter().find(|&dv| {
            dv > v_lo
                && dv < v_hi
                && cells.contains(&(u, dv - 1))
                && cells.contains(&(u, dv))
                && cells.contains(&(u, dv + 1))
                && cells.contains(&(u - 1, dv))
                && cells.contains(&(u + 1, dv))
                && is_solid_or_occupied(blocks, grid, u - 1, floor_y, dv)
                && is_solid_or_occupied(blocks, grid, u + 1, floor_y, dv)
                && chimney_uv != Some((u, dv - 1))
                && chimney_uv != Some((u, dv))
                && chimney_uv != Some((u, dv + 1))
                && check_partition_safe(u, dv - 1)
                && check_partition_safe(u, dv)
                && check_partition_safe(u, dv + 1)
                && is_walk_clear(u - 1, dv)
                && is_walk_clear(u + 1, dv)
        })
    };
    let find_partition_door_u = |blocks: &BTreeMap<[i32; 3], PlannedBlock>,
                                 v: i32,
                                 u_lo: i32,
                                 u_hi: i32,
                                 pref_u: i32,
                                 floor_y: i32,
                                 cells: &BTreeSet<(i32, i32)>|
     -> Option<i32> {
        let mut candidates = vec![pref_u];
        for delta in 1..=((u_hi - u_lo) / 2 + 2) {
            candidates.push(pref_u - delta);
            candidates.push(pref_u + delta);
        }
        candidates.into_iter().find(|&du| {
            du > u_lo
                && du < u_hi
                && cells.contains(&(du - 1, v))
                && cells.contains(&(du, v))
                && cells.contains(&(du + 1, v))
                && cells.contains(&(du, v - 1))
                && cells.contains(&(du, v + 1))
                && is_solid_or_occupied(blocks, grid, du, floor_y, v - 1)
                && is_solid_or_occupied(blocks, grid, du, floor_y, v + 1)
                && chimney_uv != Some((du - 1, v))
                && chimney_uv != Some((du, v))
                && chimney_uv != Some((du + 1, v))
                && check_partition_safe(du - 1, v)
                && check_partition_safe(du, v)
                && check_partition_safe(du + 1, v)
                && is_walk_clear(du, v - 1)
                && is_walk_clear(du, v + 1)
        })
    };

    if spec.room_partitions && (b_u1 - b_u0) >= 9 && (b_v1 - b_v0) >= 6 {
        let base_u = ((b_u0 + b_u1) / 2 + rng.range_i32(-1, 1)).clamp(b_u0 + 3, b_u1 - 3);
        let pref_v = (b_v0 + b_v1) / 2;
        if let Some((split_u, arch_v)) = [base_u, base_u - 1, base_u + 1, base_u - 2, base_u + 2]
            .into_iter()
            .filter(|&u| {
                u >= b_u0 + 3
                    && u <= b_u1 - 3
                    && !stairwell_uv.iter().any(|&(su, _)| (su - u).abs() <= 1)
            })
            .find_map(|u| {
                find_partition_door_v(blocks, u, b_v0 + 1, b_v1 - 1, pref_v, ground_y, &interior_cells)
                    .map(|dv| (u, dv))
            })
        {
            split_u_opt = Some(split_u);
            for dv_cl in -1..=1 {
                door_clearance_uv.push((split_u, arch_v + dv_cl));
            }
            door_clearance_uv.push((split_u - 1, arch_v));
            door_clearance_uv.push((split_u + 1, arch_v));
            for v in (b_v0 + 1)..b_v1 {
                let is_jamb = (v - arch_v).abs() == 1;
                if v == arch_v {
                    let idoor = pal.pick(MaterialPalette::SLOT_INTERIOR_DOOR, seed, split_u, ground_y + 1, v);
                    set_uv(
                        blocks,
                        grid,
                        split_u,
                        ground_y + 1,
                        v,
                        PlannedBlock::with_props(
                            idoor.clone(),
                            vec![
                                ("facing", grid.dir_right()),
                                ("half", "lower"),
                                ("hinge", "left"),
                                ("open", "true"),
                            ],
                        ),
                    );
                    set_uv(
                        blocks,
                        grid,
                        split_u,
                        ground_y + 2,
                        v,
                        PlannedBlock::with_props(
                            idoor,
                            vec![
                                ("facing", grid.dir_right()),
                                ("half", "upper"),
                                ("hinge", "left"),
                                ("open", "true"),
                            ],
                        ),
                    );
                    for pass_u in [split_u - 1, split_u + 1] {
                        for dy in 1..=2 {
                            set_uv(
                                blocks,
                                grid,
                                pass_u,
                                ground_y + dy,
                                v,
                                PlannedBlock::simple("minecraft:air"),
                            );
                        }
                    }
                    for y in (ground_y + 3)..(ground_y + i32::from(spec.floor_height)) {
                        let b = if y == ground_y + 3 {
                            make_frame_block_at(pal, grid.axis_v(), seed, split_u, y, v)
                        } else {
                            PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, split_u, y, v))
                        };
                        set_uv(blocks, grid, split_u, y, v, b);
                    }
                } else if is_jamb || is_clear_prop_spot(split_u, v) {
                    for y in (ground_y + 1)..(ground_y + i32::from(spec.floor_height)) {
                        set_uv(blocks, grid, split_u, y, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, split_u, y, v)));
                    }
                }
            }

            // Secondary perpendicular partition dividing larger side wing into a 3rd distinct room.
            if (b_v1 - b_v0) >= 10 && (b_u1 - b_u0) >= 11 {
                let sv = (b_v0 + b_v1) / 2;
                let left_room = b_u0 + 1..split_u;
                let right_room = (split_u + 1)..b_u1;
                let side_range = if best_door.is_some_and(|(du, _)| du < split_u) {
                    right_room
                } else {
                    left_room
                };
                let can_cross = side_range.clone().all(|u| {
                    interior_cells.contains(&(u, sv)) && check_partition_safe(u, sv)
                });
                let pref_du = (side_range.start + side_range.end) / 2;
                if can_cross
                    && let Some(door_u) = find_partition_door_u(
                        blocks,
                        sv,
                        side_range.start,
                        side_range.end - 1,
                        pref_du,
                        ground_y,
                        &interior_cells,
                    )
                {
                    split_v_opt = Some(sv);
                    for du_cl in -1..=1 {
                        door_clearance_uv.push((door_u + du_cl, sv));
                    }
                    door_clearance_uv.push((door_u, sv - 1));
                    door_clearance_uv.push((door_u, sv + 1));
                    for u in side_range {
                        let is_jamb = (u - door_u).abs() == 1;
                        if u == door_u {
                            let idoor = pal.pick(MaterialPalette::SLOT_INTERIOR_DOOR, seed, u, ground_y + 1, sv);
                            set_uv(
                                blocks,
                                grid,
                                u,
                                ground_y + 1,
                                sv,
                                PlannedBlock::with_props(
                                    idoor.clone(),
                                    vec![
                                        ("facing", grid.dir_front()),
                                        ("half", "lower"),
                                        ("hinge", "left"),
                                        ("open", "true"),
                                    ],
                                ),
                            );
                            set_uv(
                                blocks,
                                grid,
                                u,
                                ground_y + 2,
                                sv,
                                PlannedBlock::with_props(
                                    idoor,
                                    vec![
                                        ("facing", grid.dir_front()),
                                        ("half", "upper"),
                                        ("hinge", "left"),
                                        ("open", "true"),
                                    ],
                                ),
                            );
                            for pass_v in [sv - 1, sv + 1] {
                                for dy in 1..=2 {
                                    set_uv(
                                        blocks,
                                        grid,
                                        u,
                                        ground_y + dy,
                                        pass_v,
                                        PlannedBlock::simple("minecraft:air"),
                                    );
                                }
                            }
                            for y in (ground_y + 3)..(ground_y + i32::from(spec.floor_height)) {
                                set_uv(blocks, grid, u, y, sv, make_frame_block_at(pal, grid.axis_u(), seed, u, y, sv));
                            }
                        } else if is_jamb || is_clear_prop_spot(u, sv) {
                            for y in (ground_y + 1)..(ground_y + i32::from(spec.floor_height)) {
                                set_uv(blocks, grid, u, y, sv, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL, seed, u, y, sv)));
                            }
                        }
                    }
                }
            }
        }
    }

    // Greenhouse indoor botanical garden beds + central fountain pool!
    if spec.theme == StructureTheme::Greenhouse {
        let gcu = (b_u0 + b_u1) / 2;
        let gcv = (b_v0 + b_v1) / 2;
        if is_clear_prop_spot(gcu, gcv) {
            set_uv(blocks, grid, gcu, ground_y, gcv, PlannedBlock::with_props("minecraft:water", vec![("level", "0")]));
            set_uv(blocks, grid, gcu, ground_y + 1, gcv, PlannedBlock::simple("minecraft:lily_pad"));
        }
        for &(u, v) in &interior_cells {
            if !is_clear_prop_spot(u, v) || (u == gcu && v == gcv) {
                continue;
            }
            if (u + v) % 3 == 0 {
                set_uv(blocks, grid, u, ground_y + 1, v, PlannedBlock::simple("minecraft:moss_block"));
                set_uv(
                    blocks,
                    grid,
                    u,
                    ground_y + 2,
                    v,
                    PlannedBlock::simple(style_pot(spec.style)),
                );
            }
        }
        return;
    }

    // Center living rug / Japanese woven tatami mats & cozy hearth/tavern zones!
    let carpet_id = if !pal.carpet.is_empty() {
        pal.carpet.as_str()
    } else {
        style_carpet(spec.style)
    };
    let cu = (b_u0 + b_u1) / 2;
    let cv = (b_v0 + b_v1) / 2;
    let rug_rad = if spec.style == BuildStyle::Japanese { 2 } else { 1 };
    for dv in -rug_rad..=rug_rad {
        for du in -rug_rad..=rug_rad {
            let u = cu + du;
            let v = cv + dv;
            if is_clear_prop_spot(u, v)
                && split_u_opt != Some(u)
                && split_v_opt != Some(v)
                && !is_solid_or_occupied(blocks, grid, u, ground_y + 1, v)
            {
                let rug = if spec.style == BuildStyle::Japanese && !pal.has_extra(MaterialPalette::SLOT_CARPET) {
                    if (u + v) % 2 == 0 {
                        "minecraft:lime_carpet".to_owned()
                    } else {
                        carpet_id.to_owned()
                    }
                } else {
                    pal.pick(MaterialPalette::SLOT_CARPET, seed, u, ground_y + 1, v)
                };
                set_uv(blocks, grid, u, ground_y + 1, v, PlannedBlock::simple(rug));
            }
        }
    }

    // Temple altar & pews lining nave aisle | Forge workshop hearth | House & Tavern banquet dining scene.
    if spec.category == BuildCategory::Temple {
        if (b_v1 - b_v0) >= 7
            && is_clear_prop_spot(cu, b_v0 + 2)
            && !is_solid_or_occupied(blocks, grid, cu, ground_y + 1, b_v0 + 2)
        {
            for du in -1..=1 {
                if is_clear_prop_spot(cu + du, b_v0 + 2) {
                    set_uv(
                        blocks,
                        grid,
                        cu + du,
                        ground_y + 1,
                        b_v0 + 2,
                        make_slab(&pal.roof_slab, "bottom"),
                    );
                    if du.abs() == 1 {
                        set_uv(
                            blocks,
                            grid,
                            cu + du,
                            ground_y + 2,
                            b_v0 + 2,
                            PlannedBlock::with_props(
                                "minecraft:candle",
                                vec![("candles", "3"), ("lit", "true"), ("waterlogged", "false")],
                            ),
                        );
                    }
                }
            }
            let altar_blk = if (b_u1 - b_u0) >= 9 {
                "minecraft:beacon"
            } else {
                "minecraft:enchanting_table"
            };
            set_uv(blocks, grid, cu, ground_y + 2, b_v0 + 2, PlannedBlock::simple(altar_blk));
        }
        for pv in (b_v0 + 4)..=(b_v1 - 3) {
            if (pv - (b_v0 + 4)) % 2 != 0 {
                continue;
            }
            for &side_u in &[cu - 2, cu + 2] {
                if is_clear_prop_spot(side_u, pv) {
                    set_uv(
                        blocks,
                        grid,
                        side_u,
                        ground_y + 1,
                        pv,
                        make_stair(&pal.roof_stairs, grid.dir_back(), "bottom"),
                    );
                }
            }
        }
    } else if spec.category == BuildCategory::Forge
        && is_clear_prop_spot(cu + 2, cv)
        && !is_solid_or_occupied(blocks, grid, cu + 2, ground_y + 2, cv)
    {
        set_uv(blocks, grid, cu + 2, ground_y + 1, cv, PlannedBlock::simple("minecraft:magma_block"));
        set_uv(blocks, grid, cu + 2, ground_y + 2, cv, PlannedBlock::simple("minecraft:iron_bars"));
        if is_clear_prop_spot(cu + 2, cv + 1) {
            set_uv(blocks, grid, cu + 2, ground_y + 1, cv + 1, PlannedBlock::simple("minecraft:lava_cauldron"));
        }
        if is_clear_prop_spot(cu + 1, cv + 1) {
            set_uv(
                blocks,
                grid,
                cu + 1,
                ground_y + 1,
                cv + 1,
                PlannedBlock::with_props("minecraft:stonecutter", vec![("facing", grid.dir_front())]),
            );
        }
        if is_clear_prop_spot(cu + 1, cv) && !is_solid_or_occupied(blocks, grid, cu + 1, ground_y + 1, cv) {
            set_uv(blocks, grid, cu + 1, ground_y + 1, cv, PlannedBlock::simple("minecraft:smithing_table"));
        }
        if is_clear_prop_spot(cu + 1, cv - 1) && !is_solid_or_occupied(blocks, grid, cu + 1, ground_y + 1, cv - 1) {
            set_uv(
                blocks,
                grid,
                cu + 1,
                ground_y + 1,
                cv - 1,
                PlannedBlock::with_props("minecraft:grindstone", vec![("face", "floor"), ("facing", grid.dir_front())]),
            );
        }
    } else if matches!(spec.category, BuildCategory::House | BuildCategory::Castle) {
        let mut table_center: Option<(i32, i32)> = None;
        for dv_try in [2, -2, 1, -1, 0] {
            for du_try in [-2, 2, -3, 3, 0] {
                let tu = cu + du_try;
                let tv = cv + dv_try;
                if tu <= b_u0 + 1 || tu >= b_u1 - 1 || tv <= b_v0 + 1 || tv >= b_v1 - 1 {
                    continue;
                }
                let room_ok = (-1..=1).all(|du| {
                    let xu = tu + du;
                    is_clear_prop_spot(xu, tv)
                        && split_u_opt != Some(xu)
                        && split_v_opt != Some(tv)
                        && !door_clearance_uv.contains(&(xu, tv))
                        && (-1..=1).all(|dv| is_clear_prop_spot(xu, tv + dv))
                });
                if room_ok {
                    table_center = Some((tu, tv));
                    break;
                }
            }
            if table_center.is_some() {
                break;
            }
        }
        if let Some((tu, tv)) = table_center {
            // 3-wide feast dining table (`fence` legs + `top` slab deck + cake + goblet pickles + chairs).
            for (k, du) in (-1..=1).enumerate() {
                let u = tu + du;
                if k == 1 {
                    set_uv(blocks, grid, u, ground_y + 1, tv, make_slab(&pal.roof_slab, "top"));
                    set_uv(
                        blocks,
                        grid,
                        u,
                        ground_y + 2,
                        tv,
                        PlannedBlock::with_props("minecraft:cake", vec![("bites", "0")]),
                    );
                } else {
                    set_uv(blocks, grid, u, ground_y + 1, tv, PlannedBlock::simple(pal.fence.clone()));
                    set_uv(
                        blocks,
                        grid,
                        u,
                        ground_y + 2,
                        tv,
                        if k == 0 {
                            PlannedBlock::with_props(
                                "minecraft:sea_pickle",
                                vec![("pickles", "2"), ("waterlogged", "false")],
                            )
                        } else {
                            PlannedBlock::with_props(
                                "minecraft:candle",
                                vec![("candles", "2"), ("lit", "true"), ("waterlogged", "false")],
                            )
                        },
                    );
                }
                if !door_clearance_uv.contains(&(u, tv - 1)) && split_v_opt != Some(tv - 1) {
                    set_uv(
                        blocks,
                        grid,
                        u,
                        ground_y + 1,
                        tv - 1,
                        make_stair(&pal.roof_stairs, grid.dir_front(), "bottom"),
                    );
                }
                if !door_clearance_uv.contains(&(u, tv + 1)) && split_v_opt != Some(tv + 1) && k != 1 {
                    set_uv(
                        blocks,
                        grid,
                        u,
                        ground_y + 1,
                        tv + 1,
                        make_stair(&pal.roof_stairs, grid.dir_back(), "bottom"),
                    );
                }
            }
        } else if is_clear_prop_spot(cu, cv)
            && split_u_opt != Some(cu)
            && is_clear_prop_spot(cu - 1, cv)
            && is_clear_prop_spot(cu + 1, cv)
        {
            set_uv(blocks, grid, cu, ground_y + 1, cv, PlannedBlock::simple(pal.fence.clone()));
            set_uv(
                blocks,
                grid,
                cu,
                ground_y + 2,
                cv,
                PlannedBlock::with_props("minecraft:cake", vec![("bites", "0")]),
            );
            set_uv(
                blocks,
                grid,
                cu - 1,
                ground_y + 1,
                cv,
                make_stair(&pal.roof_stairs, grid.dir_right(), "bottom"),
            );
            set_uv(
                blocks,
                grid,
                cu + 1,
                ground_y + 1,
                cv,
                make_stair(&pal.roof_stairs, grid.dir_left(), "bottom"),
            );
        }

        // Cozy music nook beside hearth/living corner if clear.
        let juke_u = b_u0 + 2;
        let juke_v = b_v1 - 2;
        if juke_u < b_u1 - 1
            && is_clear_prop_spot(juke_u, juke_v)
            && split_u_opt != Some(juke_u)
            && !is_solid_or_occupied(blocks, grid, juke_u, ground_y + 1, juke_v)
        {
            set_uv(
                blocks,
                grid,
                juke_u,
                ground_y + 1,
                juke_v,
                PlannedBlock::with_props("minecraft:jukebox", vec![("has_record", "false")]),
            );
        }
    }

    if spec.theme == StructureTheme::Tavern {
        let best_bar_row = [b_v0 + 2, b_v1 - 3, b_v0 + 3]
            .into_iter()
            .filter(|&v| v > b_v0 + 1 && v < b_v1 - 1 && split_v_opt != Some(v))
            .max_by_key(|&v| {
                ((b_u0 + 2)..=(b_u1 - 2))
                    .filter(|&u| {
                        is_clear_prop_spot(u, v)
                            && split_u_opt != Some(u)
                            && !door_clearance_uv.contains(&(u, v))
                    })
                    .count()
            });
        if let Some(bar_v) = best_bar_row {
            let mut bar_slot = 0usize;
            for bu in (b_u0 + 2)..=(b_u1 - 2) {
                if bar_slot >= 5 {
                    break;
                }
                if !is_clear_prop_spot(bu, bar_v)
                    || split_u_opt == Some(bu)
                    || door_clearance_uv.contains(&(bu, bar_v))
                {
                    continue;
                }
                set_uv(blocks, grid, bu, ground_y + 1, bar_v, make_slab(&pal.roof_slab, "top"));
                match bar_slot % 3 {
                    0 => set_uv(
                        blocks,
                        grid,
                        bu,
                        ground_y + 2,
                        bar_v,
                        PlannedBlock::with_props(
                            "minecraft:sea_pickle",
                            vec![("pickles", "2"), ("waterlogged", "false")],
                        ),
                    ),
                    1 => set_uv(
                        blocks,
                        grid,
                        bu,
                        ground_y + 2,
                        bar_v,
                        PlannedBlock::with_props("minecraft:cake", vec![("bites", "0")]),
                    ),
                    _ => {}
                }
                if is_clear_prop_spot(bu, bar_v + 1)
                    && !door_clearance_uv.contains(&(bu, bar_v + 1))
                    && split_v_opt != Some(bar_v + 1)
                    && bar_slot % 2 == 0
                    && !is_solid_or_occupied(blocks, grid, bu, ground_y + 1, bar_v + 1)
                {
                    set_uv(blocks, grid, bu, ground_y + 1, bar_v + 1, PlannedBlock::simple(pal.fence.clone()));
                }
                if is_clear_prop_spot(bu, bar_v - 1)
                    && !door_clearance_uv.contains(&(bu, bar_v - 1))
                    && split_v_opt != Some(bar_v - 1)
                    && bar_slot % 2 == 0
                {
                    set_uv(
                        blocks,
                        grid,
                        bu,
                        ground_y + 1,
                        bar_v - 1,
                        PlannedBlock::with_props("minecraft:barrel", vec![("facing", grid.dir_front())]),
                    );
                    if spec.floor_height >= 4 {
                        set_uv(
                            blocks,
                            grid,
                            bu,
                            ground_y + 2,
                            bar_v - 1,
                            PlannedBlock::with_props("minecraft:barrel", vec![("facing", grid.dir_front())]),
                        );
                    }
                }
                bar_slot += 1;
            }
        }
    }

    // Wall-backed zoned furnishings on Ground Floor.
    let mut wall_spots: Vec<(i32, i32, &'static str)> = Vec::new();
    for &(u, v) in &interior_cells {
        if !is_clear_prop_spot(u, v)
            || split_u_opt == Some(u)
            || split_v_opt == Some(v)
            || door_clearance_uv.contains(&(u, v))
        {
            continue;
        }
        if !interior_cells.contains(&(u, v - 1)) && is_fp(grid, fp, u, v - 1) {
            wall_spots.push((u, v, grid.dir_front()));
        } else if !interior_cells.contains(&(u - 1, v)) && is_fp(grid, fp, u - 1, v) {
            wall_spots.push((u, v, grid.dir_right()));
        } else if !interior_cells.contains(&(u + 1, v)) && is_fp(grid, fp, u + 1, v) {
            wall_spots.push((u, v, grid.dir_left()));
        }
    }

    let prop_set: &[(&str, bool)] = match (spec.theme, spec.category) {
        (StructureTheme::MageTower | StructureTheme::Apothecary, _) => &[
            ("minecraft:brewing_stand", false),
            ("minecraft:enchanting_table", false),
            ("minecraft:chiseled_bookshelf", true),
            ("minecraft:water_cauldron", false),
            ("minecraft:chest", true),
            ("minecraft:barrel", true),
        ],
        (StructureTheme::Library | StructureTheme::Academy, _) => &[
            ("minecraft:bookshelf", false),
            ("minecraft:chiseled_bookshelf", true),
            ("minecraft:lectern", true),
            ("minecraft:enchanting_table", false),
            ("minecraft:bookshelf", false),
            ("minecraft:chest", true),
        ],
        (StructureTheme::Tavern, _) => &[
            ("minecraft:barrel", true),
            ("minecraft:smoker", true),
            ("minecraft:water_cauldron", false),
            ("minecraft:crafting_table", false),
            ("minecraft:chest", true),
            ("minecraft:barrel", true),
        ],
        (_, BuildCategory::Forge) => &[
            ("minecraft:blast_furnace", true),
            ("minecraft:anvil", true),
            ("minecraft:water_cauldron", false),
            ("minecraft:chest", true),
            ("minecraft:barrel", true),
            ("minecraft:crafting_table", false),
        ],
        (_, BuildCategory::Barn) => &[
            ("minecraft:hay_block", false),
            ("minecraft:barrel", true),
            ("minecraft:composter", false),
            ("minecraft:chest", true),
            ("minecraft:hay_block", false),
            ("minecraft:barrel", true),
        ],
        (_, BuildCategory::Temple) => &[
            ("minecraft:lectern", true),
            ("minecraft:enchanting_table", false),
            ("minecraft:bookshelf", false),
            ("minecraft:chest", true),
            ("minecraft:decorated_pot", true),
        ],
        (_, BuildCategory::Castle) => &[
            ("minecraft:lectern", true),
            ("minecraft:chest", true),
            ("minecraft:chiseled_bookshelf", true),
            ("minecraft:anvil", true),
            ("minecraft:barrel", true),
            ("minecraft:chest", true),
        ],
        _ => &[
            ("minecraft:crafting_table", false),
            ("minecraft:furnace", true),
            ("minecraft:smoker", true),
            ("minecraft:barrel", true),
            ("minecraft:bookshelf", false),
            ("minecraft:chest", true),
        ],
    };

    for (i, &(wu, wv, face)) in wall_spots.iter().enumerate() {
        if i % 2 != 0 || i / 2 >= prop_set.len() {
            continue;
        }
        let (blk_id, needs_facing) = prop_set[i / 2];
        let props = match blk_id {
            "minecraft:lectern" => vec![("facing", face), ("has_book", "true")],
            "minecraft:chest" => vec![("facing", face), ("type", "single")],
            "minecraft:barrel" => vec![("facing", "up")],
            "minecraft:water_cauldron" => vec![("level", "3")],
            "minecraft:furnace"
            | "minecraft:smoker"
            | "minecraft:blast_furnace"
            | "minecraft:anvil"
            | "minecraft:decorated_pot"
            | "minecraft:chiseled_bookshelf" => vec![("facing", face)],
            "minecraft:brewing_stand" => vec![
                ("has_bottle_0", "true"),
                ("has_bottle_1", "true"),
                ("has_bottle_2", "true"),
            ],
            _ if needs_facing => vec![("facing", face)],
            _ => vec![],
        };
        set_uv(
            blocks,
            grid,
            wu,
            ground_y + 1,
            wv,
            PlannedBlock::with_props(blk_id, props),
        );
        if (blk_id == "minecraft:bookshelf" || blk_id == "minecraft:chiseled_bookshelf")
            && spec.floor_height >= 4
        {
            set_uv(
                blocks,
                grid,
                wu,
                ground_y + 2,
                wv,
                PlannedBlock::simple("minecraft:bookshelf"),
            );
            if spec.theme == StructureTheme::Library && spec.floor_height >= 5 {
                set_uv(
                    blocks,
                    grid,
                    wu,
                    ground_y + 3,
                    wv,
                    PlannedBlock::simple("minecraft:bookshelf"),
                );
            }
        }
    }

    let roof_base_y =
        i32::from(spec.foundation_height) + i32::from(spec.floors) * i32::from(spec.floor_height);
    let shelf_id = shelf_id_for_palette(pal);

    // Optional 2nd-floor partition dividing Master Bedroom from Study/Guest suite on spacious houses/towers.
    let mut upper_split_u_opt: Option<i32> = None;
    let mut upper_door_clearance: Vec<(i32, i32)> = Vec::new();
    for &(udu, udv) in upper_doors_uv {
        for dv_cl in -1..=1 {
            for du_cl in -1..=1 {
                upper_door_clearance.push((udu + du_cl, udv + dv_cl));
            }
        }
    }
    if spec.floors >= 2
        && spec.room_partitions
        && !matches!(spec.category, BuildCategory::Castle | BuildCategory::Temple)
        && upper_cells.len() >= 20
        && (b_u1 - b_u0) >= 9
    {
        let upper_y = ground_y + i32::from(spec.floor_height);
        let upper_ceil = (upper_y + i32::from(spec.floor_height) - 1).min(roof_base_y);
        let cand_split = [cu, cu + 1, cu - 1, cu + 2, cu - 2]
            .into_iter()
            .filter(|&u| {
                u >= b_u0 + 3
                    && u <= b_u1 - 3
                    && !stairwell_uv.iter().any(|&(su, _)| (su - u).abs() <= 1)
                    && !upper_doors_uv.iter().any(|&(udu, _)| (udu - u).abs() <= 1)
                    && chimney_uv.is_none_or(|(chu, _)| (chu - u).abs() > 1)
            })
            .find_map(|u| {
                find_partition_door_v(blocks, u, b_v0 + 1, b_v1 - 1, cv, upper_y, &upper_cells)
                    .filter(|&dv| {
                        is_solid_or_occupied(blocks, grid, u, upper_y, dv - 1)
                            && is_solid_or_occupied(blocks, grid, u, upper_y, dv)
                            && is_solid_or_occupied(blocks, grid, u, upper_y, dv + 1)
                    })
                    .map(|dv| (u, dv))
            });
        if let Some((us_u, arch_v)) = cand_split
            && upper_y + 2 < upper_ceil
        {
            upper_split_u_opt = Some(us_u);
            for dv_cl in -1..=1 {
                upper_door_clearance.push((us_u, arch_v + dv_cl));
            }
            upper_door_clearance.push((us_u - 1, arch_v));
            upper_door_clearance.push((us_u + 1, arch_v));

            for v in (b_v0 + 1)..b_v1 {
                let is_jamb = (v - arch_v).abs() == 1;
                if v != arch_v
                    && !is_jamb
                    && (!upper_cells.contains(&(us_u, v))
                        || stairwell_uv
                            .iter()
                            .any(|&(su, sv)| (su - us_u).abs() <= 1 && (sv - v).abs() <= 1)
                        || chimney_uv == Some((us_u, v))
                        || !is_solid_or_occupied(blocks, grid, us_u, upper_y, v))
                {
                    continue;
                }
                if v == arch_v {
                    let idoor = pal.pick(MaterialPalette::SLOT_INTERIOR_DOOR, seed, us_u, upper_y + 1, v);
                    set_uv(
                        blocks,
                        grid,
                        us_u,
                        upper_y + 1,
                        v,
                        PlannedBlock::with_props(
                            idoor.clone(),
                            vec![
                                ("facing", grid.dir_right()),
                                ("half", "lower"),
                                ("hinge", "left"),
                                ("open", "true"),
                            ],
                        ),
                    );
                    set_uv(
                        blocks,
                        grid,
                        us_u,
                        upper_y + 2,
                        v,
                        PlannedBlock::with_props(
                            idoor,
                            vec![
                                ("facing", grid.dir_right()),
                                ("half", "upper"),
                                ("hinge", "left"),
                                ("open", "true"),
                            ],
                        ),
                    );
                    for pass_u in [us_u - 1, us_u + 1] {
                        for dy in 1..=2 {
                            set_uv(
                                blocks,
                                grid,
                                pass_u,
                                upper_y + dy,
                                v,
                                PlannedBlock::simple("minecraft:air"),
                            );
                        }
                    }
                    if upper_y + 3 < upper_ceil {
                        set_uv(
                            blocks,
                            grid,
                            us_u,
                            upper_y + 3,
                            v,
                            make_frame_block_at(pal, grid.axis_v(), seed, us_u, upper_y + 3, v),
                        );
                    }
                } else {
                    for y in (upper_y + 1)..upper_ceil {
                        if is_jamb || !is_solid_or_occupied(blocks, grid, us_u, y, v) {
                            set_uv(blocks, grid, us_u, y, v, PlannedBlock::simple(pal.pick(MaterialPalette::SLOT_WALL_UPPER, seed, us_u, y, v)));
                        }
                    }
                }
            }
        }
    }

    // Master bedroom suite on upper floor (or ground corner on single-story builds):
    // style-matched double/single bed, mounted headboard shelf, and bedside lamp/pot table.
    let mut master_bed_uv: Option<(i32, i32)> = None;
    if matches!(
        spec.category,
        BuildCategory::House | BuildCategory::Tower | BuildCategory::Castle
    ) {
        let bed_floor_y = if spec.floors >= 2 {
            ground_y + i32::from(spec.floor_height)
        } else {
            ground_y
        };
        let bed_ceil = (bed_floor_y + i32::from(spec.floor_height) - 1).min(roof_base_y);
        let bed_id = bed_id_for_style(spec.style);
        let active_cells = if spec.floors >= 2 { &upper_cells } else { &interior_cells };
        let bed_cell_ok = |u: i32, v: i32| -> bool {
            active_cells.contains(&(u, v))
                && !stairwell_uv
                    .iter()
                    .any(|&(su, sv)| (su - u).abs() <= 1 && (sv - v).abs() <= 1)
                && chimney_uv != Some((u, v))
                && !door_clearance_uv.contains(&(u, v))
                && !upper_door_clearance.contains(&(u, v))
                && split_u_opt != Some(u)
                && split_v_opt != Some(v)
                && upper_split_u_opt != Some(u)
                && is_solid_or_occupied(blocks, grid, u, bed_floor_y, v)
                && !is_solid_or_occupied(blocks, grid, u, bed_floor_y + 1, v)
                && (spec.floors >= 2
                    || (is_clear_prop_spot(u, v)
                        && !wall_spots.iter().any(|&(wu, wv, _)| wu == u && wv == v)))
        };

        if bed_floor_y + 2 < bed_ceil
            && let Some(&(bu, bv)) = active_cells
                .iter()
                .find(|&&(u, v)| bed_cell_ok(u, v) && bed_cell_ok(u, v - 1))
        {
            master_bed_uv = Some((bu, bv));
            let bface = grid.dir_back();
            let double_bed = bed_cell_ok(bu + 1, bv) && bed_cell_ok(bu + 1, bv - 1);
            let bed_cols = if double_bed { 2 } else { 1 };
            let stand_u = if bed_cell_ok(bu + bed_cols, bv - 1) {
                Some(bu + bed_cols)
            } else if bed_cell_ok(bu - 1, bv - 1) {
                Some(bu - 1)
            } else {
                None
            };
            for du in 0..bed_cols {
                set_uv(
                    blocks,
                    grid,
                    bu + du,
                    bed_floor_y + 1,
                    bv,
                    PlannedBlock::with_props(
                        bed_id,
                        vec![("facing", bface), ("part", "foot"), ("occupied", "false")],
                    ),
                );
                set_uv(
                    blocks,
                    grid,
                    bu + du,
                    bed_floor_y + 1,
                    bv - 1,
                    PlannedBlock::with_props(
                        bed_id,
                        vec![("facing", bface), ("part", "head"), ("occupied", "false")],
                    ),
                );
                let back_wall_solid = get_uv(blocks, grid, bu + du, bed_floor_y + 2, bv - 2).is_some_and(|b| {
                    let bid = b.block_id.as_str();
                    bid != "minecraft:air" && !bid.contains("glass") && !bid.ends_with("_door")
                });
                if back_wall_solid
                    && bed_floor_y + 3 <= bed_ceil
                    && !is_solid_or_occupied(blocks, grid, bu + du, bed_floor_y + 2, bv - 1)
                {
                    set_uv(
                        blocks,
                        grid,
                        bu + du,
                        bed_floor_y + 2,
                        bv - 1,
                        PlannedBlock::with_props(
                            shelf_id,
                            vec![("facing", grid.dir_front()), ("waterlogged", "false")],
                        ),
                    );
                }
            }

            if let Some(su) = stand_u {
                set_uv(
                    blocks,
                    grid,
                    su,
                    bed_floor_y + 1,
                    bv - 1,
                    PlannedBlock::with_props("minecraft:barrel", vec![("facing", "up")]),
                );
                if bed_floor_y + 2 < bed_ceil && !is_solid_or_occupied(blocks, grid, su, bed_floor_y + 2, bv - 1) {
                    set_uv(
                        blocks,
                        grid,
                        su,
                        bed_floor_y + 2,
                        bv - 1,
                        PlannedBlock::simple(style_pot(spec.style)),
                    );
                }
            }
        }
    }

    // Furnish upper stories: Study/Library wing (cartography, loom, lectern, ender_chest, shelves) + Guest Bed.
    for f in 1..i32::from(spec.floors) {
        let upper_y = ground_y + f * i32::from(spec.floor_height);
        let upper_ceil = (upper_y + i32::from(spec.floor_height) - 1).min(roof_base_y);
        if upper_y + 2 >= upper_ceil {
            continue;
        }
        for dv in -1..=0 {
            for du in -1..=0 {
                let ru = cu + du;
                let rv = cv + dv;
                if upper_cells.contains(&(ru, rv))
                    && !stairwell_uv.contains(&(ru, rv))
                    && upper_split_u_opt != Some(ru)
                    && !upper_door_clearance.contains(&(ru, rv))
                    && is_solid_or_occupied(blocks, grid, ru, upper_y, rv)
                    && !is_solid_or_occupied(blocks, grid, ru, upper_y + 1, rv)
                {
                    let uc = if !pal.carpet.is_empty() {
                        pal.pick(MaterialPalette::SLOT_CARPET, seed, ru, upper_y + 1, rv)
                    } else {
                        carpet_id.to_owned()
                    };
                    set_uv(blocks, grid, ru, upper_y + 1, rv, PlannedBlock::simple(uc));
                }
            }
        }

        let upper_props: &[(&str, &str)] = if f == 1 {
            &[
                ("minecraft:cartography_table", "none"),
                ("minecraft:chiseled_bookshelf", "facing"),
                ("minecraft:loom", "facing"),
                ("minecraft:lectern", "lectern"),
                ("minecraft:bookshelf", "none"),
                ("minecraft:chest", "chest"),
            ]
        } else {
            &[
                ("minecraft:enchanting_table", "none"),
                ("minecraft:ender_chest", "water_facing"),
                ("minecraft:chiseled_bookshelf", "facing"),
                ("minecraft:cartography_table", "none"),
                ("minecraft:chest", "chest"),
            ]
        };

        let mut placed = 0usize;
        let mut candle_placed = false;
        for &(wu, wv) in &upper_cells {
            if placed >= upper_props.len() {
                break;
            }
            if stairwell_uv.contains(&(wu, wv))
                || stairwell_uv
                    .iter()
                    .any(|&(su, sv)| (su - wu).abs() <= 1 && (sv - wv).abs() <= 1)
                || chimney_uv == Some((wu, wv))
                || upper_split_u_opt == Some(wu)
                || upper_door_clearance.contains(&(wu, wv))
                || !is_solid_or_occupied(blocks, grid, wu, upper_y, wv)
                || is_solid_or_occupied(blocks, grid, wu, upper_y + 1, wv)
            {
                continue;
            }
            let face_opt = if !upper_cells.contains(&(wu, wv - 1)) && is_fp(grid, upper_fp, wu, wv - 1) {
                Some(grid.dir_front())
            } else if !upper_cells.contains(&(wu - 1, wv)) && is_fp(grid, upper_fp, wu - 1, wv) {
                Some(grid.dir_right())
            } else if !upper_cells.contains(&(wu + 1, wv)) && is_fp(grid, upper_fp, wu + 1, wv) {
                Some(grid.dir_left())
            } else {
                None
            };
            let Some(face) = face_opt else {
                continue;
            };
            let (blk_id, mode) = upper_props[placed];
            let props = match mode {
                "lectern" => vec![("facing", face), ("has_book", "true")],
                "chest" => vec![("facing", face), ("type", "single")],
                "water_facing" => vec![("facing", face), ("waterlogged", "false")],
                "facing" => vec![("facing", face)],
                _ => vec![],
            };
            set_uv(
                blocks,
                grid,
                wu,
                upper_y + 1,
                wv,
                PlannedBlock::with_props(blk_id, props),
            );
            if !candle_placed
                && matches!(
                    blk_id,
                    "minecraft:bookshelf" | "minecraft:chiseled_bookshelf" | "minecraft:chest"
                )
                && upper_y + 2 < upper_ceil
                && !is_solid_or_occupied(blocks, grid, wu, upper_y + 2, wv)
            {
                set_uv(
                    blocks,
                    grid,
                    wu,
                    upper_y + 2,
                    wv,
                    PlannedBlock::with_props(
                        "minecraft:candle",
                        vec![
                            ("candles", if f >= 2 { "3" } else { "2" }),
                            ("lit", "true"),
                            ("waterlogged", "false"),
                        ],
                    ),
                );
                candle_placed = true;
            }
            placed += 1;
        }

        // Secondary Guest Bed in separate upper wing on spacious House / Castle 2nd floor.
        if f == 1
            && upper_cells.len() >= 24
            && matches!(spec.category, BuildCategory::House | BuildCategory::Castle)
            && let Some((mbu, mbv)) = master_bed_uv
        {
            let guest_cell = upper_cells.iter().copied().find(|&(gu, gv)| {
                let on_other_wing = upper_split_u_opt.map_or((gu - mbu).abs() >= 3 || (gv - mbv).abs() >= 3, |us_u| {
                    (mbu < us_u && gu > us_u) || (mbu > us_u && gu < us_u)
                });
                on_other_wing
                    && upper_cells.contains(&(gu, gv - 1))
                    && upper_split_u_opt != Some(gu)
                    && !upper_door_clearance.contains(&(gu, gv))
                    && !upper_door_clearance.contains(&(gu, gv - 1))
                    && !stairwell_uv
                        .iter()
                        .any(|&(su, sv)| (su - gu).abs() <= 1 && ((sv - gv).abs() <= 1 || (sv - (gv - 1)).abs() <= 1))
                    && chimney_uv != Some((gu, gv))
                    && chimney_uv != Some((gu, gv - 1))
                    && is_solid_or_occupied(blocks, grid, gu, upper_y, gv)
                    && is_solid_or_occupied(blocks, grid, gu, upper_y, gv - 1)
                    && !is_solid_or_occupied(blocks, grid, gu, upper_y + 1, gv)
                    && !is_solid_or_occupied(blocks, grid, gu, upper_y + 1, gv - 1)
            });
            if let Some((gu, gv)) = guest_cell {
                let gface = grid.dir_back();
                set_uv(
                    blocks,
                    grid,
                    gu,
                    upper_y + 1,
                    gv,
                    PlannedBlock::with_props(
                        "minecraft:white_bed",
                        vec![("facing", gface), ("part", "foot"), ("occupied", "false")],
                    ),
                );
                set_uv(
                    blocks,
                    grid,
                    gu,
                    upper_y + 1,
                    gv - 1,
                    PlannedBlock::with_props(
                        "minecraft:white_bed",
                        vec![("facing", gface), ("part", "head"), ("occupied", "false")],
                    ),
                );
            }
        }
    }

    // Cohesive Ground-Floor Kitchen Counter + Overhead Cupboard Shelves (Houses) + Mezzanine & Basements.
    if spec.category == BuildCategory::House {
        let mut linear_placed = false;
        'counter: for idx in 0..wall_spots.len() {
            let (u0, v0, face0) = wall_spots[idx];
            if face0 != grid.dir_front() {
                continue;
            }
            let run: Vec<(i32, i32)> = (0..4)
                .filter_map(|du| {
                    let nu = u0 + du;
                    wall_spots
                        .iter()
                        .any(|&(wu, wv, wf)| wu == nu && wv == v0 && wf == face0)
                        .then_some((nu, v0))
                })
                .filter(|&(nu, nv)| !is_solid_or_occupied(blocks, grid, nu, ground_y + 1, nv))
                .collect();
            if run.len() >= 3 {
                for (step, &(ku, kv)) in run.iter().enumerate() {
                    let (blk, props) = match step {
                        0 => ("minecraft:smoker", vec![("facing", face0), ("lit", "false")]),
                        1 => ("minecraft:crafting_table", vec![]),
                        2 => ("minecraft:water_cauldron", vec![("level", "3")]),
                        _ => ("minecraft:barrel", vec![("facing", "up")]),
                    };
                    set_uv(
                        blocks,
                        grid,
                        ku,
                        ground_y + 1,
                        kv,
                        PlannedBlock::with_props(blk, props),
                    );
                    if step == 3 && !is_solid_or_occupied(blocks, grid, ku, ground_y + 2, kv) {
                        set_uv(
                            blocks,
                            grid,
                            ku,
                            ground_y + 2,
                            kv,
                            PlannedBlock::with_props("minecraft:cake", vec![("bites", "0")]),
                        );
                    }
                    let back_solid = get_uv(blocks, grid, ku, ground_y + 3, kv - 1).is_some_and(|b| {
                        let bid = b.block_id.as_str();
                        bid != "minecraft:air" && !bid.contains("glass") && !bid.ends_with("_door")
                    });
                    if spec.floor_height >= 4
                        && back_solid
                        && (step == 0 || step == 2)
                        && !is_solid_or_occupied(blocks, grid, ku, ground_y + 3, kv)
                    {
                        set_uv(
                            blocks,
                            grid,
                            ku,
                            ground_y + 3,
                            kv,
                            PlannedBlock::with_props(
                                shelf_id,
                                vec![("facing", face0), ("waterlogged", "false")],
                            ),
                        );
                    }
                }
                linear_placed = true;
                break 'counter;
            }
        }
        if !linear_placed {
            let mut kitchen_placed = 0usize;
            for (i, &(wu, wv, face)) in wall_spots.iter().enumerate() {
                if i % 2 == 0 || is_solid_or_occupied(blocks, grid, wu, ground_y + 1, wv) {
                    continue;
                }
                let (blk, props) = match kitchen_placed {
                    0 => ("minecraft:smoker", vec![("facing", face), ("lit", "false")]),
                    1 => ("minecraft:water_cauldron", vec![("level", "3")]),
                    2 => ("minecraft:barrel", vec![("facing", "up")]),
                    _ => break,
                };
                set_uv(
                    blocks,
                    grid,
                    wu,
                    ground_y + 1,
                    wv,
                    PlannedBlock::with_props(blk, props),
                );
                kitchen_placed += 1;
            }
        }
    }

    if matches!(spec.category, BuildCategory::Temple | BuildCategory::Castle)
        && spec.floors >= 2
        && spec.floor_height >= 5
        && upper_cells.len() >= 24
    {
        let mez_y = ground_y + i32::from(spec.floor_height);
        for dv in -1..=0 {
            for du in -1..=0 {
                let u = cu + du;
                let v = cv + dv;
                if upper_cells.contains(&(u, v)) && !stairwell_uv.contains(&(u, v)) {
                    set_uv(blocks, grid, u, mez_y, v, PlannedBlock::simple("minecraft:air"));
                    set_uv(blocks, grid, u, mez_y + 1, v, PlannedBlock::simple("minecraft:air"));
                }
            }
        }
        for v in (cv - 2)..=(cv + 1) {
            for u in (cu - 2)..=(cu + 1) {
                let on_rim = u == cu - 2 || u == cu + 1 || v == cv - 2 || v == cv + 1;
                if on_rim
                    && upper_cells.contains(&(u, v))
                    && !stairwell_uv.contains(&(u, v))
                    && is_solid_or_occupied(blocks, grid, u, mez_y, v)
                    && !is_solid_or_occupied(blocks, grid, u, mez_y + 1, v)
                {
                    set_uv(blocks, grid, u, mez_y + 1, v, PlannedBlock::simple(pal.fence.clone()));
                }
            }
        }
    }

    if spec.basement {
        let cellar_mode = match (spec.style, spec.category) {
            (BuildStyle::Gothic, _) | (_, BuildCategory::Temple) => 1, // Alchemy Vault
            (_, BuildCategory::Forge | BuildCategory::Castle) | (BuildStyle::Nordic, _) => 2, // Armory
            _ => rng.range_i32(0, 2),
        };
        let cellar_props: &[(&str, &str)] = match cellar_mode {
            1 => &[
                ("minecraft:brewing_stand", "none"),
                ("minecraft:water_cauldron", "cauldron"),
                ("minecraft:bookshelf", "none"),
                ("minecraft:chest", "chest"),
            ],
            2 => &[
                ("minecraft:smithing_table", "none"),
                ("minecraft:grindstone", "grind"),
                ("minecraft:anvil", "facing"),
                ("minecraft:chest", "chest"),
            ],
            _ => &[
                ("minecraft:barrel", "side_barrel"),
                ("minecraft:barrel", "side_barrel"),
                ("minecraft:chest", "chest"),
                ("minecraft:barrel", "side_barrel"),
            ],
        };
        let mut bp_idx = 0usize;
        for &(wu, wv, face) in &wall_spots {
            if bp_idx >= cellar_props.len() {
                break;
            }
            if stairwell_uv.iter().any(|&(su, sv)| (su - wu).abs() <= 1 && (sv - wv).abs() <= 1)
                || is_solid_or_occupied(blocks, grid, wu, -3, wv)
            {
                continue;
            }
            let (id, mode) = cellar_props[bp_idx];
            let props = match mode {
                "cauldron" => vec![("level", "3")],
                "chest" => vec![("facing", face), ("type", "single")],
                "grind" => vec![("face", "floor"), ("facing", face)],
                "side_barrel" => vec![("facing", face)],
                "facing" => vec![("facing", face)],
                _ => vec![],
            };
            set_uv(blocks, grid, wu, -3, wv, PlannedBlock::with_props(id, props));
            if mode == "side_barrel" && !is_solid_or_occupied(blocks, grid, wu, -2, wv) {
                set_uv(
                    blocks,
                    grid,
                    wu,
                    -2,
                    wv,
                    PlannedBlock::with_props("minecraft:barrel", vec![("facing", face)]),
                );
            }
            bp_idx += 1;
        }
    }
}

pub(crate) fn wood_prefix_for_palette(pal: &MaterialPalette) -> &'static str {
    let key = format!("{} {} {}", pal.door, pal.fence, pal.floor);
    if key.contains("cherry") {
        "cherry"
    } else if key.contains("spruce") {
        "spruce"
    } else if key.contains("dark_oak") {
        "dark_oak"
    } else if key.contains("birch") {
        "birch"
    } else if key.contains("bamboo") {
        "bamboo"
    } else if key.contains("pale_oak") {
        "pale_oak"
    } else {
        "oak"
    }
}

pub(crate) fn banner_theme_for_spec(
    spec: &BlueprintSpec,
) -> (BannerStyle, &'static str, &'static str) {
    if spec.style == BuildStyle::Gothic {
        return match spec.category {
            BuildCategory::Temple => (BannerStyle::TempleSacred, "purple", "white"),
            _ => (BannerStyle::RoyalCastle, "purple", "yellow"),
        };
    }
    match (spec.category, spec.theme) {
        (BuildCategory::Castle | BuildCategory::Tower, _) => {
            (BannerStyle::RoyalCastle, "red", "yellow")
        }
        (BuildCategory::Temple, _) => (BannerStyle::TempleSacred, "white", "yellow"),
        (BuildCategory::Forge, _) => (BannerStyle::GuildCraft, "red", "black"),
        (BuildCategory::Engineering, _) => (BannerStyle::EngineerCog, "gray", "orange"),
        (BuildCategory::Agricultural | BuildCategory::Barn | BuildCategory::Pavilion, _) => {
            (BannerStyle::ParkBotanical, "green", "lime")
        }
        (BuildCategory::DecorArt, _) => (BannerStyle::ParkBotanical, "cyan", "white"),
        (_, StructureTheme::ShipyardDock | StructureTheme::CanalLock) => {
            (BannerStyle::HarborNautical, "blue", "white")
        }
        (_, StructureTheme::TrainStation | StructureTheme::RailwayRoundhouse) => {
            (BannerStyle::EngineerCog, "gray", "yellow")
        }
        _ => (BannerStyle::GuildCraft, "blue", "yellow"),
    }
}

fn lectern_book_for_spec(spec: &BlueprintSpec) -> LecternBookKind {
    match (spec.theme, spec.category) {
        (StructureTheme::Library | StructureTheme::Academy, _) => LecternBookKind::LibraryChronicle,
        (StructureTheme::MageTower | StructureTheme::Apothecary, _) => LecternBookKind::MageGrimoire,
        (StructureTheme::Observatory, _) => LecternBookKind::ObservatoryStarChart,
        (_, BuildCategory::Temple) => LecternBookKind::TempleCodex,
        (_, BuildCategory::Castle) => LecternBookKind::CastleDecree,
        (_, BuildCategory::Engineering) => LecternBookKind::EngineeringLog,
        (_, BuildCategory::Agricultural | BuildCategory::Barn) => LecternBookKind::FarmAlmanac,
        (_, BuildCategory::Dungeon) => LecternBookKind::DungeonJournal,
        (StructureTheme::TownHall | StructureTheme::Tavern, _) => LecternBookKind::TownCharter,
        _ => LecternBookKind::StudyNotes,
    }
}

pub(crate) fn is_opaque_wall_block(b: &PlannedBlock) -> bool {
    let id = b.block_id.as_str();
    id != "minecraft:air"
        && id != "minecraft:water"
        && id != "minecraft:lava"
        && !id.contains("glass")
        && !id.ends_with("_door")
        && !id.ends_with("_bed")
        && !id.ends_with("_stairs")
        && !id.ends_with("_slab")
        && !id.ends_with("_fence")
        && !id.ends_with("_fence_gate")
        && !id.ends_with("_wall")
        && !id.ends_with("_carpet")
        && !id.ends_with("_trapdoor")
        && !id.ends_with("_leaves")
        && !id.ends_with("_banner")
        && !id.ends_with("_wall_banner")
        && !id.ends_with("_sign")
        && !id.ends_with("_wall_sign")
        && !id.ends_with("_pressure_plate")
        && !id.ends_with("_grate")
        && !id.ends_with("torch")
        && !id.ends_with("lantern")
        && !matches!(
            id,
            "minecraft:iron_bars" | "minecraft:lever" | "minecraft:ladder" | "minecraft:vine"
        )
}

#[inline]
fn local_pos(grid: LocalGrid, u: i32, y: i32, v: i32) -> [i32; 3] {
    let [lx, lz] = grid.to_local_xz(u, v);
    [lx, y, lz]
}

fn is_air_or_empty(blocks: &BTreeMap<[i32; 3], PlannedBlock>, grid: LocalGrid, u: i32, y: i32, v: i32) -> bool {
    grid.in_bounds(u, v)
        && get_uv(blocks, grid, u, y, v).is_none_or(|b| b.block_id == "minecraft:air")
}

/// Adds Living Interiors 2.0 redstone thresholds/levers, banners, paintings, armor stands,
/// item frames, readable lecterns, and optional resident NPCs/pets inside generated structures.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decorate_living_interiors(
    blocks: &mut BTreeMap<[i32; 3], PlannedBlock>,
    grid: LocalGrid,
    fp: &[bool],
    bounds: [i32; 4],
    best_door: Option<(i32, i32)>,
    stairwell_uv: &[(i32, i32)],
    spec: &BlueprintSpec,
    pal: &MaterialPalette,
    seed: u64,
) -> LivingPlan {
    let mut living = LivingPlan::default();
    if spec.ruin_erosion >= 0.1
        || (spec.category == BuildCategory::Pavilion && spec.theme != StructureTheme::Greenhouse)
    {
        return living;
    }
    if !spec.living_decor && !spec.spawn_npcs {
        return living;
    }

    let mut rng = SplitMix64::new(seed ^ 0x4C49_5649_4E47_3230);
    let ground_y = i32::from(spec.foundation_height);
    let floor_h = i32::from(spec.floor_height);
    let [b_u0, b_v0, b_u1, b_v1] = bounds;

    // 1. Collect all readable lecterns across floors (and add one in key interiors if missing).
    let book_kind = lectern_book_for_spec(spec);
    for f in 0..i32::from(spec.floors.max(1)) {
        let ly = ground_y + f * floor_h + 1;
        for v in 0..grid.d {
            for u in 0..grid.w {
                if get_uv(blocks, grid, u, ly, v)
                    .is_some_and(|b| b.block_id == "minecraft:lectern")
                {
                    living.lecterns.push(PlannedLectern {
                        pos: local_pos(grid, u, ly, v),
                        book: book_kind,
                    });
                }
            }
        }
    }

    // 2. Threshold pressure plates & gate/forge levers inside the entrance.
    if spec.living_decor
        && let Some((du, dv)) = best_door
    {
        let in_v = dv - 1;
        if grid.in_bounds(du, in_v)
            && is_fp(grid, fp, du, in_v)
            && get_uv(blocks, grid, du, ground_y, in_v).is_some_and(is_opaque_wall_block)
            && is_air_or_empty(blocks, grid, du, ground_y + 1, in_v)
        {
            let plate_id = if matches!(
                spec.category,
                BuildCategory::Castle | BuildCategory::Forge | BuildCategory::Tower
            ) {
                "minecraft:heavy_weighted_pressure_plate".to_owned()
            } else {
                format!("minecraft:{}_pressure_plate", wood_prefix_for_palette(pal))
            };
            set_uv(
                blocks,
                grid,
                du,
                ground_y + 1,
                in_v,
                PlannedBlock::with_props(plate_id, vec![("powered", "false")]),
            );
        }

        if matches!(
            spec.category,
            BuildCategory::Castle | BuildCategory::Forge | BuildCategory::Tower
        ) {
            for side in [-1, 1] {
                let lu = du + side;
                if grid.in_bounds(lu, in_v)
                    && is_fp(grid, fp, lu, in_v)
                    && get_uv(blocks, grid, lu, ground_y + 2, dv).is_some_and(is_opaque_wall_block)
                    && is_air_or_empty(blocks, grid, lu, ground_y + 2, in_v)
                {
                    set_uv(
                        blocks,
                        grid,
                        lu,
                        ground_y + 2,
                        in_v,
                        PlannedBlock::with_props(
                            "minecraft:lever",
                            vec![
                                ("face", "wall"),
                                ("facing", grid.dir_back()),
                                ("powered", "false"),
                            ],
                        ),
                    );
                    break;
                }
            }
        }
    }

    // 3. Gather clean interior floor & wall-backed spots on ground (and upper) floors.
    let mut floor_spots: Vec<(i32, i32, i32)> = Vec::new();
    let mut wall_spots: Vec<(i32, i32, i32, &'static str)> = Vec::new();
    let dirs = [
        (0, -1, grid.dir_front()),
        (0, 1, grid.dir_back()),
        (-1, 0, grid.dir_right()),
        (1, 0, grid.dir_left()),
    ];

    for f in 0..i32::from(spec.floors.min(2)) {
        let fy = ground_y + f * floor_h;
        for v in (b_v0 + 1)..b_v1 {
            for u in (b_u0 + 1)..b_u1 {
                if !is_fp(grid, fp, u, v)
                    || stairwell_uv
                        .iter()
                        .any(|&(su, sv)| (su - u).abs() <= 1 && (sv - v).abs() <= 1)
                    || best_door.is_some_and(|(du, dv)| (du - u).abs() <= 1 && (dv - v).abs() <= 2)
                {
                    continue;
                }
                if get_uv(blocks, grid, u, fy, v).is_some_and(is_opaque_wall_block)
                    && is_air_or_empty(blocks, grid, u, fy + 1, v)
                    && is_air_or_empty(blocks, grid, u, fy + 2, v)
                {
                    floor_spots.push((u, fy + 1, v));
                }
                if floor_h >= 4 && is_air_or_empty(blocks, grid, u, fy + 2, v) {
                    for &(du_w, dv_w, inward_face) in &dirs {
                        if get_uv(blocks, grid, u + du_w, fy + 2, v + dv_w)
                            .is_some_and(is_opaque_wall_block)
                        {
                            wall_spots.push((u, fy + 2, v, inward_face));
                            break;
                        }
                    }
                }
            }
        }
    }

    let mut used_coords: BTreeSet<(i32, i32, i32)> = BTreeSet::new();

    if living.lecterns.is_empty()
        && spec.furnished
        && (matches!(
            spec.category,
            BuildCategory::Castle | BuildCategory::Temple | BuildCategory::Tower
        ) || matches!(
            spec.theme,
            StructureTheme::Library
                | StructureTheme::Academy
                | StructureTheme::MageTower
                | StructureTheme::Observatory
                | StructureTheme::TownHall
        ))
        && let Some(&(u, y, v)) = floor_spots.first()
    {
        set_uv(
            blocks,
            grid,
            u,
            y,
            v,
            PlannedBlock::with_props(
                "minecraft:lectern",
                vec![("facing", grid.dir_front()), ("has_book", "true")],
            ),
        );
        living.lecterns.push(PlannedLectern {
            pos: local_pos(grid, u, y, v),
            book: book_kind,
        });
        used_coords.insert((u, y, v));
    }

    if spec.living_decor {
        let (banner_style, banner_pri, banner_acc) = banner_theme_for_spec(spec);
        let want_banners = matches!(
            spec.category,
            BuildCategory::Castle | BuildCategory::Temple | BuildCategory::Tower | BuildCategory::Forge
        ) || matches!(
            spec.theme,
            StructureTheme::Tavern | StructureTheme::Library | StructureTheme::TownHall
        ) || (grid.w >= 13 && grid.d >= 11);

        // Wall Banners
        let mut banner_count = 0usize;
        if want_banners {
            let banner_id = format!("minecraft:{banner_pri}_wall_banner");
            let max_banners = if matches!(spec.category, BuildCategory::Castle | BuildCategory::Temple)
            {
                2
            } else {
                1
            };
            for &(u, y, v, face) in &wall_spots {
                if banner_count >= max_banners {
                    break;
                }
                let by = if floor_h >= 5 && is_air_or_empty(blocks, grid, u, y + 1, v) {
                    y + 1
                } else {
                    y
                };
                if used_coords.contains(&(u, by, v)) || !is_air_or_empty(blocks, grid, u, by, v) {
                    continue;
                }
                set_uv(
                    blocks,
                    grid,
                    u,
                    by,
                    v,
                    PlannedBlock::with_props(banner_id.clone(), vec![("facing", face)]),
                );
                living.banners.push(PlannedBanner {
                    pos: local_pos(grid, u, by, v),
                    style: banner_style,
                    primary_color: banner_pri,
                    accent_color: banner_acc,
                });
                used_coords.insert((u, by, v));
                used_coords.insert((u, y, v));
                banner_count += 1;
            }
        }

        // Paintings (`1x1` variants so they fit cleanly on any interior wall column)
        let painting_variants = [
            "minecraft:kebab",
            "minecraft:aztec",
            "minecraft:alban",
            "minecraft:aztec2",
            "minecraft:bomb",
            "minecraft:plant",
            "minecraft:wasteland",
        ];
        let mut painting_count = 0usize;
        let max_paintings = if grid.w >= 13 { 2 } else { 1 };
        for (idx, &(u, y, v, face)) in wall_spots.iter().enumerate() {
            if painting_count >= max_paintings {
                break;
            }
            if idx % 2 == 0 || used_coords.contains(&(u, y, v)) {
                continue;
            }
            let variant = painting_variants[rng.range_i32(0, (painting_variants.len() - 1) as i32) as usize];
            living.entities.push(PlannedEntity {
                pos: local_pos(grid, u, y, v),
                kind: LivingEntityKind::Painting,
                facing: LocalGrid::dir_str_to_facing(face),
                detail: variant.to_owned(),
                sub_detail: String::new(),
                is_decor: true,
            });
            used_coords.insert((u, y, v));
            painting_count += 1;
        }

        // ItemFrame / GlowItemFrame
        let is_glow = matches!(spec.category, BuildCategory::Temple | BuildCategory::Tower)
            || matches!(
                spec.theme,
                StructureTheme::MageTower | StructureTheme::Apothecary | StructureTheme::Observatory
            );
        let frame_items: &[&str] = match (spec.category, spec.theme) {
            (BuildCategory::Forge, _) => &["minecraft:iron_sword", "minecraft:iron_pickaxe", "minecraft:anvil"],
            (_, StructureTheme::Tavern | StructureTheme::WineryBakery) => &["minecraft:bread", "minecraft:apple", "minecraft:golden_apple"],
            (_, StructureTheme::MageTower | StructureTheme::Apothecary | StructureTheme::Library | StructureTheme::Observatory) => {
                &["minecraft:written_book", "minecraft:compass", "minecraft:spyglass"]
            }
            (BuildCategory::Castle | BuildCategory::Tower, _) => &["minecraft:iron_sword", "minecraft:shield"],
            (BuildCategory::Temple, _) => &["minecraft:golden_apple", "minecraft:candle"],
            _ => &["minecraft:lantern", "minecraft:compass", "minecraft:clock"],
        };
        let mut frame_count = 0usize;
        let max_frames = if grid.w >= 15 { 2 } else { 1 };
        for &(u, y, v, face) in &wall_spots {
            if frame_count >= max_frames {
                break;
            }
            if used_coords.contains(&(u, y, v)) {
                continue;
            }
            let item = frame_items[frame_count % frame_items.len()];
            living.entities.push(PlannedEntity {
                pos: local_pos(grid, u, y, v),
                kind: if is_glow {
                    LivingEntityKind::GlowItemFrame
                } else {
                    LivingEntityKind::ItemFrame
                },
                facing: LocalGrid::dir_str_to_facing(face),
                detail: item.to_owned(),
                sub_detail: String::new(),
                is_decor: true,
            });
            used_coords.insert((u, y, v));
            frame_count += 1;
        }

        // ArmorStand in martial / noble / workshop builds
        let want_armor = matches!(
            spec.category,
            BuildCategory::Castle | BuildCategory::Forge | BuildCategory::Tower | BuildCategory::Dungeon
        ) || matches!(spec.theme, StructureTheme::TownHall | StructureTheme::Academy);
        if want_armor
            && let Some(&(u, y, v)) = floor_spots.iter().find(|&&(u, y, v)| !used_coords.contains(&(u, y, v)))
        {
            let (mat, wpn) = match (spec.category, spec.style) {
                (BuildCategory::Forge, _) => ("iron", "iron_sword"),
                (BuildCategory::Castle, BuildStyle::Classical | BuildStyle::Desert) => ("golden", "golden_sword"),
                (BuildCategory::Tower, _) => ("chainmail", "iron_sword"),
                _ => ("iron", "iron_sword"),
            };
            let opp_facing = match grid.facing {
                CardinalFacing::North => CardinalFacing::South,
                CardinalFacing::South => CardinalFacing::North,
                CardinalFacing::East => CardinalFacing::West,
                CardinalFacing::West => CardinalFacing::East,
            };
            living.entities.push(PlannedEntity {
                pos: local_pos(grid, u, y, v),
                kind: LivingEntityKind::ArmorStand,
                facing: opp_facing,
                detail: mat.to_owned(),
                sub_detail: wpn.to_owned(),
                is_decor: true,
            });
            used_coords.insert((u, y, v));
        }
    }

    // 4. Optional Living Residents (`spawn_npcs`, `is_decor: false`).
    if spec.spawn_npcs
        && let Some(&(u, y, v)) = floor_spots.iter().find(|&&(u, y, v)| !used_coords.contains(&(u, y, v)))
    {
        let prof = match (spec.category, spec.theme) {
            (BuildCategory::Forge, _) => "weaponsmith",
            (BuildCategory::Barn, _) => "farmer",
            (BuildCategory::Temple, _) => "cleric",
            (BuildCategory::Castle | BuildCategory::Tower, _) => "armorer",
            (_, StructureTheme::Library | StructureTheme::Academy | StructureTheme::Observatory) => {
                "librarian"
            }
            (_, StructureTheme::MageTower | StructureTheme::Apothecary) => "cleric",
            (_, StructureTheme::Tavern | StructureTheme::WineryBakery) => "butcher",
            (_, StructureTheme::ShipyardDock) => "fisherman",
            _ => "mason",
        };
        living.entities.push(PlannedEntity {
            pos: local_pos(grid, u, y, v),
            kind: LivingEntityKind::Villager,
            facing: grid.facing,
            detail: prof.to_owned(),
            sub_detail: spec.biome_tag.clone(),
            is_decor: false,
        });
        used_coords.insert((u, y, v));

        if (matches!(spec.category, BuildCategory::House)
            || matches!(spec.theme, StructureTheme::Tavern | StructureTheme::Library | StructureTheme::WineryBakery))
            && let Some(&(cu, cy, cv)) = floor_spots
                .iter()
                .find(|&&(u2, y2, v2)| !used_coords.contains(&(u2, y2, v2)))
        {
            living.entities.push(PlannedEntity {
                pos: local_pos(grid, cu, cy, cv),
                kind: LivingEntityKind::Cat,
                facing: grid.facing,
                detail: String::new(),
                sub_detail: String::new(),
                is_decor: false,
            });
        }
    }

    living
}
