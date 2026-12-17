//! Loss-multiplier curve for the Aging workspace: share of FM's own physical loss kept, per
//! Natural Fitness (1-20), vanilla (flat 100%) vs. the draft and the deployed `aging.cfg`.

use crate::curve_canvas::{LabelStyle, paint_circle, paint_label, paint_ring, stroke_dashed_line, stroke_line};
use crate::i18n::{Lang, pick};
use crate::tokens::{FONT_MONO, c, ca, rem_scale, tok};
use fm27_tuner_core::AgingConfig;
use gpui::{IntoElement, PathBuilder, Styled, canvas, point, px, quad};

/// Percent of the game's loss kept for NF 1..=20 (NF n = raw `5n`).
pub fn kept_percent_by_nf(cfg: AgingConfig) -> [f64; 20] {
    std::array::from_fn(|i| cfg.loss_multiplier((i as u8 + 1) * 5) * 100.0)
}

/// Y-axis ceiling (%) rounded up to a 50% step, never below 150%.
pub fn axis_max(series: &[&[f64; 20]]) -> f64 {
    let peak = series.iter().flat_map(|s| s.iter()).copied().fold(100.0, f64::max);
    ((peak / 50.0).ceil() * 50.0).max(150.0)
}

pub struct AgingCurveData {
    pub draft: [f64; 20],
    pub deployed: Option<[f64; 20]>,
    pub probe_nf: u8,
    pub lang: Lang,
}

