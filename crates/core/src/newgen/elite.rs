//! Optional, deterministic rebalancing of the embedded 27.2.1 table.

use super::{NewgenRules, NewgenTemplate, PosCategory, attr_slot, split_templates, vanilla_templates};
use std::collections::BTreeMap;

mod weak_foot;
pub use weak_foot::weak_foot_counts;

const BALL_PLAYING: &str = "BallPlayingCentreBack";

/// Always start from the reference, never compound a previous application.
pub fn preset() -> (Vec<NewgenTemplate>, NewgenRules) {
    use PosCategory::*;
    let rules = NewgenRules {
        // Men's CA 120+ cohort, with custom targets for AMR and rare left-footed DR/WBR.
        left_foot_pct: [
            (Gk, 14),
            (Dl, 97),
            (CentreBack, 26),
            (Dr, 1),
            (Wbl, 83),
            (Wbr, 2),
            (DefMid, 12),
            (Ml, 50),
            (CentralMid, 19),
            (Mr, 11),
            (Aml, 14),
            (AttMid, 28),
            (Amr, 70),
            (Striker, 16),
        ]
        .into(),
        elite_weak_foot: true,
        elite_both_wings: true,
        elite_atypical: true,
    };
    let original = split_templates(vanilla_templates());
    let mut pools = BTreeMap::new();
    for (i, row) in original.iter().enumerate() {
        pools
            .entry((row.category, row.region, row.size_class))
            .or_insert_with(Vec::new)
            .push(i);
    }
    let mut rows = original.clone();
    for ((pos, region, _), indices) in pools {
        let total: u32 = indices.iter().map(|&i| rows[i].weight).sum();
        let anchor = &original[indices[0]];
        let single_role = indices.iter().all(|&i| rows[i].role == anchor.role);
        match pos {
            Aml | Amr => {
                let roles = ["Winger", "InsideForward", "InsideWinger"];
                let budget: u32 = indices
                    .iter()
                    .map(|&i| &rows[i])
                    .filter(|t| roles.contains(&t.role.as_str()))
                    .map(|t| t.weight)
                    .sum();
                // These are design weights, not measured role frequencies. Other roles
                // keep their exact weight, even in pools shared with secondary positions.
                let inside = percent(budget, if pos == Aml { 72 } else { 60 });
                let forward = percent(inside, 55);
                for (role, weight) in roles.into_iter().zip([budget - inside, forward, inside - forward]) {
                    let matching: Vec<_> = indices.iter().copied().filter(|&i| rows[i].role == role).collect();
                    if matching.is_empty() {
                        let mut t = donor(&original, anchor, role);
                        t.weight = weight;
                        rows.push(t);
                    } else {
                        apportion(&mut rows, &matching, weight);
                    }
                }
            }
            CentreBack => {
                // Passes, first touch and composure >= 12, shrunk towards the
                // overall rate (465/1142) with 100 observations per nation.
                let share = match region {
                    765 => 48,
                    769 => 52,
                    771 => 39,
                    776 => 40,
                    796 => 46,
                    133 | 379 => 40,
                    _ => 35,
                };
                let target = percent(total, share);
                let (existing, others): (Vec<_>, Vec<_>) =
                    indices.into_iter().partition(|&i| rows[i].role == BALL_PLAYING);
                let mut t = donor(&original, anchor, BALL_PLAYING);
                t.custom_name = Some("Relanceur".into());
                shift(
                    &mut t,
                    &[
                        (22, 70),
                        (37, 80),
                        (38, 60),
                        (67, 50),
                        (25, 60),
                        (18, -60),
                        (20, -50),
                        (24, -50),
                        (51, -60),
                        (58, -50),
                        (60, -50),
                    ],
                );
                t.weight = if existing.is_empty() {
                    target
                } else {
                    percent(target, 40)
                };
                apportion(&mut rows, &existing, target - t.weight);
                apportion(&mut rows, &others, total - target);
                rows.push(t);
            }
            CentralMid => {
                let mut t = donor(&original, anchor, "MidfieldPlaymaker");
                // A two-way option alongside, not instead of, the specialists.
                for (v, local) in t.mults.iter_mut().zip(anchor.mults) {
                    *v = ((*v + local) * 500.0).round() / 1000.0;
                }
                for (id, floor) in [(16, 1.04), (24, 1.05)] {
                    let gain = ((floor - t.mult(id).unwrap()).max(0.0) * 1000.0).round() as i32;
                    shift(&mut t, &[(id, gain), (25, -gain / 2), (38, gain / 2 - gain)]);
                }
                t.weight = percent(total, 25);
                apportion(&mut rows, &indices, total - t.weight);
                rows.push(t);
            }
            Gk if !indices.iter().any(|&i| rows[i].role == "BallPlayingGoalkeeper") => {
                let mut t = donor(&original, anchor, "BallPlayingGoalkeeper");
                t.weight = percent(total, 20);
                apportion(&mut rows, &indices, total - t.weight);
                rows.push(t);
            }
            _ if single_role => {
                // Use an existing role of this position and height, not a new role ID.
                let other = original
                    .iter()
                    .filter(|t| t.category == pos && t.size_class == anchor.size_class && t.role != anchor.role)
                    .max_by_key(|t| t.weight)
                    .expect("alternative role in the reference table");
                let mut t = other.clone();
                t.region = region;
                t.weight = percent(total, 25);
                apportion(&mut rows, &indices, total - t.weight);
                rows.push(t);
            }
            _ => {}
        }
    }
    for (i, t) in rows.iter_mut().enumerate() {
        if i >= original.len() {
            // Above all vanilla partners, below the editor's 10,000+ range.
            t.id = 6000 + (i - original.len()) as u32;
        }
        match t.category.native() {
            AttMid => shift(t, &[(49, -100), (25, 40), (37, 30), (67, 30)]),
            Striker => shift(t, &[(49, -120), (44, 70), (51, 50)]),
            FullBack | WingBack
                if matches!(t.role.as_str(), "WingBack" | "AdvancedWingBack" | "PlaymakingWingBack") =>
            {
                shift(t, &[(16, 80), (21, 70), (49, -60), (20, -50), (60, -40)])
            }
            DefMid if t.role == "BoxToBoxMidfielder" => shift(t, &[(16, 80), (44, -40), (60, -40)]),
            _ => {}
        }
    }
    (rows, rules)
}

