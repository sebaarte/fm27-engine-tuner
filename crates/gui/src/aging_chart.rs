//! Conditional mean ratings, not an estimate of FM's hidden seasonal decline rate.

use crate::curve_canvas::{LabelStyle, paint_circle, paint_label, stroke_dashed_line, stroke_line};
use crate::i18n::{Lang, pick};
use crate::tokens::{FONT_MONO, c, ca, rem_scale, tok};
use fm27_tuner_core::{AgingConfig, aging::physical_rating};
use gpui::{IntoElement, PathBuilder, Styled, canvas, point, px};

const SEASONS: usize = 10;
const DAYS: usize = 365;
type Series = [f64; SEASONS + 1];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scenario {
    pub start: u8,
    pub fitness: u8,
    pub loss_tenths: u8,
}

impl Default for Scenario {
    fn default() -> Self {
        Self { start: 16, fitness: 10, loss_tenths: 10 }
    }
}

impl Scenario {
    fn mean_ratings(self, cfg: AgingConfig) -> Series {
        let start = self.start * 5;
        let raw_loss_per_season = f64::from(self.loss_tenths) / 10.0 * 5.0;
        let daily_chance = raw_loss_per_season / DAYS as f64;
        let mut mass = [0.0; 101];
        mass[usize::from(start)] = 1.0;
        let mut means = [f64::from(self.start); SEASONS + 1];

        // A baseline event costs one raw unit. Precompute its two possible outcomes
        // at every rating, using exactly the same probabilities as the game hook.
        let transitions: Vec<_> = (6..=start)
            .map(|raw| {
                let (whole, extra) = cfg.loss_distribution(1, self.fitness * 5, raw);
                (usize::from(raw), usize::from(raw - whole), extra)
            })
            .collect();
        for mean in &mut means[1..] {
            for _ in 0..DAYS {
                // Ascending order: probability transferred to a lower rating cannot
                // be processed twice today. Ratings at or below 5 all display as 1.
                for &(from, to, extra) in &transitions {
                    let event = mass[from] * daily_chance;
                    mass[from] -= event;
                    mass[to] += event * (1.0 - extra);
                    mass[to - 1] += event * extra;
                }
            }
            *mean = mass
                .iter()
                .enumerate()
                .map(|(raw, p)| physical_rating(raw as u8) * p)
                .sum::<f64>()
                .clamp(1.0, f64::from(self.start));
        }
        means
    }
}

#[derive(Clone, Copy)]
pub(crate) struct AgingCurveData {
    draft: Series,
    baseline: Series,
    pub saved: Option<Series>,
}

type CurveKey = (Scenario, AgingConfig, Option<AgingConfig>);

#[derive(Default)]
pub(crate) struct AgingPreview {
    pub scenario: Scenario,
    cache: Option<(CurveKey, AgingCurveData)>,
}

impl AgingPreview {
    pub fn curves(&mut self, draft: AgingConfig, saved: Option<AgingConfig>) -> AgingCurveData {
        let saved = saved.filter(|cfg| *cfg != draft);
        let key = (self.scenario, draft, saved);
        if let Some((prev, data)) = self.cache
            && prev == key
        {
            return data;
        }
        let baseline = self.scenario.mean_ratings(AgingConfig::default());
        let project = |cfg: AgingConfig| {
            if cfg.is_vanilla() { baseline } else { self.scenario.mean_ratings(cfg) }
        };
        let data = AgingCurveData { draft: project(draft), baseline, saved: saved.map(project) };
        self.cache = Some((key, data));
        data
    }
}