pub fn render_aging_curve(data: AgingCurveData) -> impl IntoElement {
    canvas(
        |bounds, _, _| bounds,
        move |_, rb, window, cx| {
            let s = rem_scale(window);
            let ox: f32 = rb.origin.x.into();
            let oy: f32 = rb.origin.y.into();
            let bw: f32 = rb.size.width.into();
            let bh: f32 = rb.size.height.into();
            let (left, top) = (ox + 48.0 * s, oy + 18.0 * s);
            let (right, bottom) = ((ox + bw - 18.0 * s).max(left + 1.0), (oy + bh - 34.0 * s).max(top + 1.0));
            let (plot_w, plot_h) = (right - left, bottom - top);
            let deployed = data.deployed.filter(|d| d != &data.draft);
            let mut series = vec![&data.draft];
            series.extend(deployed.as_ref());
            let y_max = axis_max(&series);
            let x_of = |nf: usize| left + (nf as f32 - 1.0) / 19.0 * plot_w;
            let y_of = |pct: f64| bottom - (pct / y_max).clamp(0.0, 1.0) as f32 * plot_h;
            let font = 10.5 * s;
            let label = |color, right_align, family| LabelStyle {
                font_size: font,
                line_height: font + 3.0 * s,
                family,
                color,
                right_align,
            };
            let hair = (1.0 * s).max(1.0);

            window.paint_quad(quad(rb, px(0.), c(tok::SURFACE), px(0.), gpui::transparent_black(), Default::default()));

            let step = if y_max <= 200.0 { 50.0 } else { 100.0 };
            let mut v = 0.0;
            while v <= y_max + 0.1 {
                let y = y_of(v);
                stroke_line(window, point(px(left), px(y)), point(px(right), px(y)), hair, c(tok::GRID));
                paint_label(window, cx, &format!("{v:.0}%"), point(px(left - 6.0 * s), px(y - 6.0 * s)), label(tok::MUTED, true, FONT_MONO));
                v += step;
            }
            for nf in [1, 5, 10, 15, 20] {
                paint_label(window, cx, &nf.to_string(), point(px(x_of(nf) - 4.0 * s), px(bottom + 5.0 * s)), label(tok::MUTED, false, FONT_MONO));
            }
            let fam = data.lang.font();
            let x_title = pick(data.lang, "天賦體能 (NF)", "天赋体能 (NF)", "Natural Fitness (NF)", "타고난 체력 (NF)", "持久力の素質 (NF)");
            paint_label(window, cx, x_title, point(px(right), px(bottom + 18.0 * s)), label(tok::MUTED, true, fam));

            // Area between the vanilla line and the draft: blue = slower decline, orange = faster.
            let y100 = y_of(100.0);
            let mut fill = |x0: f32, x1: f32, ya: f32, yb: f32, slower: bool| {
                let mut b = PathBuilder::fill();
                b.move_to(point(px(x0), px(y100)));
                b.line_to(point(px(x0), px(ya)));
                b.line_to(point(px(x1), px(yb)));
                b.line_to(point(px(x1), px(y100)));
                b.close();
                if let Ok(path) = b.build() {
                    window.paint_path(path, ca(if slower { tok::NERF_AREA_A } else { tok::BOOST_AREA_A }));
                }
            };
            for i in 0..19 {
                let (a, b) = (data.draft[i] - 100.0, data.draft[i + 1] - 100.0);
                let (x0, x1) = (x_of(i + 1), x_of(i + 2));
                if a * b < 0.0 {
                    let xm = x0 + (x1 - x0) * (a / (a - b)) as f32;
                    fill(x0, xm, y_of(data.draft[i]), y100, a < 0.0);
                    fill(xm, x1, y100, y_of(data.draft[i + 1]), b < 0.0);
                } else if a != 0.0 || b != 0.0 {
                    fill(x0, x1, y_of(data.draft[i]), y_of(data.draft[i + 1]), a + b < 0.0);
                }
            }

            stroke_dashed_line(window, point(px(left), px(y100)), point(px(right), px(y100)), (1.6 * s).max(1.0), 5.0 * s, 4.0 * s, c(tok::GHOST_INK));
            let van = pick(data.lang, "原版 100%", "原版 100%", "Vanilla 100%", "기본 100%", "バニラ 100%");
            paint_label(window, cx, van, point(px(left + 6.0 * s), px(y100 - 16.0 * s)), label(tok::GHOST_INK, false, fam));

            if let Some(dep) = deployed {
                for i in 0..19 {
                    let p0 = point(px(x_of(i + 1)), px(y_of(dep[i])));
                    let p1 = point(px(x_of(i + 2)), px(y_of(dep[i + 1])));
                    stroke_dashed_line(window, p0, p1, (1.8 * s).max(1.0), 2.0 * s, 3.0 * s, c(tok::ROLL));
                }
                let lbl = pick(data.lang, "遊戲中", "游戏中", "In game", "게임 적용 중", "ゲーム内");
                paint_label(window, cx, lbl, point(px(right - 4.0 * s), px(y_of(dep[19]) - 16.0 * s)), label(tok::ROLL, true, fam));
            }

            let mut pb = PathBuilder::stroke(px((2.5 * s).max(1.0)));
            for (i, &pct) in data.draft.iter().enumerate() {
                let pt = point(px(x_of(i + 1)), px(y_of(pct)));
                if i == 0 { pb.move_to(pt) } else { pb.line_to(pt) }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, c(tok::PRIMARY));
            }
            for (i, &pct) in data.draft.iter().enumerate() {
                paint_circle(window, x_of(i + 1), y_of(pct), 2.2 * s, c(tok::PRIMARY));
            }

            let nf = usize::from(data.probe_nf.clamp(1, 20));
            let (xp, yp) = (x_of(nf), y_of(data.draft[nf - 1]));
            stroke_line(window, point(px(xp), px(top)), point(px(xp), px(bottom)), hair, c(tok::LINE_STRONG));
            paint_circle(window, xp, yp, 5.0 * s, c(tok::PRIMARY));
            paint_ring(window, xp, yp, 5.0 * s, (1.5 * s).max(1.0), c(tok::SURFACE));
            let flip = nf >= 15;
            let tag = format!("NF {nf} · {:.0}%", data.draft[nf - 1]);
            let tx = if flip { xp - 8.0 * s } else { xp + 8.0 * s };
            let ty = (yp - 20.0 * s).max(top);
            paint_label(window, cx, &tag, point(px(tx), px(ty)), label(tok::PRIMARY, flip, FONT_MONO));
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_points_follow_the_config_and_the_axis_fits_them() {
        let vanilla = kept_percent_by_nf(AgingConfig::default());
        assert!(vanilla.iter().all(|&p| (p - 100.0).abs() < 1e-9));
        assert_eq!(axis_max(&[&vanilla]), 150.0);

        let nf_full = kept_percent_by_nf(AgingConfig { decline_pct: 100, nf_influence_pct: 100 });
        assert!(nf_full[19].abs() < 1e-9 && (nf_full[0] - 200.0).abs() < 1e-9);
        assert!(nf_full.windows(2).all(|w| w[0] > w[1]));

        let harsh = kept_percent_by_nf(AgingConfig { decline_pct: 300, nf_influence_pct: 100 });
        assert_eq!(axis_max(&[&nf_full, &harsh]), 600.0);
    }
}
