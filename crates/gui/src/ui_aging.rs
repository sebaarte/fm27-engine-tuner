//! Aging workspace (`Ctrl+6`): edits `aging.cfg` (physical decline + Natural Fitness weight),
//! which the native hook's daily-progression detour hot-reloads about once a second.

use crate::aging_chart::render_aging_curve;
use crate::app::{ToastKind, TunerApp};
use crate::i18n::{Lang, attr_name};
use crate::packager::PLUGIN_DIR_NAME;
use crate::tokens::{FONT_MONO, c, tok, u};
use crate::ui_kit::StepView;
use crate::ui_ws_switch::{bench_frame, dossier_frame_w, rail_context_head, rail_frame};
use fm27_tuner_core::aging::{
    MAX_ATTRIBUTE_INFLUENCE_PCT, MAX_DECLINE_PCT, MAX_NF_INFLUENCE_PCT, PHYSICAL_ATTR_INDICES, PLAYER_BLOCK_POSITIONS,
};
use fm27_tuner_core::{AGING_CFG_FILE_NAME, AgingConfig};
use gpui::{AnyElement, Context, CursorStyle, Div, FontWeight, IntoElement, SharedString, div, prelude::*};
use std::path::{Path, PathBuf};

const STEP: u16 = 10;

pub fn aging_path(game_dir: &Path) -> PathBuf {
    crate::packager::bepinex_root(game_dir).join("plugins").join(PLUGIN_DIR_NAME).join(AGING_CFG_FILE_NAME)
}