pub(crate) fn render_aging_curve(data: AgingCurveData, lang: Lang) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |_, rb, window, cx| {
            let s = rem_scale(window);
            let ox: f32 = rb.origin.x.into();
            let oy: f32 = rb.origin.y.into();
            let bw: f32 = rb.size.width.into();
            let bh: f32 = rb.size.height.into();
            let left = ox + 78.0 * s;
            let right = (ox + bw - 24.0 * s).max(left + 1.0);
            let top = oy + 18.0 * s;
            let row_h = 22.0 * s;
            let rows = if data.saved.is_some() { 5.0 } else { 4.0 };
            let bottom = (oy + bh - rows * row_h - 20.0 * s).max(top + 1.0);
            let max = (data.draft[0] / 5.0).ceil() as usize * 5;
            let x = |i: usize| left + i as f32 / SEASONS as f32 * (right - left);
            let y = |v: f64| bottom - ((v - 1.0) / (max - 1) as f64) as f32 * (bottom - top);
            let label = |color, family| LabelStyle {
                font_size: 11.0 * s,
                line_height: 14.0 * s,
                family,
                color,
                right_align: true,
            };
            let hair = s.max(1.0);
            let stride = if right - left < 380.0 * s { 2 } else { 1 };

            let step = match max {
                5 => 1,
                10 => 2,
                _ => 5,
            };
            for rating in 1..=max {
                if rating != 1 && rating % step != 0 {
                    continue;
                }
                let yy = y(rating as f64);
                stroke_line(window, point(px(left), px(yy)), point(px(right), px(yy)), hair, c(tok::GRID));
                paint_label(
                    window,
                    cx,
                    &rating.to_string(),
                    point(px(left - 12.0 * s), px(yy - 7.0 * s)),
                    label(tok::MUTED, FONT_MONO),
                );
            }
            for i in (0..=SEASONS).step_by(stride) {
                stroke_line(window, point(px(x(i)), px(top)), point(px(x(i)), px(bottom)), hair, c(tok::GRID));
            }

            // Split at a crossing so the shaded gap always describes the rating
            // retained (blue) or lost (orange) relative to the same baseline.
            for i in 0..SEASONS {
                let (a, b) = (data.draft[i], data.draft[i + 1]);
                let (v, w) = (data.baseline[i], data.baseline[i + 1]);
                let (d0, d1) = (a - v, b - w);
                let mut fill = |x0: f32, x1: f32, a: f64, b: f64, v: f64, w: f64| {
                    let mut area = PathBuilder::fill();
                    area.move_to(point(px(x0), px(y(v))));
                    area.line_to(point(px(x0), px(y(a))));
                    area.line_to(point(px(x1), px(y(b))));
                    area.line_to(point(px(x1), px(y(w))));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, ca(if a + b > v + w { tok::NERF_AREA_A } else { tok::BOOST_AREA_A }));
                    }
                };
                if d0 * d1 < 0.0 {
                    let t = d0 / (d0 - d1);
                    let mid = x(i) + (x(i + 1) - x(i)) * t as f32;
                    let value = a + (b - a) * t;
                    fill(x(i), mid, a, value, v, value);
                    fill(mid, x(i + 1), value, b, value, w);
                } else if d0 != 0.0 || d1 != 0.0 {
                    fill(x(i), x(i + 1), a, b, v, w);
                }
            }

            let mut comparison = |series: &Series, color, dash| {
                for i in 0..SEASONS {
                    let p0 = point(px(x(i)), px(y(series[i])));
                    let p1 = point(px(x(i + 1)), px(y(series[i + 1])));
                    stroke_dashed_line(window, p0, p1, 1.8 * s, dash * s, 3.0 * s, c(color));
                }
            };
            comparison(&data.baseline, tok::GHOST_INK, 6.0);
            if let Some(saved) = &data.saved {
                comparison(saved, tok::ROLL, 2.0);
            }
            let mut line = PathBuilder::stroke(px(2.5 * s));
            line.move_to(point(px(left), px(y(data.draft[0]))));
            for (i, &value) in data.draft.iter().enumerate().skip(1) {
                line.line_to(point(px(x(i)), px(y(value))));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, c(tok::PRIMARY));
            }
            for (i, &value) in data.draft.iter().enumerate() {
                paint_circle(window, x(i), y(value), 3.2 * s, c(tok::PRIMARY));
            }

            // The season axis doubles as the header of the aligned point comparison.
            let mut row_y = bottom + 12.0 * s;
            let mut row = |title: &str, color, values: Option<&Series>| {
                paint_label(window, cx, title, point(px(left - 22.0 * s), px(row_y)), label(color, lang.font()));
                for i in (0..=SEASONS).step_by(stride) {
                    let text = match values {
                        Some(pts) => format!("{:.1}", pts[i]),
                        None => i.to_string(),
                    };
                    let offset = text.len() as f32 * 3.3 * s;
                    paint_label(window, cx, &text, point(px(x(i) + offset), px(row_y)), label(color, FONT_MONO));
                }
                row_y += row_h;
            };
            row(pick(lang, "賽季", "赛季", "Season", "시즌", "シーズン"), tok::MUTED, None);
            row(pick(lang, "調整後", "调整后", "Tuned", "조정 후", "調整後"), tok::PRIMARY, Some(&data.draft));
            row(pick(lang, "基準", "基准", "Baseline", "기준", "基準"), tok::GHOST_INK, Some(&data.baseline));
            if let Some(saved) = &data.saved {
                row(pick(lang, "已儲存", "已保存", "Saved", "저장됨", "保存済み"), tok::ROLL_INK, Some(saved));
            }
            let losses = data.draft.map(|rating| data.draft[0] - rating);
            row(pick(lang, "累計下降", "累计下降", "Lost", "누적 감소", "累計低下"), tok::INK, Some(&losses));
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_rounding_has_the_same_mean_as_less_frequent_events() {
        let half = AgingConfig { decline_pct: 50, ..AgingConfig::default() };
        let tuned = Scenario::default().mean_ratings(half);
        let reference = Scenario { loss_tenths: 5, ..Scenario::default() }.mean_ratings(AgingConfig::default());
        for (actual, expected) in tuned.into_iter().zip(reference) {
            assert!((actual - expected).abs() < 1e-9);
        }
        assert!((tuned[1] - 15.5).abs() < 1e-9);
    }

    #[test]
    fn high_ratings_fall_faster_then_slow_down_as_the_level_changes() {
        let cfg = AgingConfig { attribute_influence_pct: 100, ..AgingConfig::default() };
        let mut preview = AgingPreview::default();
        let high = preview.curves(cfg, None);
        assert_eq!(high.draft[0], 16.0);
        assert!(high.draft[1] < high.baseline[1]);
        // At full influence the expected daily loss is proportional to the distance from 1.
        let daily_retention = 1.0 - 1.0 / (9.5 * DAYS as f64);
        let expected = 1.0 + 15.0 * daily_retention.powi((SEASONS * DAYS) as i32);
        assert!((high.draft[SEASONS] - expected).abs() < 1e-9);
        preview.scenario.start = 6;
        let low = preview.curves(cfg, Some(AgingConfig::default()));
        assert!(low.draft[1] > low.baseline[1]);
        assert_eq!(low.saved, Some(low.baseline));
        assert!(low.draft.windows(2).all(|p| p[0] >= p[1] && p[1] >= 1.0));
    }

    #[test]
    fn preview_respects_fitness_floor_and_zero_baseline() {
        let cfg = AgingConfig { nf_influence_pct: 100, attribute_influence_pct: 100, ..AgingConfig::default() };
        let mut preview = AgingPreview::default();
        preview.scenario.fitness = 20;
        assert_eq!(preview.curves(cfg, None).draft, [16.0; SEASONS + 1]);
        preview.scenario.fitness = 1;
        preview.scenario.start = 1;
        assert_eq!(preview.curves(cfg, None).draft, [1.0; SEASONS + 1]);
        preview.scenario.start = 12;
        preview.scenario.loss_tenths = 0;
        assert_eq!(preview.curves(cfg, None).draft, [12.0; SEASONS + 1]);
    }
}
