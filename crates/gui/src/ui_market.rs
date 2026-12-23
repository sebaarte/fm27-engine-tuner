//! Market value workspace. Preview inputs never go into market.cfg.

use crate::app::{ToastKind, TunerApp, installed_levers_path};
use crate::i18n::{Lang, pick};
use crate::packager::{FILE_CSHARP_DLL, FILE_NATIVE_DLL, write_sibling_cfg};
use crate::tokens::{FONT_MONO, c, tok, u};
use crate::ui_kit::StepView;
use crate::ui_top_nav::format_thousands;
use crate::ui_ws_switch::{bench_frame, dossier_frame_w, rail_context_head, rail_frame};
use fm27_tuner_core::market::{MARKET_CFG_FILE_NAME, MarketConfig};
use gpui::{AnyElement, Context, CursorStyle, Div, FontWeight, SharedString, div, prelude::*, relative};
use std::path::{Path, PathBuf};

pub(crate) struct MarketDesk {
    draft: MarketConfig,
    saved: Option<MarketConfig>,
    error: Option<String>,
    sample_ca: u8,
    sample_pa: u8,
}

impl Default for MarketDesk {
    fn default() -> Self {
        Self {
            draft: MarketConfig::default(),
            saved: None,
            error: None,
            sample_ca: 130,
            sample_pa: 155,
        }
    }
}

fn market_path(game: &Path) -> PathBuf {
    installed_levers_path(game).with_file_name(MARKET_CFG_FILE_NAME)
}

impl MarketDesk {
    fn dirty(&self) -> bool {
        self.draft != self.saved.unwrap_or_default()
    }

    fn load(&mut self, game: &Path) {
        let path = market_path(game);
        match MarketConfig::read(&path) {
            Ok(found) => {
                if !self.dirty() {
                    self.draft = found.unwrap_or_default();
                }
                self.saved = found;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{}: {e}", path.display())),
        }
    }

    fn apply(&mut self, game: &Path, lang: Lang) -> Result<PathBuf, String> {
        let path = market_path(game);
        let hook = path.with_file_name(FILE_NATIVE_DLL);
        let update = pick(
            lang,
            "請先部署新版 FM27 Engine Tuner。",
            "请先部署新版 FM27 Engine Tuner。",
            "Deploy the updated FM27 Engine Tuner plugin first.",
            "먼저 최신 FM27 Engine Tuner 플러그인을 배포하세요.",
            "先に最新版の FM27 Engine Tuner を配備してください。",
        );
        if !path.with_file_name(FILE_CSHARP_DLL).is_file() || !hook.is_file() {
            return Err(update.into());
        }
        let bytes = std::fs::read(&hook).map_err(|e| format!("{}: {e}", hook.display()))?;
        let exports = crate::pe_exports::hook_export_names(&bytes).map_err(|e| format!("{}: {e}", hook.display()))?;
        if !exports.iter().any(|s| s == "fm27_hook_market_value_version") {
            return Err(update.into());
        }
        let disk = MarketConfig::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if disk != self.saved {
            return Err(pick(
                lang,
                "market.cfg 已變更，請重新開啟分頁。",
                "market.cfg 已更改，请重新打开选项卡。",
                "market.cfg changed on disk. Reopen the tab to review it.",
                "market.cfg가 변경되었습니다. 탭을 다시 여세요.",
                "market.cfg が変更されました。タブを開き直してください。",
            )
            .into());
        }
        write_sibling_cfg(&path, &self.draft.serialize()).map_err(|e| format!("{}: {e}", path.display()))?;
        self.saved = Some(self.draft);
        self.error = None;
        Ok(path)
    }
}

#[derive(Clone, Copy)]
enum Field {
    Country,
    Ca,
    Pa,
    Rep,
    SampleCa,
    SamplePa,
}

impl Field {
    fn value(self, desk: &MarketDesk) -> u8 {
        match self {
            Self::Country => desk.draft.country_pct,
            Self::Ca => desk.draft.ca_weight,
            Self::Pa => desk.draft.pa_weight,
            Self::Rep => desk.draft.reputation_weight,
            Self::SampleCa => desk.sample_ca,
            Self::SamplePa => desk.sample_pa,
        }
    }

    fn bounds(self, desk: &MarketDesk) -> (u8, u8) {
        match self {
            Self::SampleCa => (1, desk.sample_pa),
            Self::SamplePa => (desk.sample_ca, 200),
            Self::Country => (0, 100),
            _ => {
                let value = self.value(desk);
                let last = desk.draft.total_weight() == u32::from(value);
                (if last { value.min(5) } else { 0 }, 100)
            }
        }
    }

