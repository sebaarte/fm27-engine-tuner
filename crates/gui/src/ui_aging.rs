//! Top-bar popover for `aging.cfg` (physical decline + Natural Fitness weight), read by the
//! native hook's daily-progression detour and hot-reloaded about once a second.

use crate::app::{OpenModal, ToastKind, TunerApp};
use crate::packager::PLUGIN_DIR_NAME;
use crate::tokens::{FONT_MONO, c, floating_shadow_scaled, tok, u};
use fm27_tuner_core::aging::{MAX_DECLINE_PCT, MAX_NF_INFLUENCE_PCT};
use fm27_tuner_core::{AGING_CFG_FILE_NAME, AgingConfig};
use gpui::{AnyElement, Context, CursorStyle, FontWeight, IntoElement, MouseButton, div, prelude::*};
use std::path::{Path, PathBuf};

const STEP: u16 = 10;

pub fn aging_path(game_dir: &Path) -> PathBuf {
    crate::packager::bepinex_root(game_dir)
        .join("plugins")
        .join(PLUGIN_DIR_NAME)
        .join(AGING_CFG_FILE_NAME)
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
}

impl TunerApp {
    fn aging_cfg_path(&self) -> Option<PathBuf> {
        self.fm27_info.as_ref().map(|i| aging_path(&i.path))
    }

    pub(crate) fn action_toggle_aging(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        if self.modal == Some(OpenModal::Aging) {
            self.modal = None;
            cx.notify();
            return;
        }
        self.aging_on_disk = None;
        self.aging_draft = AgingConfig::default();
        if let Some(path) = self.aging_cfg_path() {
            match read_aging_cfg(&path) {
                Ok(found) => {
                    self.aging_on_disk = found;
                    self.aging_draft = found.unwrap_or_default();
                }
                Err(e) => self.set_toast(ToastKind::Warning, format!("{}: {e}", path.display()), None, cx),
            }
        }
        self.modal = Some(OpenModal::Aging);
        cx.notify();
    }