/// `Ok(None)` when the file does not exist (the hook then stays vanilla).
pub fn read_aging_cfg(path: &Path) -> Result<Option<AgingConfig>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => AgingConfig::parse(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Writes through a sibling temp file so the hook never polls a half-written file.
pub fn write_aging_cfg(path: &Path, cfg: AgingConfig) -> std::io::Result<()> {
    let tmp = path.with_extension("cfg.tmp");
    std::fs::write(&tmp, cfg.clamped().serialize())?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[derive(Clone, Copy)]
enum Field {
    Decline,
    NfInfluence,
    AttributeInfluence,
}

#[derive(Clone, Copy)]
enum PreviewField {
    Start,
    Fitness,
    Baseline,
}

#[derive(Clone, Copy)]
struct Preset {
    names: [&'static str; 5],
    cfg: AgingConfig,
}

const fn preset(
    names: [&'static str; 5],
    decline_pct: u16,
    nf_influence_pct: u16,
    attribute_influence_pct: u16,
) -> Preset {
    Preset { names, cfg: AgingConfig { decline_pct, nf_influence_pct, attribute_influence_pct } }
}

const PRESETS: [Preset; 7] = [
    preset(["原版", "原版", "Vanilla", "기본", "バニラ"], 100, 0, 0),
    preset(["按能力值", "按能力值", "By rating", "능력치별", "能力値別"], 100, 0, 50),
    preset(["衰退減半", "衰退减半", "Half decline", "쇠퇴 절반", "衰え半減"], 50, 0, 0),
    preset(["重視天賦體能", "重视天赋体能", "NF matters", "NF 중시", "NF 重視"], 100, 50, 0),
    preset(["長青", "长青", "Longevity", "롱런", "長寿"], 60, 50, 0),
    preset(["嚴苛", "严苛", "Harsh", "가혹", "厳しめ"], 150, 0, 0),
    preset(["不衰退", "不衰退", "No decline", "쇠퇴 없음", "衰えなし"], 0, 0, 0),
];

fn pick5(lang: Lang, s: [&'static str; 5]) -> &'static str {
    crate::i18n::pick(lang, s[0], s[1], s[2], s[3], s[4])
}

fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(6.))
        .child(div().text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::INK)).child(title))
}

fn body(text: impl Into<SharedString>) -> Div {
    div().text_size(u(11.)).line_height(u(16.)).text_color(c(tok::MUTED)).child(text.into())
}

fn mono(text: impl Into<SharedString>) -> Div {
    div()
        .px(u(8.))
        .py(u(6.))
        .rounded(u(6.))
        .bg(c(tok::CODE_BG))
        .font_family(FONT_MONO)
        .text_size(u(10.5))
        .text_color(c(tok::INK))
        .child(text.into())
}

impl TunerApp {
    fn aging_cfg_path(&self) -> Option<PathBuf> {
        self.fm27_info.as_ref().map(|i| aging_path(&i.path))
    }

    pub(crate) fn aging_is_dirty(&self) -> bool {
        self.aging_draft != self.aging_on_disk.unwrap_or_default()
    }

    /// Re-reads the deployed file; an untouched draft follows it, unapplied edits are kept.
    pub(crate) fn reload_aging_from_disk(&mut self) {
        let follow = !self.aging_is_dirty();
        self.aging_read_error = None;
        let Some(path) = self.aging_cfg_path() else { return };
        match read_aging_cfg(&path) {
            Ok(found) => {
                self.aging_on_disk = found;
                if follow {
                    self.aging_draft = found.unwrap_or_default();
                }
            }
            Err(e) => self.aging_read_error = Some(format!("{}: {e}", path.display())),
        }
    }

    fn aging_step(&mut self, field: Field, up: bool, cx: &mut Context<Self>) {
        let (slot, max) = match field {
            Field::Decline => (&mut self.aging_draft.decline_pct, MAX_DECLINE_PCT),
            Field::NfInfluence => (&mut self.aging_draft.nf_influence_pct, MAX_NF_INFLUENCE_PCT),
            Field::AttributeInfluence => (&mut self.aging_draft.attribute_influence_pct, MAX_ATTRIBUTE_INFLUENCE_PCT),
        };
        *slot = if up { slot.saturating_add(STEP).min(max) } else { slot.saturating_sub(STEP) };
        cx.notify();
    }

    fn action_apply_aging(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.aging_cfg_path() else {
            let msg = self.t(
                "找不到 FM27 安裝路徑。",
                "找不到 FM27 安装路径。",
                "FM27 install folder not found.",
                "FM27 설치 폴더를 찾을 수 없습니다.",
                "FM27 のインストール先が見つかりません。",
            );
            self.set_toast(ToastKind::Error, msg, None, cx);
            return;
        };
        if !path.parent().is_some_and(Path::is_dir) {
            let msg = self.t(
                "請先部署 Mod，再套用衰退設定。",
                "请先部署 Mod，再应用衰退设置。",
                "Deploy the mod first, then apply the decline settings.",
                "먼저 모드를 배포한 뒤 쇠퇴 설정을 적용하세요.",
                "先に Mod をデプロイしてから衰え設定を適用してください。",
            );
            self.set_toast(ToastKind::Warning, msg, None, cx);
            return;
        }
        match write_aging_cfg(&path, self.aging_draft) {
            Ok(()) => {
                self.aging_on_disk = Some(self.aging_draft);
                self.aging_read_error = None;
                let msg = self.t(
                    "已寫入 aging.cfg — 遊戲內約 1 秒後生效。",
                    "已写入 aging.cfg — 游戏内约 1 秒后生效。",
                    "aging.cfg saved — the running game picks it up within ~1 s.",
                    "aging.cfg 저장 완료 — 실행 중인 게임에 약 1초 내 적용됩니다.",
                    "aging.cfg を保存しました — 起動中のゲームに約 1 秒で反映されます。",
                );
                self.set_toast(ToastKind::Success, msg, Some(path), cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, format!("{}: {e}", path.display()), None, cx),
        }
        cx.notify();
    }

    /// Top-nav dots: deployed non-vanilla file, then pending edits.
    pub(crate) fn aging_nav_status(&self) -> ([Option<u32>; 2], String) {
        let active = self.aging_on_disk.is_some_and(|cfg| !cfg.is_vanilla());
        let dirty = self.aging_is_dirty();
        let mut detail = match (self.aging_on_disk, active) {
            (Some(cfg), true) => match self.lang {
                Lang::ZhTw => format!(
                    "已儲存：衰退 {}% · NF {}% · 能力值 {}%",
                    cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                ),
                Lang::ZhCn => format!(
                    "已保存：衰退 {}% · NF {}% · 能力值 {}%",
                    cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                ),
                Lang::En => format!(
                    "Saved: decline {}% · NF {}% · rating {}%",
                    cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                ),
                Lang::Ko => format!(
                    "저장됨: 쇠퇴 {}% · NF {}% · 능력치 {}%",
                    cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                ),
                Lang::Ja => format!(
                    "保存済み：衰え {}% · NF {}% · 能力値 {}%",
                    cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                ),
            },
            _ => self.t("原版衰退", "原版衰退", "Vanilla decline", "기본 쇠퇴", "バニラの衰え").to_owned(),
        };
        if dirty {
            detail.push_str(" · ");
            detail.push_str(self.t(
                "有未套用的變更",
                "有未应用的更改",
                "unapplied changes",
                "미적용 변경",
                "未適用の変更",
            ));
        }
        let first = if active { tok::PRIMARY } else { tok::GHOST };
        ([Some(first), dirty.then_some(tok::BOOST)], detail)
    }

    fn render_aging_stepper(
        &self,
        id: &'static str,
        field: Field,
        value: u16,
        max: u16,
        (title, hint): (&'static str, &'static str),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let btn = |glyph: &'static str, enabled: bool, up: bool| {
            div()
                .id((id, usize::from(up)))
                .w(u(32.))
                .h(u(28.))
                .rounded(u(6.))
                .border_1()
                .text_size(u(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .when(!enabled, |d| d.bg(c(tok::SURFACE_SUBTLE)).border_color(c(tok::LINE)).text_color(c(tok::GHOST)))
                .when(enabled, |d| {
                    d.bg(c(tok::SURFACE))
                        .border_color(c(tok::LINE_STRONG))
                        .text_color(c(tok::INK))
                        .cursor(CursorStyle::PointingHand)
                        .hover(|st| st.border_color(c(tok::PRIMARY)).text_color(c(tok::PRIMARY)))
                        .on_click(cx.listener(move |this, _, _, cx| this.aging_step(field, up, cx)))
                })
                .child(glyph)
        };
        let fill = f32::from(value) / f32::from(max.max(1));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(u(5.))
            .child(div().text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::INK)).child(title))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(8.))
                    .child(btn("−", value > 0, false))
                    .child(
                        div()
                            .flex_1()
                            .h(u(28.))
                            .rounded(u(6.))
                            .bg(c(tok::SURFACE))
                            .border_1()
                            .border_color(c(tok::LINE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(u(13.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c(tok::INK))
                            .child(format!("{value}%")),
                    )
                    .child(btn("+", value < max, true)),
            )
            .child(
                div()
                    .h(u(4.))
                    .rounded(u(999.))
                    .bg(c(tok::TRACK))
                    .child(div().h_full().w(gpui::relative(fill)).rounded(u(999.)).bg(c(tok::PRIMARY))),
            )
            .child(body(hint))
            .into_any_element()
    }

    pub(crate) fn render_aging_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let draft = self.aging_draft;
        let dirty = self.aging_is_dirty();
        let status = match (self.aging_on_disk, dirty) {
            (_, true) => self.t(
                "有未套用的變更",
                "有未应用的更改",
                "Unapplied changes",
                "적용되지 않은 변경 사항",
                "未適用の変更あり",
            ),
            (None, false) => self.t(
                "未部署 aging.cfg（原版）",
                "未部署 aging.cfg（原版）",
                "No aging.cfg deployed (vanilla)",
                "aging.cfg 없음 (기본값)",
                "aging.cfg なし（バニラ）",
            ),
            (Some(_), false) => self.t(
                "與遊戲中的設定一致",
                "与游戏中的设置一致",
                "Matches the deployed file",
                "배포된 파일과 일치",
                "デプロイ済みファイルと一致",
            ),
        };
        let presets = PRESETS
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let cfg = p.cfg;
                let on = draft == cfg;
                div()
                    .id(("aging-preset", i))
                    .px(u(8.))
                    .py(u(3.))
                    .rounded(u(6.))
                    .border_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(u(6.))
                    .cursor(CursorStyle::PointingHand)
                    .when(on, |d| d.bg(c(tok::PRIMARY_SOFT)).border_color(c(tok::PRIMARY)))
                    .when(!on, |d| {
                        d.bg(c(tok::SURFACE)).border_color(c(tok::LINE)).hover(|s| s.border_color(c(tok::PRIMARY)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.aging_draft = cfg;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(u(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c(if on { tok::PRIMARY } else { tok::INK }))
                            .child(pick5(self.lang, p.names)),
                    )
                    .child(div().font_family(FONT_MONO).text_size(u(10.5)).text_color(c(tok::MUTED)).child(format!(
                        "{} · {} · {}",
                        cfg.decline_pct, cfg.nf_influence_pct, cfg.attribute_influence_pct
                    )))
            })
            .collect::<Vec<_>>();
        let apply_enabled = dirty || self.aging_on_disk.is_none();
        rail_frame()
            .child(rail_context_head(
                self.t("體能衰退", "体能衰退", "Physical decline", "신체 능력 쇠퇴", "フィジカルの衰え"),
                self.t(
                    "aging.cfg · 熱重載",
                    "aging.cfg · 热重载",
                    "aging.cfg · hot-reloaded",
                    "aging.cfg · 핫 리로드",
                    "aging.cfg · ホットリロード",
                ),
            ))
            .child(
                div()
                    .id("aging-rail-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(u(12.))
                    .pb(u(12.))
                    .flex()
                    .flex_col()
                    .gap(u(10.))
                    .child(self.render_aging_stepper(
                        "aging-decline",
                        Field::Decline,
                        draft.decline_pct,
                        MAX_DECLINE_PCT,
                        (
                            self.t("衰退幅度", "衰退幅度", "Decline rate", "쇠퇴 속도", "衰えの速さ"),
                            self.t(
                                "100% = 原版扣減，0% = 不扣減。",
                                "100% = 原版扣减，0% = 不扣减。",
                                "100% = FM’s loss. 0% = no loss.",
                                "100% = 기본 감소량, 0% = 감소 없음.",
                                "100% = 元の低下量、0% = 低下なし。",
                            ),
                        ),
                        cx,
                    ))
                    .child(self.render_aging_stepper(
                        "aging-nf",
                        Field::NfInfluence,
                        draft.nf_influence_pct,
                        MAX_NF_INFLUENCE_PCT,
                        (
                            self.t(
                                "天賦體能影響",
                                "天赋体能影响",
                                "Natural Fitness influence",
                                "타고난 체력 영향",
                                "持久力の素質の影響",
                            ),
                            self.t(
                                "高 NF 衰退更慢、低 NF 更快。100% 時 NF 20 不再衰退、NF 1 加倍。",
                                "高 NF 衰退更慢、低 NF 更快。100% 时 NF 20 不再衰退、NF 1 加倍。",
                                "High NF slows all losses. At 100%, NF 20 cancels them and NF 1 doubles them.",
                                "NF가 높을수록 느리게, 낮을수록 빠르게. 100%면 NF 20은 쇠퇴 없음, NF 1은 두 배.",
                                "NF が高いほど遅く、低いほど速く。100% で NF 20 は衰えなし、NF 1 は 2 倍。",
                            ),
                        ),
                        cx,
                    ))
                    .child(self.render_aging_stepper(
                        "aging-level",
                        Field::AttributeInfluence,
                        draft.attribute_influence_pct,
                        MAX_ATTRIBUTE_INFLUENCE_PCT,
                        (
                            self.t("能力值影響", "能力值影响", "Rating influence", "능력치 영향", "能力値の影響"),
                            self.t(
                                "每項屬性分別計算。高於 10.5 加速，低於則減緩。0% 關閉。",
                                "每项属性分别计算。高于 10.5 加速，低于则减缓。0% 关闭。",
                                "Faster above 10.5, slower below it. 0% turns this off.",
                                "각 능력치가 10.5보다 높으면 더 빠르게, 낮으면 더 느리게 감소합니다. 0%는 꺼짐입니다.",
                                "各能力値が 10.5 より高いと速く、低いと遅く低下します。0% で無効。",
                            ),
                        ),
                        cx,
                    ))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(u(4.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).child(self.t(
                                        "預設",
                                        "预设",
                                        "Presets",
                                        "프리셋",
                                        "プリセット",
                                    )))
                                    .child(body(self.t(
                                        "衰退 · NF · 能力值 (%)",
                                        "衰退 · NF · 能力值 (%)",
                                        "Decline · NF · Rating (%)",
                                        "쇠퇴 · NF · 능력치 (%)",
                                        "衰え · NF · 能力値 (%)",
                                    ))),
                            )
                            .children(presets),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .p(u(12.))
                    .border_t_1()
                    .border_color(c(tok::LINE))
                    .flex()
                    .flex_col()
                    .gap(u(6.))
                    .child(
                        div()
                            .text_size(u(10.5))
                            .text_color(c(if dirty { tok::BOOST_INK } else { tok::MUTED }))
                            .child(status),
                    )
                    .children(
                        self.aging_read_error
                            .clone()
                            .map(|e| div().text_size(u(10.5)).text_color(c(tok::ERR)).child(e)),
                    )
                    .child(
                        div()
                            .id("aging-apply")
                            .h(u(32.))
                            .rounded(u(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(u(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(apply_enabled, |d| {
                                d.bg(c(tok::PRIMARY))
                                    .text_color(c(tok::PRIMARY_INK))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.bg(c(tok::PRIMARY_HOVER)))
                                    .on_click(cx.listener(|this, _, _, cx| this.action_apply_aging(cx)))
                            })
                            .when(!apply_enabled, |d| d.bg(c(tok::FILL)).text_color(c(tok::GHOST)))
                            .child(self.t("套用到遊戲", "应用到游戏", "Apply to game", "게임에 적용", "ゲームに適用")),
                    ),
            )
            .into_any_element()
    }

    fn render_aging_input(&self, field: PreviewField, cx: &mut Context<Self>) -> Div {
        let sample = self.aging_preview.scenario;
        let (id, label, value, min, max) = match field {
            PreviewField::Start => (
                "aging-start",
                self.t("初始能力值", "初始能力值", "Starting rating", "시작 능력치", "初期能力値"),
                sample.start,
                1,
                20,
            ),
            PreviewField::Fitness => (
                "aging-fitness",
                self.t("天賦體能 (NF)", "天赋体能 (NF)", "Natural Fitness", "타고난 체력", "基礎体力 (NF)"),
                sample.fitness,
                1,
                20,
            ),
            PreviewField::Baseline => (
                "aging-baseline",
                self.t(
                    "每季基準扣減（點）",
                    "每季基准扣减（点）",
                    "Baseline loss / season (pts)",
                    "시즌당 기준 감소량 (점)",
                    "基準低下量 (点/シーズン)",
                ),
                sample.loss_tenths,
                0,
                30,
            ),
        };
        let view = StepView {
            id: id.into(),
            text: match field {
                PreviewField::Baseline => format!("{:.1}", f64::from(value) / 10.0),
                _ => value.to_string(),
            },
            placeholder: false,
            editing: false,
            typable: false,
            selected: false,
            changed: false,
            error: false,
            can_down: value > min,
            can_up: value < max,
        };
        let step = move |delta: i8| {
            move |this: &mut Self, _: &gpui::MouseDownEvent, _: &mut gpui::Window, cx: &mut Context<Self>| {
                let sample = &mut this.aging_preview.scenario;
                let slot = match field {
                    PreviewField::Start => &mut sample.start,
                    PreviewField::Fitness => &mut sample.fitness,
                    PreviewField::Baseline => &mut sample.loss_tenths,
                };
                *slot = slot.saturating_add_signed(delta).clamp(min, max);
                cx.notify();
            }
        };
        div().flex_1().min_w_0().flex().flex_col().gap(u(4.)).child(body(label)).child(self.render_step_field(
            view,
            step(-1),
            step(1),
            |_, _, _, _| {},
            cx,
        ))
    }

    pub(crate) fn render_aging_bench(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let curves = self.aging_preview.curves(self.aging_draft, self.aging_on_disk);
        let legend = |color: u32, dashed: bool, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(u(5.))
                .child(
                    div()
                        .w(u(16.))
                        .h(u(if dashed { 0. } else { 3. }))
                        .when(dashed, |d| d.border_t_2().border_dashed().border_color(c(color)))
                        .when(!dashed, |d| d.bg(c(color)).rounded(u(2.))),
                )
                .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child(label))
        };
        let swatch = |color: u32, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(u(5.))
                .child(div().w(u(12.)).h(u(10.)).rounded(u(2.)).bg(crate::tokens::ca(color)))
                .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child(label))
        };
        bench_frame()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(u(2.))
                    .child(
                        div().text_size(u(15.)).font_weight(FontWeight::BOLD).text_color(c(tok::INK)).child(self.t(
                            "10 個賽季的平均能力值（1–20）",
                            "10 个赛季的平均能力值（1–20）",
                            "Mean physical rating over 10 seasons (1–20)",
                            "10시즌 동안의 평균 신체 능력치 (1–20)",
                            "10 シーズンの平均フィジカル能力値（1–20）",
                        )),
                    )
                    .child(body(self.t(
                        "以下數值僅供預覽。每季基準扣減是你的假設，並非 FM 實測值。",
                        "以下数值仅供预览。每季基准扣减是你的假设，并非 FM 实测值。",
                        "Preview only. The baseline is your estimate of a season’s loss, not a rate measured in FM.",
                        "아래 값은 미리보기 전용입니다. 시즌당 기준 감소량은 FM 실측값이 아닌 가정입니다.",
                        "以下はプレビュー専用です。シーズンごとの基準低下量は仮定であり、FM の実測値ではありません。",
                    ))),
            )
            .child(
                div().flex().items_end().gap(u(12.))
                    .child(self.render_aging_input(PreviewField::Start, cx))
                    .child(self.render_aging_input(PreviewField::Fitness, cx))
                    .child(self.render_aging_input(PreviewField::Baseline, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(u(12.))
                    .child(legend(tok::PRIMARY, false, self.t("調整後", "调整后", "Tuned", "조정 후", "調整後")))
                    .child(legend(tok::GHOST_INK, true, self.t("基準", "基准", "Baseline", "기준", "基準")))
                    .when(curves.saved.is_some(), |d| {
                        d.child(legend(tok::ROLL, true, self.t("已儲存", "已保存", "Saved", "저장됨", "保存済み")))
                    })
                    .child(swatch(tok::NERF_AREA_A, self.t("高於基準", "高于基准", "Above baseline", "기준보다 높음", "基準より高い")))
                    .child(swatch(tok::BOOST_AREA_A, self.t("低於基準", "低于基准", "Below baseline", "기준보다 낮음", "基準より低い"))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(u(270.))
                    .rounded(u(10.))
                    .border_1()
                    .border_color(c(tok::LINE))
                    .overflow_hidden()
                    .child(render_aging_curve(curves, self.lang)),
            )
            .child(body(self.t(
                "「累計下降」是調整後的平均能力值相對於初始值的總降幅。預覽中的 NF 固定不變。",
                "「累计下降」是调整后的平均能力值相对于初始值的总降幅。预览中的 NF 固定不变。",
                "Lost shows the total points lost from the starting rating with your settings. Natural Fitness stays fixed in this preview.",
                "누적 감소는 조정 후 시작 능력치에서 잃은 평균 점수입니다. 미리보기에서 타고난 체력은 고정됩니다.",
                "累計低下は調整後に初期能力値から失った点数の平均です。プレビューでは基礎体力を固定します。",
            )))
            .into_any_element()
    }

    pub(crate) fn render_aging_dossier(&self) -> AnyElement {
        let chips = PHYSICAL_ATTR_INDICES.into_iter().map(|index| {
            div()
                .px(u(6.))
                .py(u(2.))
                .rounded(u(5.))
                .bg(c(tok::FILL))
                .text_size(u(10.5))
                .text_color(c(tok::INK))
                .child(attr_name((PLAYER_BLOCK_POSITIONS + index) as i32, self.lang))
        });
        dossier_frame_w(336.)
            .child(
                div()
                    .id("aging-dossier-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(u(14.))
                    .flex()
                    .flex_col()
                    .gap(u(16.))
                    .child(section(self.t("如何解讀平均值", "如何解读平均值", "Reading the averages", "평균값 읽기", "平均値の見方")).child(body(self.t(
                        "比較同一項屬性在相同條件下的走勢。每季 365 天，每天有機會損失 0.2 點。曲線按機率加權所有可能的扣減與取整結果，不包含成長。",
                        "比较同一项属性在相同条件下的走势。每季 365 天，每天有机会损失 0.2 点。曲线按概率加权所有可能的扣减与取整结果，不包含成长。",
                        "All lines start with the same attribute. Each day of a 365-day season has a chance of a 0.2-point baseline loss. The chart averages all possible losses and rounding outcomes, without gains.",
                        "같은 능력치로 시작해 시즌당 365일 동안 매일 0.2점이 감소할 가능성을 가정합니다. 상승을 제외하고 감소와 반올림 결과를 확률에 따라 평균합니다.",
                        "同じ能力値から始め、1 シーズン 365 日、毎日 0.2 点低下する可能性を仮定します。成長は含めず、低下と丸めの結果を確率で加重平均します。",
                    ))))
                    .child(section(self.t("運作方式", "运作方式", "How it works", "작동 방식", "仕組み")).child(body(self.t(
                        "FM 每天對每位未凍結屬性的球員執行一次成長計算。外掛在計算前後讀取球員屬性，只依你的設定縮放體能屬性的下降。成長、技術、心理屬性以及 CA/PA 都不受影響。",
                        "FM 每天对每位未冻结属性的球员执行一次成长计算。插件在计算前后读取球员属性，只按你的设置缩放体能属性的下降。成长、技术、心理属性以及 CA/PA 都不受影响。",
                        "Once a day FM runs one progression routine for every player whose attributes are not frozen. The hook reads the player's attributes before and after it and rescales only the physical decreases. Gains, technical and mental attributes, CA and PA are left alone.",
                        "FM은 매일 속성이 고정되지 않은 모든 선수에게 성장 계산을 한 번 실행합니다. 훅은 계산 전후의 능력치를 읽어 신체 능력 감소분만 설정에 따라 조정합니다. 상승, 기술·정신 능력치, CA/PA는 건드리지 않습니다.",
                        "FM は毎日、能力値が凍結されていない全選手に成長処理を 1 回実行します。フックは処理の前後で能力値を読み取り、フィジカルの低下分だけを設定に応じて調整します。上昇、テクニカル・メンタル能力値、CA/PA には触れません。",
                    ))))
                    .child(
                        section(self.t("受影響的屬性", "受影响的属性", "Affected attributes", "적용 능력치", "対象の能力値"))
                            .child(div().flex().flex_wrap().gap(u(4.)).children(chips)),
                    )
                    .child(
                        section(self.t("能力值影響", "能力值影响", "Rating influence", "능력치 영향", "能力値の影響"))
                            .child(body(self.t(
                                "設為 50% 時，能力值 20 的扣減增加一半，能力值 1 的扣減減半。每次依下降前的能力值重新計算，與衰退幅度和額外 NF 影響相乘。",
                                "设为 50% 时，能力值 20 的扣减增加一半，能力值 1 的扣减减半。每次依下降前的能力值重新计算，与衰退幅度和额外 NF 影响相乘。",
                                "At 50% influence, the multiplier ranges from 0.5 at rating 1 to 1.5 at rating 20. It combines with the decline rate and extra NF effect. Each drop uses the rating just before it.",
                                "영향이 50%일 때 능력치 20은 감소량이 1.5배, 1은 절반입니다. 매번 감소 직전의 능력치로 계산한 배율을 쇠퇴 속도와 추가 NF 효과에 곱합니다.",
                                "影響が 50% の場合、能力値 20 では低下量が 1.5 倍、1 では半分です。低下直前の能力値で毎回倍率を計算し、衰えの速さと追加の NF 効果に掛けます。",
                            ))),
                    )
                    .child(
                        section(self.t("在遊戲中確認", "在游戏中确认", "Verify in game", "게임에서 확인", "ゲーム内で確認"))
                            .child(body(self.t(
                                "在測試存檔中推進幾天，然後查看 FM27EngineTuner.log：",
                                "在测试存档中推进几天，然后查看 FM27EngineTuner.log：",
                                "Advance a few days on a test save, then check FM27EngineTuner.log:",
                                "테스트 세이브에서 며칠 진행한 뒤 FM27EngineTuner.log를 확인하세요:",
                                "テスト用セーブで数日進めてから FM27EngineTuner.log を確認してください：",
                            )))
                            .child(mono("Physical decline hook installed …\nPhysical decline: …\nPhysical decline rescaled …")),
                    )
                    .child(section(self.t("限制", "限制", "Limits", "제한", "制限")).child(body(self.t(
                        "僅限 Windows。只調整每日成長流程中的下降；其他流程（若有）造成的下降不受影響。",
                        "仅限 Windows。只调整每日成长流程中的下降；其他流程（如有）造成的下降不受影响。",
                        "Windows only. Only decreases made by the daily progression are scaled; drops from any other process are not.",
                        "Windows 전용. 일일 성장 처리에서 생긴 감소만 조정하며, 다른 처리에서 생긴 감소는 조정하지 않습니다.",
                        "Windows のみ。日次成長処理による低下だけを調整し、それ以外の処理による低下は対象外です。",
                    )))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_file_round_trips_and_missing_file_reads_as_vanilla() {
        let dir = std::env::temp_dir().join(format!("fm27-aging-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(AGING_CFG_FILE_NAME);
        let _ = std::fs::remove_file(&path);
        assert_eq!(read_aging_cfg(&path), Ok(None));
        let cfg = AgingConfig { decline_pct: 40, nf_influence_pct: 70, attribute_influence_pct: 50 };
        write_aging_cfg(&path, cfg).unwrap();
        assert_eq!(read_aging_cfg(&path), Ok(Some(cfg)));
        assert!(!path.with_extension("cfg.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn presets_are_distinct_valid_and_start_with_vanilla() {
        assert!(PRESETS[0].cfg.is_vanilla());
        for (i, a) in PRESETS.iter().enumerate() {
            assert_eq!(a.cfg, a.cfg.clamped());
            assert!(PRESETS[i + 1..].iter().all(|b| b.cfg != a.cfg));
        }
    }
}