    fn step(self, desk: &mut MarketDesk, delta: i8) {
        let (min, max) = self.bounds(desk);
        let next = self.value(desk).saturating_add_signed(delta).clamp(min, max);
        match self {
            Self::Country => desk.draft.country_pct = next,
            Self::Ca => desk.draft.ca_weight = next,
            Self::Pa => desk.draft.pa_weight = next,
            Self::Rep => desk.draft.reputation_weight = next,
            Self::SampleCa => desk.sample_ca = next,
            Self::SamplePa => desk.sample_pa = next,
        }
    }
}

fn note(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(u(11.5))
        .line_height(u(17.))
        .text_color(c(tok::MUTED))
        .child(text.into())
}

fn heading(text: &'static str) -> Div {
    div()
        .text_size(u(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(tok::INK))
        .child(text)
}

impl TunerApp {
    pub(crate) fn reload_market(&mut self) {
        if let Some(info) = &self.fm27_info {
            self.ws.market.load(&info.path);
        }
    }

    pub(crate) fn market_status(&self) -> ([Option<u32>; 2], &'static str) {
        let desk = &self.ws.market;
        let active = desk.saved.is_some_and(|cfg| !cfg.is_vanilla());
        let status = if !cfg!(all(windows, target_arch = "x86_64")) {
            self.t(
                "此平台僅供預覽",
                "此平台仅供预览",
                "Preview only on this platform",
                "이 플랫폼에서는 미리보기만 가능",
                "この環境ではプレビューのみ",
            )
        } else if desk.error.is_some() {
            self.t(
                "請修正 market.cfg",
                "请修正 market.cfg",
                "Fix market.cfg",
                "market.cfg를 수정하세요",
                "market.cfg を修正してください",
            )
        } else if desk.dirty() {
            self.t(
                "尚未套用變更",
                "尚未应用更改",
                "Unapplied changes",
                "미적용 변경 사항",
                "未適用の変更",
            )
        } else if active {
            self.t(
                "已儲存自訂身價",
                "已保存自定义身价",
                "Custom pricing saved",
                "사용자 설정 저장됨",
                "カスタム設定を保存済み",
            )
        } else {
            self.t(
                "尚未啟用自訂身價",
                "尚未启用自定义身价",
                "Custom pricing off",
                "사용자 설정 꺼짐",
                "カスタム設定はオフ",
            )
        };
        let dot = if desk.error.is_some() {
            tok::ERR
        } else if active {
            tok::PRIMARY
        } else {
            tok::GHOST
        };
        ([Some(dot), desk.dirty().then_some(tok::BOOST)], status)
    }

    fn apply_market(&mut self, cx: &mut Context<Self>) {
        let Some(info) = &self.fm27_info else {
            let msg = self.t(
                "請先選擇 FM27 安裝位置。",
                "请先选择 FM27 安装位置。",
                "Select your FM27 installation in Deploy first.",
                "먼저 FM27 설치 폴더를 선택하세요.",
                "先に FM27 のインストール先を選択してください。",
            );
            self.set_toast(ToastKind::Error, msg, None, cx);
            return;
        };
        match self.ws.market.apply(&info.path, self.lang) {
            Ok(path) => {
                let msg = self.t(
                    "已儲存 market.cfg，請重新啟動 FM27。",
                    "已保存 market.cfg，请重启 FM27。",
                    "market.cfg saved. Restart FM27.",
                    "market.cfg 저장 완료. FM27을 다시 시작하세요.",
                    "market.cfg を保存しました。FM27 を再起動してください。",
                );
                self.set_toast(ToastKind::Success, msg, Some(path), cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, e, None, cx),
        }
        cx.notify();
    }

    fn market_stepper(&self, field: Field, label: &'static str, cx: &mut Context<Self>) -> Div {
        let desk = &self.ws.market;
        let value = field.value(desk);
        let (min, max) = field.bounds(desk);
        let view = StepView {
            id: format!("market-step-{}", field as u8).into(),
            text: if matches!(field, Field::Country) {
                format!("{value}%")
            } else {
                value.to_string()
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
                field.step(&mut this.ws.market, delta);
                cx.notify();
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(u(4.))
            .child(note(label))
            .child(self.render_step_field(view, step(-5), step(5), |_, _, _, _| {}, cx))
    }

    pub(crate) fn render_market_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.market;
        let can_apply =
            cfg!(all(windows, target_arch = "x86_64")) && desk.error.is_none() && desk.saved != Some(desk.draft);
        let presets = [
            (
                "market-ability",
                MarketConfig::ABILITY_FIRST,
                self.t(
                    "能力優先（預設）",
                    "能力优先（默认）",
                    "Ability first (default)",
                    "능력 우선 (기본)",
                    "能力優先（既定）",
                ),
                "20% · CA 60 / PA 25 / Rep 15",
            ),
            (
                "market-original",
                MarketConfig::VANILLA,
                self.t("原版", "原版", "Original FM", "원본 FM", "FM 標準"),
                self.t(
                    "完全沿用遊戲計算",
                    "完全沿用游戏计算",
                    "Keep FM's calculation",
                    "FM 계산 유지",
                    "FM の計算を使用",
                ),
            ),
        ];
        rail_frame()
            .child(rail_context_head(
                crate::ui_top_nav::nav_tab_label(crate::ws::Workspace::Market, self.lang),
                "market.cfg · Ctrl+8",
            ))
            .child(
                div()
                    .id("market-rail")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(u(12.))
                    .pb(u(12.))
                    .flex()
                    .flex_col()
                    .gap(u(10.))
                    .text_color(c(tok::INK))
                    .children(presets.into_iter().map(|(id, cfg, title, info)| {
                        self.render_opt_row(
                            id,
                            title,
                            info,
                            desk.draft == cfg,
                            move |this, _, _, cx| {
                                this.ws.market.draft = cfg;
                                cx.notify();
                            },
                            cx,
                        )
                    }))
                    .child(self.market_stepper(
                        Field::Country,
                        self.t(
                            "保留國家定價",
                            "保留国家定价",
                            "Country price retained",
                            "국가별 가격 반영률",
                            "国別価格の割合",
                        ),
                        cx,
                    ))
                    .child(heading(self.t(
                        "共用基準權重",
                        "统一基准权重",
                        "Shared scale weights",
                        "공통 기준 가중치",
                        "共通基準の重み",
                    )))
                    .child(self.market_stepper(
                        Field::Ca,
                        self.t(
                            "目前能力 (CA)",
                            "当前能力 (CA)",
                            "Current ability (CA)",
                            "현재 능력 (CA)",
                            "現在能力 (CA)",
                        ),
                        cx,
                    ))
                    .child(self.market_stepper(
                        Field::Pa,
                        self.t(
                            "潛在能力 (PA)",
                            "潜在能力 (PA)",
                            "Potential ability (PA)",
                            "잠재 능력 (PA)",
                            "潜在能力 (PA)",
                        ),
                        cx,
                    ))
                    .child(self.market_stepper(
                        Field::Rep,
                        self.t("目前聲望", "当前声望", "Current reputation", "현재 명성", "現在の評判"),
                        cx,
                    ))
                    .children(desk.error.as_ref().map(|msg| note(msg.clone()).text_color(c(tok::ERR)))),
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
                    .child(note(self.market_status().1))
                    .child(
                        div()
                            .id("market-apply")
                            .h(u(32.))
                            .rounded(u(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(u(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(can_apply, |d| {
                                d.bg(c(tok::PRIMARY))
                                    .text_color(c(tok::PRIMARY_INK))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.bg(c(tok::PRIMARY_HOVER)))
                                    .on_click(cx.listener(|this, _, _, cx| this.apply_market(cx)))
                            })
                            .when(!can_apply, |d| d.bg(c(tok::FILL)).text_color(c(tok::MUTED)))
                            .child(self.t(
                                "儲存 market.cfg",
                                "保存 market.cfg",
                                "Save market.cfg",
                                "market.cfg 저장",
                                "market.cfg を保存",
                            )),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_market_bench(&self, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.market;
        // Illustrative pre-position prices at reputation 6,500. See README for the source.
        let quotes = [
            (
                self.t("英格蘭", "英格兰", "England", "잉글랜드", "イングランド"),
                20_000_000,
            ),
            (
                self.t("葡萄牙", "葡萄牙", "Portugal", "포르투갈", "ポルトガル"),
                8_600_000,
            ),
            (self.t("法國", "法国", "France", "프랑스", "フランス"), 5_600_000),
            (
                self.t("愛爾蘭", "爱尔兰", "Ireland", "아일랜드", "アイルランド"),
                859_000,
            ),
        ]
        .map(|(name, local)| {
            (
                name,
                local,
                desk.draft
                    .tune_base(local, 6500, desk.sample_ca.into(), desk.sample_pa.into()),
            )
        });
        let max = quotes.iter().map(|&(_, a, b)| a.max(b)).max().unwrap_or(1) as f32;
        let bar = |value: i32, color| {
            div().h(u(6.)).rounded(u(3.)).bg(c(tok::TRACK)).child(
                div()
                    .h_full()
                    .w(relative(value as f32 / max))
                    .rounded(u(3.))
                    .bg(c(color)),
            )
        };
        let amount = |value: i32, color| {
            div()
                .w(u(108.))
                .font_family(FONT_MONO)
                .text_size(u(12.))
                .text_right()
                .text_color(c(color))
                .child(format!("£{}", format_thousands(value as usize)))
        };
        bench_frame()
            .child(heading(self.t(
                "同一位球員，不同市場",
                "同一名球员，不同市场",
                "One player, four markets",
                "같은 선수, 네 시장",
                "同じ選手、4つの市場",
            )))
            .child(
                div()
                    .id("market-bench")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(u(14.))
                    .child(note(self.t(
                        "僅供預覽。聲望固定為 6,500。",
                        "仅供预览。声望固定为 6,500。",
                        "Preview only. Reputation stays at 6,500.",
                        "미리보기 전용입니다. 명성은 6,500으로 고정됩니다.",
                        "プレビューのみ。評判は 6,500 に固定しています。",
                    )))
                    .child(
                        div()
                            .flex()
                            .gap(u(12.))
                            .child(self.market_stepper(Field::SampleCa, "CA", cx).flex_1())
                            .child(self.market_stepper(Field::SamplePa, "PA", cx).flex_1()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                note(self.t(
                                    "合約所屬國家",
                                    "合同所属国家",
                                    "Club country",
                                    "소속 구단 국가",
                                    "所属クラブの国",
                                ))
                                .flex_1(),
                            )
                            .child(note("FM27").w(u(108.)).text_right())
                            .child(
                                note(self.t("調整後", "调整后", "Adjusted", "조정 후", "調整後"))
                                    .w(u(108.))
                                    .text_right()
                                    .text_color(c(tok::PRIMARY)),
                            ),
                    )
                    .children(quotes.into_iter().map(|(country, local, tuned)| {
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(u(5.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .child(heading(country).flex_1())
                                    .child(amount(local, tok::MUTED))
                                    .child(amount(tuned, tok::PRIMARY).font_weight(FontWeight::BOLD)),
                            )
                            .child(bar(local, tok::LINE_STRONG))
                            .child(bar(tuned, tok::PRIMARY))
                    }))
                    .child(note(self.t(
                        "範例取自 FM-Arena 的存檔，並非目前遊戲中的報價。",
                        "示例取自 FM-Arena 的存档，并非当前游戏中的报价。",
                        "Example base prices from an FM-Arena save, not offers from your game.",
                        "FM-Arena 세이브의 예시 기본 가격입니다. 실제 이적 제안이 아닙니다.",
                        "FM-Arena のセーブでの基本価格例です。実際のオファーではありません。",
                    ))),
            )
            .into_any_element()
    }

    pub(crate) fn render_market_dossier(&self) -> AnyElement {
        let cfg = self.ws.market.draft;
        let country = cfg.country_pct;
        let weights = [
            ("CA", cfg.ca_weight, tok::PRIMARY),
            ("PA", cfg.pa_weight, tok::NERF),
            (
                self.t("聲望", "声望", "Reputation", "명성", "評判"),
                cfg.reputation_weight,
                tok::BOOST,
            ),
        ]
        .map(|(name, weight, color)| (name, f32::from(weight) / cfg.total_weight() as f32, color));
        dossier_frame_w(296.)
            .child(div().id("market-dossier").flex_1().min_h_0().overflow_y_scroll().p(u(14.))
                .flex().flex_col().gap(u(12.))
                .child(heading(self.t("基本身價", "基础身价", "Base price", "기본 가격", "基本価格")))
                .child(note(format!("FM27  {country}%   +   {}  {}%", self.t("共用基準", "统一基准", "Shared scale", "공통 기준", "共通基準"), 100 - country))
                    .font_weight(FontWeight::SEMIBOLD).text_color(c(tok::INK)))
                .child(note(self.t("降低國家比重，可縮小各國價格差距。設為 100% 即保留原版計算。", "降低国家比重可缩小各国价格差距。设为 100% 即保留原版计算。",
                    "Lower the country share to narrow price differences. At 100%, FM keeps its original calculation.",
                    "국가 비율을 낮추면 국가 간 가격 차이가 줄어듭니다. 100%는 원본 계산입니다.", "国別の割合を下げると国ごとの価格差が縮まります。100% では標準の計算を使用します。")))
                .when(!cfg.is_vanilla(), |d| d
                    .child(heading(self.t("共用評分占比", "统一评分占比", "Shared rating mix", "공통 평가 비율", "共通評価の内訳")))
                    .child(div().flex().h(u(9.)).rounded(u(4.)).overflow_hidden()
                        .children(weights.map(|(_, fraction, color)| div().h_full().w(relative(fraction)).bg(c(color)))))
                    .children(weights.map(|(name, fraction, color)| div().flex().items_center().gap(u(7.))
                        .child(div().size(u(8.)).rounded(u(2.)).bg(c(color)))
                        .child(note(name).flex_1()).child(note(format!("{:.1}%", fraction * 100.)).font_family(FONT_MONO))))
                    .child(note(self.t("權重按總和換算。所有國家都使用相同的評分價格表。", "权重按总和换算。所有国家都使用相同的评分价格表。",
                        "Weights are relative. The same rating gives the same reference price in every country.",
                        "가중치의 합을 기준으로 계산합니다. 같은 점수에는 모든 국가에서 같은 기준 가격을 적용합니다.", "重みは合計に対する割合です。同じ評価には全ての国で同じ基準価格を使います。"))))
                .child(heading("FM27 27.2.1 · Windows x64"))
                .child(note(self.t("先用下方按鈕部署新版外掛，再儲存 market.cfg 並重新啟動 FM27。下次估價時生效。", "先用下方按钮部署新版插件，再保存 market.cfg 并重启 FM27。下次估价时生效。",
                    "Use Apply to FM27 to install the updated plugin. Then save market.cfg and restart FM27. Prices change at the next valuation.",
                    "하단에서 최신 플러그인을 배포한 후 market.cfg를 저장하고 FM27을 다시 시작하세요. 다음 평가부터 적용됩니다.", "下部のボタンで最新プラグインを配備し、market.cfg を保存して FM27 を再起動します。次の評価から反映されます。")))
                .child(note(self.t("球員能力不變。遊戲仍會依位置、年齡、合約與報價調整身價。", "球员能力不变。游戏仍会按位置、年龄、合同和报价调整身价。",
                    "Player ratings stay unchanged. FM still adjusts for position, age, contract and bids.",
                    "선수 능력치는 변하지 않습니다. 포지션, 나이, 계약, 제안에 따른 조정은 유지됩니다.", "選手の能力値は変わりません。ポジション、年齢、契約、オファーの補正は残ります。"))))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe_exports::synthetic_pe;
    use std::fs;

    #[test]
    fn preview_is_independent_and_steppers_keep_a_valid_mix() {
        let mut desk = MarketDesk::default();
        Field::SampleCa.step(&mut desk, 100);
        assert_eq!(desk.sample_ca, desk.sample_pa);
        assert!(!desk.dirty());
        for field in [Field::Rep, Field::Pa, Field::Ca] {
            for _ in 0..20 {
                field.step(&mut desk, -5);
            }
        }
        assert!(desk.dirty());
        assert_eq!(desk.draft.tune_base(20_000_000, 6500, 130, 170), 8_800_000);
        assert_eq!(MarketConfig::parse(&desk.draft.serialize()), Ok(desk.draft));
    }

    #[test]
    fn applying_requires_a_compatible_plugin_and_preserves_external_changes() {
        let game = std::env::temp_dir().join(format!("fm27-market-{}", std::process::id()));
        fs::create_dir(&game).unwrap();
        let path = market_path(&game);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut desk = MarketDesk::default();
        desk.load(&game);
        assert!(desk.saved.is_none());
        let hook = path.with_file_name(FILE_NATIVE_DLL);
        fs::write(path.with_file_name(FILE_CSHARP_DLL), b"loader").unwrap();
        fs::write(&hook, synthetic_pe(&["fm27_hook_start"])).unwrap();
        assert!(desk.apply(&game, Lang::En).is_err());
        assert!(!path.exists());
        fs::write(hook, synthetic_pe(&["fm27_hook_market_value_version"])).unwrap();
        desk.apply(&game, Lang::En).unwrap();
        assert_eq!(MarketConfig::read(&path), Ok(Some(MarketConfig::ABILITY_FIRST)));
        Field::Ca.step(&mut desk, 5);
        fs::write(&path, MarketConfig::VANILLA.serialize()).unwrap();
        assert!(desk.apply(&game, Lang::En).is_err());
        desk.load(&game);
        assert_eq!(desk.draft.ca_weight, 65);
        assert_eq!(desk.saved, Some(MarketConfig::VANILLA));
        desk.apply(&game, Lang::En).unwrap();
        desk.draft = MarketConfig::VANILLA;
        desk.apply(&game, Lang::En).unwrap();
        assert_eq!(MarketConfig::read(&path), Ok(Some(MarketConfig::VANILLA)));
        assert!(!installed_levers_path(&game).exists());
        fs::remove_dir_all(game).unwrap();
    }
}