fn percent(total: u32, pct: u32) -> u32 {
    (total * pct + 50) / 100
}

/// Round cumulative shares so each pool retains its exact integer weight.
fn apportion(rows: &mut [NewgenTemplate], indices: &[usize], target: u32) {
    let total: u32 = indices.iter().map(|&i| rows[i].weight).sum();
    let (mut cumulative, mut assigned) = (0, 0);
    for &i in indices {
        cumulative += rows[i].weight;
        let next = (target * cumulative + total / 2) / total;
        rows[i].weight = next - assigned;
        assigned = next;
    }
}

fn donor(original: &[NewgenTemplate], anchor: &NewgenTemplate, role: &str) -> NewgenTemplate {
    let mut t = original
        .iter()
        .filter(|t| t.category == anchor.category && t.role == role)
        .min_by_key(|t| {
            (
                t.size_class.abs_diff(anchor.size_class),
                t.region != anchor.region,
                std::cmp::Reverse(t.weight),
            )
        })
        .expect("preset role in the reference table")
        .clone();
    if t.size_class != anchor.size_class || t.region != anchor.region {
        // Retain the local build when borrowing a role (notably tall InsideWinger).
        for id in [18, 51, 54, 57] {
            let slot = attr_slot(id).unwrap();
            t.mults[slot] = anchor.mults[slot];
        }
    }
    t.region = anchor.region;
    t.size_class = anchor.size_class;
    t
}

/// Redistribute thousandths, the precision of the editable CSV.
fn shift(t: &mut NewgenTemplate, changes: &[(i32, i32)]) {
    for &(id, delta) in changes {
        let v = &mut t.mults[attr_slot(id).unwrap()];
        *v = ((*v * 1000.0).round() + delta as f32) / 1000.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::newgen::{SelectionQuery, parse_deployment, role_draw, serialize_deployment};
    use PosCategory::*;

    #[test]
    fn preserves_the_weight_of_every_pool_and_removes_single_choices() {
        let original = split_templates(vanilla_templates());
        let (rows, rules) = preset();
        let totals = |table: &[NewgenTemplate]| {
            let mut sums = BTreeMap::new();
            for t in table {
                assert!(t.weight > 0, "excluded row {}", t.id);
                *sums.entry((t.category, t.region, t.size_class)).or_insert(0) += t.weight;
            }
            sums
        };
        assert_eq!(totals(&rows), totals(&original));
        let csv = serialize_deployment(&rows, &rules, crate::Lang::En);
        assert_eq!(parse_deployment(&csv).unwrap(), (rows.clone(), rules));
        for ((pos, region, size), _) in totals(&original) {
            let draw = role_draw(
                &rows,
                SelectionQuery {
                    categories: &[pos],
                    region: Some(region),
                    size_class: Some(size),
                    group: None,
                },
            );
            assert!(!draw.zone_fallback);
            assert!(draw.roles.len() > 1, "{pos:?} {region} {size}");
            if matches!(pos, Aml | Amr) {
                for role in ["Winger", "InsideForward", "InsideWinger"] {
                    assert!(draw.share_of(role) > 0.0, "{pos:?} {region} {size}: {role}");
                }
                if size == 2 && matches!(region, 765 | 769 | 771 | 776 | 796) {
                    let share = draw.share_of("InsideForward") + draw.share_of("InsideWinger");
                    let target = if pos == Aml { 0.72 } else { 0.60 };
                    assert!((share - target).abs() <= 0.5 / draw.total_weight as f64 + 1e-9);
                }
            }
            if pos == CentreBack {
                assert!((0.30..=0.53).contains(&draw.share_of(BALL_PLAYING)));
                let new = rows
                    .iter()
                    .find(|t| {
                        t.category == pos
                            && t.region == region
                            && t.size_class == size
                            && t.custom_name.as_deref() == Some("Relanceur")
                    })
                    .unwrap();
                assert!(new.mult(22).unwrap() > 1.0 && new.mult(37).unwrap() > 1.0 && new.mult(67).unwrap() > 1.0);
            }
            if pos == CentralMid {
                assert!(rows.iter().any(|t| t.category == pos
                    && t.region == region
                    && t.size_class == size
                    && t.mult(16).unwrap() >= 1.0
                    && t.mult(24).unwrap() >= 1.0));
            }
        }
    }

    #[test]
    fn redistributes_acceleration_without_inflating_the_original_profiles() {
        let (rows, _) = preset();
        for (old, new) in split_templates(vanilla_templates()).iter().zip(rows) {
            assert_eq!(old.id, new.id);
            assert_eq!(old.mult(53), new.mult(53));
            assert!((old.mults.iter().sum::<f32>() - new.mults.iter().sum::<f32>()).abs() < 0.0001);
            if matches!(old.category, AttMid | Striker) {
                assert!(new.mult(49) < old.mult(49));
            }
            if old.category == Striker {
                assert!(new.mult(44) > old.mult(44) && new.mult(51) > old.mult(51));
            }
            if old.role == "WingBack" {
                assert!(new.mult(16) > old.mult(16) && new.mult(21) > old.mult(21));
            }
        }
    }
}