    fn aging_step(&mut self, field: Field, up: bool, cx: &mut Context<Self>) {
        let (slot, max) = match field {
            Field::Decline => (&mut self.aging_draft.decline_pct, MAX_DECLINE_PCT),
            Field::NfInfluence => (&mut self.aging_draft.nf_influence_pct, MAX_NF_INFLUENCE_PCT),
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
                .id((id, if up { 1usize } else { 0usize }))
                .w(u(32.))
                .h(u(28.))
                .rounded(u(6.))
                .border_1()
                .text_size(u(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .when(!enabled, |d| {
                    d.bg(c(tok::SURFACE_SUBTLE)).border_color(c(tok::LINE)).text_color(c(tok::GHOST))
                })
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
        div()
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
                            .bg(c(tok::SURFACE_SUBTLE))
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
            .child(div().text_size(u(10.5)).text_color(c(tok::MUTED)).child(hint))
            .into_any_element()
    }

    pub(crate) fn render_aging_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = self.last_scale_out.effective_scale;
        let draft = self.aging_draft;
        let dirty = self.aging_on_disk != Some(draft);
        let preview = format!(
            "NF 20 → {:.0}% · NF 10 → {:.0}% · NF 1 → {:.0}%",
            draft.loss_multiplier(100) * 100.0,
            draft.loss_multiplier(50) * 100.0,
            draft.loss_multiplier(5) * 100.0
        );
        let status = match self.aging_on_disk {
            None => self.t("未部署 aging.cfg（原版）", "未部署 aging.cfg（原版）", "No aging.cfg deployed (vanilla)", "aging.cfg 없음 (기본값)", "aging.cfg なし（バニラ）"),
            Some(_) if dirty => self.t("有未套用的變更", "有未应用的更改", "Unapplied changes", "적용되지 않은 변경 사항", "未適用の変更あり"),
            Some(_) => self.t("與遊戲中的設定一致", "与游戏中的设置一致", "Matches the deployed file", "배포된 파일과 일치", "デプロイ済みファイルと一致"),
        };
        let action_btn = |id: &'static str, label: &'static str, primary: bool| {
            div()
                .id(id)
                .h(u(28.))
                .px(u(12.))
                .rounded(u(6.))
                .border_1()
                .text_size(u(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .cursor(CursorStyle::PointingHand)
                .when(primary, |d| d.bg(c(tok::PRIMARY)).border_color(c(tok::PRIMARY)).text_color(c(tok::SURFACE)))
                .when(!primary, |d| {
                    d.bg(c(tok::SURFACE))
                        .border_color(c(tok::LINE_STRONG))
                        .text_color(c(tok::INK))
                        .hover(|st| st.border_color(c(tok::PRIMARY)).text_color(c(tok::PRIMARY)))
                })
                .child(label)
        };

        div()
            .id("aging-popover")
            .absolute()
            .top(u(50.))
            .right(u(300.))
            .w(u(340.))
            .bg(c(tok::SURFACE))
            .border_1()
            .border_color(c(tok::LINE))
            .rounded(u(10.))
            .shadow(floating_shadow_scaled(s))
            .overflow_hidden()
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(u(12.))
                    .py(u(9.))
                    .border_b_1()
                    .border_color(c(tok::LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(u(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(tok::INK))
                            .child(self.t("體能衰退", "体能衰退", "Physical decline", "신체 능력 쇠퇴", "フィジカルの衰え")),
                    )
                    .child(self.render_close_x("aging-close", cx)),
            )
            .child(
                div()
                    .p(u(12.))
                    .flex()
                    .flex_col()
                    .gap(u(12.))
                    .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child(self.t(
                        "調整 FM 每日成長流程對加速、強壯、耐力、速度、彈跳、平衡、敏捷與天賦體能的扣減幅度。只影響下降，不影響成長。",
                        "调整 FM 每日成长流程对加速、强壮、耐力、速度、弹跳、平衡、敏捷与天赋体能的扣减幅度。只影响下降，不影响成长。",
                        "Scales the losses FM's daily progression applies to Acceleration, Strength, Stamina, Pace, Jumping Reach, Balance, Agility and Natural Fitness. Gains are never touched.",
                        "FM 일일 성장 처리에서 가속, 몸싸움, 지구력, 주력, 점프, 밸런스, 민첩성, 타고난 체력이 깎이는 양을 조절합니다. 상승에는 영향이 없습니다.",
                        "FM の日次成長処理で加速・強さ・スタミナ・スピード・ジャンプ・バランス・敏捷性・持久力の素質が下がる量を調整します。上昇には影響しません。",
                    )))
                    .child(self.render_aging_stepper(
                        "aging-decline",
                        Field::Decline,
                        draft.decline_pct,
                        MAX_DECLINE_PCT,
                        (self.t("衰退幅度", "衰退幅度", "Decline rate", "쇠퇴 속도", "衰えの速さ"),
                        self.t(
                            "保留遊戲原本扣減的百分比：100% = 原版，0% = 不再衰退，200% = 兩倍。",
                            "保留游戏原本扣减的百分比：100% = 原版，0% = 不再衰退，200% = 两倍。",
                            "Share of the game's own loss kept: 100% = vanilla, 0% = no decline, 200% = twice as fast.",
                            "게임 원래 감소량 중 유지할 비율: 100% = 기본, 0% = 쇠퇴 없음, 200% = 두 배.",
                            "ゲーム本来の低下量を残す割合：100% = バニラ、0% = 衰えなし、200% = 2 倍。",
                        )),
                        cx,
                    ))
                    .child(self.render_aging_stepper(
                        "aging-nf",
                        Field::NfInfluence,
                        draft.nf_influence_pct,
                        MAX_NF_INFLUENCE_PCT,
                        (self.t("天賦體能影響", "天赋体能影响", "Natural Fitness influence", "타고난 체력 영향", "持久力の素質の影響"),
                        self.t(
                            "在原版之上額外加權：100% 時 NF 20 抵銷衰退、NF 1 衰退加倍；0% = 原版。",
                            "在原版之上额外加权：100% 时 NF 20 抵消衰退、NF 1 衰退加倍；0% = 原版。",
                            "Extra weight on top of vanilla: at 100%, NF 20 cancels the loss and NF 1 doubles it; 0% = vanilla.",
                            "기본값 위에 추가 가중치: 100%이면 NF 20은 쇠퇴 상쇄, NF 1은 두 배; 0% = 기본.",
                            "バニラに上乗せする重み：100% で NF 20 は衰えを打ち消し、NF 1 は 2 倍；0% = バニラ。",
                        )),
                        cx,
                    ))
                    .child(
                        div()
                            .px(u(8.))
                            .py(u(6.))
                            .rounded(u(6.))
                            .bg(c(tok::SURFACE_SUBTLE))
                            .font_family(FONT_MONO)
                            .text_size(u(11.))
                            .text_color(c(tok::INK))
                            .child(preview),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(u(8.))
                            .child(div().text_size(u(10.5)).text_color(c(if dirty { tok::BOOST_INK } else { tok::MUTED })).child(status))
                            .child(
                                div()
                                    .flex()
                                    .gap(u(6.))
                                    .child(
                                        action_btn("aging-reset", self.t("原版", "原版", "Vanilla", "기본값", "バニラ"), false).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.aging_draft = AgingConfig::default();
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        action_btn("aging-apply", self.t("套用", "应用", "Apply", "적용", "適用"), true)
                                            .on_click(cx.listener(|this, _, _, cx| this.action_apply_aging(cx))),
                                    ),
                            ),
                    ),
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
        let cfg = AgingConfig { decline_pct: 40, nf_influence_pct: 70 };
        write_aging_cfg(&path, cfg).unwrap();
        assert_eq!(read_aging_cfg(&path), Ok(Some(cfg)));
        assert!(!path.with_extension("cfg.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
