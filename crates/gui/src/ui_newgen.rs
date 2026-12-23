//! "Newgens" workspace: edit the newgen role templates (weights, multipliers, zones, names)
//! and the generator's probability constants, with live derived distributions.

use crate::app::{EditTarget, ToastKind, TunerApp};
use crate::newgen_desk::{
    NewgenField, NewgenView, OverviewBy, OverviewKey, TemplateFilters, TemplateResults,
    TemplateSort, TemplateState, TemplateStatus, WeightEdit,
};
use crate::tokens::{FONT_MONO, c, tok, u};
use crate::ui_kit::{StepView, card, card_title, error_summary_box, note, ring, topbar_pill};
use crate::ui_ws_switch::{bench_frame, dossier_frame, rail_context_head, rail_frame};
use fm27_tuner_core::attrs::{AttrCategory, KNOWN_ATTRS, attr_name};
use fm27_tuner_core::newgen::{
    DOMINANT_GROUPS, NEWGEN_ATTR_FIRST, ParamGroup, ParamIssue, ParamKey, ParamUnit, PosCategory, SIZE_CLASSES, SelectionQuery,
    amr_left_foot_probability, amr_role_draw, role_draw, roles_in_category, template_share, weak_foot_distribution,
    weak_foot_summary,
};
use fm27_tuner_core::newgen_names::{category_name, group_name, region_name, role_name, size_class_name};
use fm27_tuner_core::Lang;
use gpui::{AnyElement, Context, CursorStyle, Div, FontWeight, IntoElement, ScrollStrategy, SharedString, Stateful, div, prelude::*, relative, uniform_list};

const FEET_SLOTS: [i32; 2] = [39, 40];

fn pct(v: f64) -> String {
    format!("{:.1} %", v * 100.0)
}

fn chip(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .h(u(22.))
        .px(u(8.))
        .rounded(u(999.))
        .border_1()
        .border_color(c(if on { tok::PRIMARY } else { tok::LINE }))
        .bg(c(if on { tok::PRIMARY_SOFT } else { tok::SURFACE }))
        .text_color(c(if on { tok::PRIMARY } else { tok::MUTED }))
        .text_size(u(11.))
        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
        .whitespace_nowrap()
        .flex()
        .items_center()
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.border_color(c(tok::PRIMARY)))
        .child(label.into())
}

fn section_label(text: &str) -> Div {
    div()
        .px(u(12.))
        .pt(u(10.))
        .pb(u(4.))
        .text_size(u(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(tok::SUBTLE))
        .child(text.to_uppercase())
}

fn field_label(title: String, sub: Option<String>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().text_size(u(12.)).line_height(u(16.)).font_weight(FontWeight::MEDIUM).child(title))
        .children(sub.map(|s| div().text_size(u(10.5)).line_height(u(14.)).text_color(c(tok::MUTED)).child(s)))
}

fn share_bar(share: f64, ink: u32) -> Div {
    div()
        .h(u(6.))
        .w_full()
        .rounded(u(3.))
        .bg(c(tok::FILL))
        .child(div().h_full().rounded(u(3.)).bg(c(ink)).w(relative(share.clamp(0.0, 1.0) as f32)))
}

impl TunerApp {
    // -----------------------------------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------------------------------

    pub(crate) fn newgen_undo_redo(&mut self, redo: bool, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        let done = if redo { self.ws.newgen.redo() } else { self.ws.newgen.undo() };
        if done {
            let msg = if redo {
                self.t("已重做修改", "已重做修改", "Redid change", "다시 적용했습니다", "やり直しました")
            } else {
                self.t("已復原上一步修改", "已撤销上一步修改", "Undid last change", "이전 변경을 되돌렸습니다", "元に戻しました")
            };
            self.set_toast(ToastKind::Success, msg, None, cx);
        }
        cx.notify();
    }

    pub(crate) fn newgen_save(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        let issues = self.ws.newgen.params.issues();
        if let Some(first) = issues.first() {
            self.set_toast(ToastKind::Error, self.newgen_issue_text(*first), None, cx);
            return;
        }
        match self.ws.newgen.save(self.lang) {
            Ok(path) => {
                let msg = match self.lang {
                    Lang::ZhTw => format!("已儲存新生球員模板：{}", path.display()),
                    Lang::ZhCn => format!("已保存新生球员模板：{}", path.display()),
                    Lang::En => format!("Newgen templates saved: {}", path.display()),
                    Lang::Ko => format!("유망주 템플릿 저장됨: {}", path.display()),
                    Lang::Ja => format!("ニューゲンテンプレートを保存しました：{}", path.display()),
                };
                self.set_toast(ToastKind::Success, msg, Some(path), cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, e, None, cx),
        }
        cx.notify();
    }

    fn newgen_deploy_templates(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        let result = self.fm27_info.as_ref()
            .ok_or_else(|| self.t("請先在部署頁面選擇 FM27。", "请先在部署页面选择 FM27。", "Select your FM27 installation in Deploy first.", "배포에서 FM27 설치를 먼저 선택하세요.", "先に配備で FM27 のインストール先を選択してください。").to_owned())
            .and_then(|info| {
                let cfg = crate::app::installed_levers_path(&info.path);
                self.ws.newgen.deploy_templates(cfg.parent().expect("plugin directory"), self.lang)
            });
        match result {
            Ok(path) => self.set_toast(ToastKind::Success, self.t(
                "新生球員設定已部署，請重新啟動 FM27。",
                "新生球员设置已部署，请重启 FM27。",
                "Newgens settings deployed. Restart FM27.",
                "유망주 설정을 배포했습니다. FM27을 다시 시작하세요.",
                "ニューゲン設定を配備しました。FM27 を再起動してください。",
            ), Some(path), cx),
            Err(e) => self.set_toast(ToastKind::Error, e, None, cx),
        }
        cx.notify();
    }

    fn newgen_export(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        let Some(path) = rfd::FileDialog::new()
            .set_title(self.t("匯出新生球員模板 (.csv)", "导出新生球员模板 (.csv)", "Export newgen templates (.csv)", "유망주 템플릿 내보내기 (.csv)", "ニューゲンテンプレートを出力 (.csv)"))
            .set_file_name("fm27-newgen-templates.csv")
            .add_filter("CSV (*.csv)", &["csv"])
            .save_file()
        else {
            return;
        };
        match self.ws.newgen.export_csv(&path, self.lang) {
            Ok(()) => {
                let msg = self.t("已匯出模板 CSV", "已导出模板 CSV", "Template CSV exported", "템플릿 CSV 내보내기 완료", "テンプレート CSV を出力しました");
                self.set_toast(ToastKind::Success, msg, Some(path), cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, e, None, cx),
        }
        cx.notify();
    }

    fn newgen_import(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        let Some(path) = rfd::FileDialog::new()
            .set_title(self.t("匯入新生球員模板 (.csv)", "导入新生球员模板 (.csv)", "Import newgen templates (.csv)", "유망주 템플릿 가져오기 (.csv)", "ニューゲンテンプレートを読込 (.csv)"))
            .add_filter("CSV (*.csv)", &["csv"])
            .pick_file()
        else {
            return;
        };
        match self.ws.newgen.import_csv(&path) {
            Ok(n) => {
                let msg = match self.lang {
                    Lang::ZhTw => format!("已匯入 {n} 個模板（Ctrl+Z 可復原，記得儲存）"),
                    Lang::ZhCn => format!("已导入 {n} 个模板（Ctrl+Z 可撤销，记得保存）"),
                    Lang::En => format!("Imported {n} templates (Ctrl+Z to undo; remember to save)"),
                    Lang::Ko => format!("템플릿 {n}개를 가져왔습니다 (Ctrl+Z로 되돌리기, 저장 필요)"),
                    Lang::Ja => format!("{n} 件のテンプレートを読み込みました（Ctrl+Z で元に戻す・保存してください）"),
                };
                self.set_toast(ToastKind::Success, msg, None, cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, e, None, cx),
        }
        cx.notify();
    }

    fn newgen_elite(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        if self.ws.newgen.armed_elite {
            if self.ws.newgen.apply_elite() {
                self.set_toast(ToastKind::Success, self.t(
                    "已套用菁英預設，尚未部署。Ctrl+Z 可復原。",
                    "已应用精英预设，尚未部署。Ctrl+Z 可撤销。",
                    "Elite preset applied locally. Ctrl+Z to undo.",
                    "엘리트 설정을 편집기에 적용했습니다. Ctrl+Z로 되돌릴 수 있습니다.",
                    "エリート設定をエディターに適用しました。Ctrl+Z で元に戻せます。",
                ), None, cx);
            }
        } else {
            self.ws.newgen.armed_reset = false;
            self.ws.newgen.armed_elite = true;
        }
        cx.notify();
    }

    fn newgen_reset(&mut self, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        self.ws.newgen.armed_elite = false;
        if self.ws.newgen.armed_reset {
            self.ws.newgen.reset_to_vanilla();
            let msg = self.t("已還原為原版 FM27 模板（Ctrl+Z 可復原）", "已还原为原版 FM27 模板（Ctrl+Z 可撤销）", "Restored the vanilla FM27 table (Ctrl+Z to undo)", "기본 FM27 테이블로 복원했습니다 (Ctrl+Z로 되돌리기)", "標準の FM27 テーブルに戻しました（Ctrl+Z で元に戻す）");
            self.set_toast(ToastKind::Success, msg, None, cx);
        } else {
            self.ws.newgen.armed_reset = true;
        }
        cx.notify();
    }

    fn newgen_select(&mut self, id: u32, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        self.ws.newgen.selected = Some(id);
        self.ws.newgen.armed_delete = None;
        cx.notify();
    }

    fn newgen_filter(&mut self, update: impl FnOnce(&mut TemplateFilters), cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        self.ws.newgen.update_filters(update);
        cx.notify();
    }

    fn newgen_drill_down(&mut self, key: &OverviewKey, size: Option<u8>, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        self.ws.newgen.drill_down(key, size);
        cx.notify();
    }

    fn newgen_step(&mut self, field: NewgenField, up: bool, cx: &mut Context<Self>) {
        self.commit_active_edit_buffer();
        self.ws.newgen.step_field(field, up);
        cx.notify();
    }

    pub(crate) fn newgen_nav_status(&self) -> (u32, Option<u32>, Option<String>, String) {
        let desk = &self.ws.newgen;
        let n = desk.change_count();
        let dirty = desk.is_dirty();
        let dot1 = if n > 0 { tok::BOOST } else { tok::GHOST };
        let mut detail = if n > 0 {
            match self.lang {
                Lang::ZhTw => format!("相對原版已修改 {n} 項"),
                Lang::ZhCn => format!("相对原版已修改 {n} 项"),
                Lang::En => format!("{n} changes vs. vanilla"),
                Lang::Ko => format!("기본값 대비 {n}개 변경"),
                Lang::Ja => format!("標準から {n} 件変更"),
            }
        } else {
            self.t("原版 FM27 模板", "原版 FM27 模板", "Vanilla FM27 templates", "기본 FM27 템플릿", "標準の FM27 テンプレート").to_owned()
        };
        if dirty {
            detail.push_str(" · ");
            detail.push_str(self.t("有未儲存的修改", "有未保存的修改", "Unsaved changes", "저장되지 않은 변경", "未保存の変更あり"));
        }
        (dot1, dirty.then_some(tok::WARN), (n > 0).then(|| n.to_string()), detail)
    }

    fn newgen_issue_text(&self, issue: ParamIssue) -> String {
        match issue {
            ParamIssue::CascadeOver100(g) => {
                let pos = if g == ParamGroup::AmrCascade { "AMR" } else { "AML" };
                match self.lang {
                    Lang::ZhTw => format!("{pos} 次要位置機率合計超過 100%"),
                    Lang::ZhCn => format!("{pos} 次要位置概率合计超过 100%"),
                    Lang::En => format!("{pos} secondary-position probabilities add up to more than 100%"),
                    Lang::Ko => format!("{pos} 보조 포지션 확률 합계가 100%를 넘습니다"),
                    Lang::Ja => format!("{pos} のサブポジション確率の合計が 100% を超えています"),
                }
            }
            ParamIssue::SecondaryRange => self.t("次要位置評分下限高於上限", "次要位置评分下限高于上限", "Secondary rating minimum is above its maximum", "보조 포지션 최소 평점이 최대보다 큽니다", "サブポジション評価の下限が上限を超えています").to_owned(),
            ParamIssue::SecondaryBelowEligibility => self.t("次要位置評分低於 15 時不會擴充可用模板", "次要位置评分低于 15 时不会扩充可用模板", "Secondary ratings below 15 no longer widen the template pool", "보조 평점이 15 미만이면 템플릿 후보가 늘지 않습니다", "サブ評価が 15 未満だとテンプレート候補が増えません").to_owned(),
            ParamIssue::HeightOrder => self.t("身高分級門檻順序錯誤", "身高分级门槛顺序错误", "Height class thresholds are out of order", "키 등급 기준 순서가 잘못되었습니다", "身長区分のしきい値の順序が不正です").to_owned(),
            ParamIssue::PaTierOrder => self.t("PA 門檻 1 必須低於門檻 2", "PA 门槛 1 必须低于门槛 2", "PA tier 1 must be below PA tier 2", "PA 기준 1은 기준 2보다 낮아야 합니다", "PA しきい値 1 は 2 より低くしてください").to_owned(),
            ParamIssue::RetouchSum => self.t("邊路改造的機率合計必須為 100%", "边路改造的概率合计必须为 100%", "Wide-retouch weights must add up to 100%", "측면 보정 가중치 합계는 100%여야 합니다", "サイド補正の重みの合計は 100% にしてください").to_owned(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Shared widgets
    // -----------------------------------------------------------------------------------------

    fn render_ng_stepper(&self, field: NewgenField, changed: bool, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let target = EditTarget::NewgenNum(field);
        let buffer = self.editing.as_ref().filter(|e| e.target == target).map(|e| e.buffer.clone());
        let value = desk.field_value(field);
        let step = desk.step_size(field);
        let (lo, hi) = match field {
            NewgenField::Weight(_) => (0.0, f64::from(fm27_tuner_core::newgen::WEIGHT_MAX)),
            NewgenField::Mult(..) => (f64::from(fm27_tuner_core::newgen::MULT_MIN), f64::from(fm27_tuner_core::newgen::MULT_MAX)),
            NewgenField::Param(k) => (k.spec().min, k.spec().max),
            NewgenField::LeftFoot(_) => (0.0, 100.0),
            NewgenField::PreviewCa => (1.0, f64::from(desk.preview_pa)),
            NewgenField::PreviewPa => (f64::from(desk.preview_ca), 200.0),
        };
        let view = StepView {
            id: SharedString::from(format!("ng-step-{field:?}")),
            placeholder: buffer.as_deref().is_some_and(str::is_empty),
            editing: buffer.is_some(),
            text: buffer.filter(|s| !s.is_empty()).unwrap_or_else(|| desk.format_field(field)),
            typable: true,
            selected: false,
            changed,
            error: false,
            can_down: value.is_some_and(|v| v - step >= lo - 1e-9 || v > lo),
            can_up: value.is_some_and(|v| v + step <= hi + 1e-9 || v < hi),
        };
        div()
            .id(SharedString::from(format!("ng-control-{field:?}")))
            .flex_none()
            .w(u(112.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(self.render_step_field(
                view,
                move |this, _, _, cx| this.newgen_step(field, false, cx),
                move |this, _, _, cx| this.newgen_step(field, true, cx),
                move |this, _, window, cx| this.begin_edit(target, window, cx),
                cx,
            ))
            .into_any_element()
    }

    fn render_ng_name_field(&self, id: u32, auto: String, cx: &mut Context<Self>) -> AnyElement {
        let target = EditTarget::NewgenName(id);
        let stored = self.ws.newgen.template(id).and_then(|t| t.custom_name.clone()).unwrap_or_default();
        let active = self.editing.as_ref().is_some_and(|e| e.target == target);
        let display = self.active_input_text(target, &stored);
        let shown = match (display.is_empty(), active) {
            (true, true) => format!("|{auto}"),
            (true, false) => auto,
            (false, true) => format!("{display}|"),
            (false, false) => display.clone(),
        };
        let scale = self.last_scale_out.effective_scale;
        div()
            .id(SharedString::from(format!("ng-name-{id}")))
            .relative()
            .flex_none()
            .w_full()
            .h(u(28.))
            .px(u(8.))
            .rounded(u(7.))
            .bg(c(tok::SURFACE))
            .border_1()
            .border_color(c(if active { tok::PRIMARY } else { tok::LINE_STRONG }))
            .when(active, |d| d.shadow(ring(tok::PRIMARY_SOFT, 0., 2., scale)))
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(u(12.))
            .text_color(c(if display.is_empty() { tok::SUBTLE } else { tok::INK }))
            .cursor(CursorStyle::IBeam)
            .on_click(cx.listener(move |this, _, window, cx| this.begin_edit(target, window, cx)))
            .child(shown)
            .children(active.then(|| self.render_ime_layer(cx)))
            .into_any_element()
    }

    fn render_param_row(&self, key: ParamKey, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.ws.newgen.params;
        let spec = key.spec();
        let unit = match spec.unit {
            ParamUnit::Percent => " %",
            ParamUnit::Cm => " cm",
            ParamUnit::Factor => " ×",
            _ => "",
        };
        let default = format!("{}{unit}", spec.format(spec.default));
        let sub = match self.lang {
            Lang::ZhTw => format!("原版 {default}"),
            Lang::ZhCn => format!("原版 {default}"),
            Lang::En => format!("Vanilla {default}"),
            Lang::Ko => format!("기본값 {default}"),
            Lang::Ja => format!("標準 {default}"),
        };
        div()
            .flex()
            .items_center()
            .gap(u(8.))
            .py(u(2.))
            .child(field_label(self.param_label(key).to_owned(), Some(sub)))
            .child(self.render_ng_stepper(NewgenField::Param(key), !p.is_default(key), cx))
            .into_any_element()
    }

    fn param_label(&self, key: ParamKey) -> &'static str {
        use ParamKey::*;
        match key {
            AmrToAml => self.t("加上 AML（另一側）", "加上 AML（另一侧）", "Adds AML (other wing)", "AML 추가 (반대쪽 윙)", "AML を追加（逆サイド）"),
            AmrToMr => self.t("加上 MR", "加上 MR", "Adds MR", "MR 추가", "MR を追加"),
            AmrToWbr => self.t("加上 WBR", "加上 WBR", "Adds WBR", "WBR 추가", "WBR を追加"),
            AmrToAmc => self.t("加上 AMC", "加上 AMC", "Adds AMC", "AMC 추가", "AMC を追加"),
            AmlToAmr => self.t("加上 AMR（另一側）", "加上 AMR（另一侧）", "Adds AMR (other wing)", "AMR 추가 (반대쪽 윙)", "AMR を追加（逆サイド）"),
            AmlToMl => self.t("加上 ML", "加上 ML", "Adds ML", "ML 추가", "ML を追加"),
            AmlToWbl => self.t("加上 WBL", "加上 WBL", "Adds WBL", "WBL 추가", "WBL を追加"),
            AmlToAmc => self.t("加上 AMC", "加上 AMC", "Adds AMC", "AMC 추가", "AMC を追加"),
            SecondaryMin => self.t("次要位置評分下限", "次要位置评分下限", "Secondary rating – minimum", "보조 포지션 평점 – 최소", "サブポジション評価 – 下限"),
            SecondaryMax => self.t("次要位置評分上限", "次要位置评分上限", "Secondary rating – maximum", "보조 포지션 평점 – 최대", "サブポジション評価 – 上限"),
            LeftFootRightSide => self.t("左腳機率（右側位置較強）", "左脚概率（右侧位置较强）", "Left-footed chance – right side stronger", "왼발 확률 – 오른쪽 포지션 우세", "左利き確率 – 右サイドが強い"),
            LeftFootLeftSide => self.t("左腳機率（左側位置較強）", "左脚概率（左侧位置较强）", "Left-footed chance – left side stronger", "왼발 확률 – 왼쪽 포지션 우세", "左利き確率 – 左サイドが強い"),
            LeftFootLeftSideAlt => self.t("左腳機率（左側較強，特殊情境）", "左脚概率（左侧较强，特殊情境）", "Left-footed chance – left side, alt. context", "왼발 확률 – 왼쪽 우세, 특수 상황", "左利き確率 – 左サイド・特殊状況"),
            WeakBase1 => self.t("精英弱腳 (16–19) 的 1/k", "精英弱脚 (16–19) 的 1/k", "1/k – elite weak foot (16–19)", "1/k – 최상급 약발 (16–19)", "1/k – 逆足エリート (16–19)"),
            WeakBase2 => self.t("良好弱腳 (8–17) 的 1/k", "良好弱脚 (8–17) 的 1/k", "1/k – good weak foot (8–17)", "1/k – 좋은 약발 (8–17)", "1/k – 逆足良好 (8–17)"),
            WeakBase3 => self.t("普通弱腳 (8–13) 的 1/k", "普通弱脚 (8–13) 的 1/k", "1/k – fair weak foot (8–13)", "1/k – 보통 약발 (8–13)", "1/k – 逆足普通 (8–13)"),
            WeakBase4 => self.t("差勁弱腳 (1–14) 的 1/k", "差劲弱脚 (1–14) 的 1/k", "1/k – poor weak foot (1–14)", "1/k – 나쁜 약발 (1–14)", "1/k – 逆足苦手 (1–14)"),
            WeakPaTier1 => self.t("PA 門檻 1", "PA 门槛 1", "PA tier 1", "PA 기준 1", "PA しきい値 1"),
            WeakPaDiv1 => self.t("門檻 1 的 k 除數", "门槛 1 的 k 除数", "k divisor from tier 1", "기준 1 이상 k 나눗셈", "しきい値 1 以上の k 除数"),
            WeakPaTier2 => self.t("PA 門檻 2", "PA 门槛 2", "PA tier 2", "PA 기준 2", "PA しきい値 2"),
            WeakPaDiv2 => self.t("門檻 2 的 k 除數", "门槛 2 的 k 除数", "k divisor from tier 2", "기준 2 이상 k 나눗셈", "しきい値 2 以上の k 除数"),
            WeakRescueRight => self.t("右腳球員弱腳 ≤ 7 的補救機率", "右脚球员弱脚 ≤ 7 的补救概率", "Rescue of a weak foot ≤ 7 – right-footed", "약발 ≤ 7 보정 – 오른발잡이", "逆足 ≤ 7 の救済 – 右利き"),
            WeakRescueLeft => self.t("左腳球員弱腳 ≤ 7 的補救機率", "左脚球员弱脚 ≤ 7 的补救概率", "Rescue of a weak foot ≤ 7 – left-footed", "약발 ≤ 7 보정 – 왼발잡이", "逆足 ≤ 7 の救済 – 左利き"),
            HeightShortMax => self.t("矮個子上限（男）", "矮个子上限（男）", "Short class max (men)", "작은 키 상한 (남)", "低身長の上限（男子）"),
            HeightMediumMax => self.t("中等身高上限（男）", "中等身高上限（男）", "Medium class max (men)", "중간 키 상한 (남)", "中身長の上限（男子）"),
            HeightShortMaxW => self.t("矮個子上限（女）", "矮个子上限（女）", "Short class max (women)", "작은 키 상한 (여)", "低身長の上限（女子）"),
            HeightMediumMaxW => self.t("中等身高上限（女）", "中等身高上限（女）", "Medium class max (women)", "중간 키 상한 (여)", "中身長の上限（女子）"),
            Retouch10 => self.t("邊前衛轉邊鋒：評分 10", "边前卫转边锋：评分 10", "Wide-mid to wing: rating 10", "측면 MF → 윙: 평점 10", "サイドMF→ウイング：評価 10"),
            Retouch11 => self.t("邊前衛轉邊鋒：評分 11", "边前卫转边锋：评分 11", "Wide-mid to wing: rating 11", "측면 MF → 윙: 평점 11", "サイドMF→ウイング：評価 11"),
            Retouch12 => self.t("邊前衛轉邊鋒：評分 12", "边前卫转边锋：评分 12", "Wide-mid to wing: rating 12", "측면 MF → 윙: 평점 12", "サイドMF→ウイング：評価 12"),
            DefensiveCap => self.t("防守位置 20 時進攻位置上限", "防守位置 20 时进攻位置上限", "Attacking cap when a defensive position is 20", "수비 포지션 20일 때 공격 포지션 상한", "守備ポジション 20 の時の攻撃ポジション上限"),
        }
    }

    fn param_group_card(&self, title: &str, aside: Option<String>, keys: &[ParamKey], extra: Vec<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        card()
            .child(card_title(title.to_owned(), aside))
            .children(keys.iter().map(|k| self.render_param_row(*k, cx)))
            .children(extra)
            .into_any_element()
    }

    // -----------------------------------------------------------------------------------------
    // Rail
    // -----------------------------------------------------------------------------------------

    fn rail_row(&self, id: SharedString, label: String, count: Option<usize>, on: bool) -> Stateful<Div> {
        div()
            .id(id)
            .flex_none()
            .mx(u(8.))
            .h(u(26.))
            .px(u(8.))
            .rounded(u(6.))
            .flex()
            .items_center()
            .justify_between()
            .gap(u(6.))
            .text_size(u(12.))
            .cursor(CursorStyle::PointingHand)
            .when(on, |d| d.bg(c(tok::SURFACE)).text_color(c(tok::PRIMARY)).font_weight(FontWeight::SEMIBOLD))
            .when(!on, |d| d.text_color(c(tok::INK)).hover(|s| s.bg(c(tok::SURFACE_SUBTLE))))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().child(label))
            .children(count.map(|n| div().flex_none().font_family(FONT_MONO).text_size(u(10.5)).text_color(c(tok::MUTED)).child(n.to_string())))
    }

    pub(crate) fn render_newgen_rail(&self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let f = &desk.filters;
        let browsing = desk.view != NewgenView::Distributions;
        let lang = self.lang;
        let all = self.t("全部", "全部", "All", "전체", "すべて");
        let sub = match lang {
            Lang::ZhTw => format!("{} 個模板 · {} 項修改", desk.templates.len(), desk.change_count()),
            Lang::ZhCn => format!("{} 个模板 · {} 项修改", desk.templates.len(), desk.change_count()),
            Lang::En => format!("{} templates · {} changes", desk.templates.len(), desk.change_count()),
            Lang::Ko => format!("템플릿 {}개 · 변경 {}개", desk.templates.len(), desk.change_count()),
            Lang::Ja => format!("テンプレート {} 件 · 変更 {} 件", desk.templates.len(), desk.change_count()),
        };
        let views = [
            (NewgenView::Templates, self.t("模板", "模板", "Templates", "템플릿", "テンプレート"), self.t("角色、權重、屬性倍率與名稱", "角色、权重、属性倍率与名称", "Roles, weights, attribute multipliers and names", "역할, 가중치, 능력치 배율, 이름", "役割・重み・能力倍率・名前")),
            (NewgenView::Overview, self.t("總覽", "总览", "Overview", "개요", "一覧"), self.t("依位置、地區或角色比較身高分級", "按位置、地区或角色比较身高分级", "Compare height classes by position, zone or role", "포지션·지역·역할별 키 등급 비교", "ポジション・地域・役割別の身長分布")),
            (NewgenView::Distributions, self.t("機率分佈", "概率分布", "Probability distributions", "확률 분포", "確率分布"), self.t("次要位置、慣用腳、弱腳、身高與修正", "次要位置、惯用脚、弱脚、身高与修正", "Secondary positions, feet, weak foot, height, retouches", "보조 포지션, 주발, 약발, 키, 보정", "サブポジション・利き足・逆足・身長・補正")),
        ];
        let view_rows: Vec<AnyElement> = views
            .into_iter()
            .map(|(v, title, desc)| {
                self.render_opt_row(
                    SharedString::from(format!("ng-view-{v:?}")),
                    title,
                    desc,
                    desk.view == v,
                    move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.view = v;
                        this.ws.newgen.bulk_open = false;
                        this.ws.newgen.armed_delete = None;
                        this.ws.newgen.armed_reset = false;
                        this.ws.newgen.armed_elite = false;
                        cx.notify();
                    },
                    cx,
                )
            })
            .collect();
        let mut cat_rows: Vec<AnyElement> = vec![self
            .rail_row("ng-cat-all".into(), all.to_owned(), Some(results.categories.values().sum()), f.category.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.newgen_filter(|f| f.category = None, cx)))
            .into_any_element()];
        for cat in PosCategory::EDITABLE {
            cat_rows.push(
                self.rail_row(
                    SharedString::from(format!("ng-cat-{cat:?}")),
                    format!("{} · {}", cat.code(), category_name(cat, lang)),
                    Some(results.categories.get(&cat).copied().unwrap_or(0)),
                    f.category == Some(cat),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.newgen_filter(|f| f.category = Some(cat), cx)))
                .into_any_element(),
            );
        }
        let mut region_rows: Vec<AnyElement> = vec![self
            .rail_row("ng-region-all".into(), all.to_owned(), browsing.then(|| results.regions.values().sum()), f.region.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.newgen_filter(|f| f.region = None, cx)))
            .into_any_element()];
        for r in desk.regions() {
            let n = results.regions.get(&r).copied().unwrap_or(0);
            region_rows.push(
                self.rail_row(SharedString::from(format!("ng-region-{r}")), region_name(r, lang), browsing.then_some(n), f.region == Some(r))
                    .on_click(cx.listener(move |this, _, _, cx| this.newgen_filter(|f| f.region = Some(r), cx)))
                    .into_any_element(),
            );
        }
        let (short, medium) = self.height_bounds();
        let mut size_labels: Vec<SharedString> = vec![all.into()];
        size_labels.extend([format!("≤{short}"), format!("{}–{medium}", short + 1), format!("≥{}", medium + 1)].map(SharedString::from));
        let size_active = f.size.map_or(0, |s| s as usize + 1);
        let groups = DOMINANT_GROUPS.map(|g| {
            chip(format!("ng-filter-group-{g}"), group_name(g, lang), f.group == Some(g))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.newgen_filter(|f| f.group = (f.group != Some(g)).then_some(g), cx);
                }))
        });
        rail_frame()
            .child(rail_context_head(self.t("新生球員生成", "新生球员生成", "Newgen generation", "유망주 생성", "ニューゲン生成"), sub))
            .child(
                div()
                    .id("ng-rail-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb(u(12.))
                    .flex()
                    .flex_col()
                    .child(div().flex_none().px(u(8.)).flex().flex_col().gap(u(4.)).children(view_rows))
                    .when(browsing, |d| d
                        .child(section_label(self.t("位置類別", "位置类别", "Position", "포지션", "ポジション")))
                        .children(cat_rows))
                    .child(section_label(self.t("身高", "身高", "Height", "키", "身長")))
                    .child(div().flex_none().px(u(8.)).child(self.render_seg_control(
                        "ng-size",
                        &size_labels,
                        size_active,
                        26.,
                        |this, i, _, cx| {
                            this.newgen_filter(|f| f.size = i.checked_sub(1).map(|s| s as u8), cx);
                        },
                        cx,
                    )))
                    .when(browsing, |d| d
                        .child(section_label(self.t("主導屬性組", "主导属性组", "Dominant group", "주요 그룹", "主要グループ")))
                        .child(div().flex_none().px(u(8.)).flex().flex_wrap().gap(u(4.)).children(groups)))
                    .child(section_label(self.t("地區", "地区", "Zone", "지역", "地域")))
                    .children(region_rows),
            )
            .into_any_element()
    }

    fn height_bounds(&self) -> (i32, i32) {
        let p = &self.ws.newgen.params;
        (p.get(ParamKey::HeightShortMax) as i32, p.get(ParamKey::HeightMediumMax) as i32)
    }

    // -----------------------------------------------------------------------------------------
    // Bench
    // -----------------------------------------------------------------------------------------

    pub(crate) fn render_newgen_bench(&mut self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let issues: Vec<String> = self.ws.newgen.params.issues().into_iter().map(|i| self.newgen_issue_text(i)).collect();
        let body = match self.ws.newgen.view {
            NewgenView::Templates => self.render_newgen_templates(results, cx),
            NewgenView::Overview => self.render_newgen_overview(results, cx),
            NewgenView::Distributions => self.render_newgen_distributions(cx),
        };
        let (subtitle, title) = match self.ws.newgen.view {
            NewgenView::Templates => (
                self.t(
                    "機率只比較同位置、地區與身高的模板。次要位置和青訓主管的篩選可能改變結果。",
                    "概率只比较同位置、地区与身高的模板。次要位置和青训主管的筛选可能改变结果。",
                    "Chance compares rows of the same position, zone and height class. Secondary positions and the youth staff filter can change the draw.",
                    "확률은 같은 포지션·지역·키 등급 내의 비율입니다. 보조 포지션과 유소년 담당자 필터에 따라 달라집니다.",
                    "確率は同じポジション・地域・身長区分内の比率です。サブポジションとユース担当者の絞り込みで変わります。",
                ),
                self.t("新生球員模板", "新生球员模板", "Newgen templates", "유망주 템플릿", "ニューゲンテンプレート"),
            ),
            NewgenView::Overview => (
                self.t("數字為模板數量。點選列名或身高格以編輯對應模板。", "数字为模板数量。点击行名或身高格以编辑对应模板。", "Counts include zero weights. Pick a row label or height cell to edit those templates.", "가중치 0도 포함합니다. 행 이름이나 키 칸을 눌러 해당 템플릿을 편집하세요.", "重み 0 も含む件数です。行名か身長のセルを選ぶと該当テンプレートを編集できます。"),
                self.t("模板總覽", "模板总览", "Template overview", "템플릿 개요", "テンプレート一覧"),
            ),
            NewgenView::Distributions => (
                self.t(
                    "生成器的機率常數；右側結果會即時重新計算。",
                    "生成器的概率常数；结果会实时重新计算。",
                    "Probability constants of the generator; derived results update live.",
                    "생성기의 확률 상수이며, 결과는 즉시 다시 계산됩니다.",
                    "生成器の確率定数。結果はリアルタイムで再計算されます。",
                ),
                self.t("機率分佈", "概率分布", "Probability distributions", "확률 분포", "確率分布"),
            ),
        };
        let err_head = self.t("設定有問題，無法儲存", "设置有问题，无法保存", "Fix these before saving", "저장 전에 수정하세요", "保存前に修正してください").to_owned();
        bench_frame()
            .child(self.render_newgen_topbar(cx))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(u(2.))
                    .child(div().text_size(u(21.)).line_height(u(26.)).font_weight(FontWeight::BOLD).child(title))
                    .child(div().text_size(u(12.)).text_color(c(tok::MUTED)).child(subtitle)),
            )
            .when(!issues.is_empty(), |d| d.child(error_summary_box(err_head, issues)))
            .when(self.ws.newgen.view != NewgenView::Distributions, |d| d.child(self.render_ng_filters(results, cx)))
            .child(body)
            .into_any_element()
    }

    fn render_newgen_topbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let dirty = desk.is_dirty();
        let reset_label = if desk.armed_reset {
            self.t("再按一次確認還原", "再按一次确认还原", "Click again to reset", "한 번 더 누르면 초기화", "もう一度押すとリセット")
        } else {
            self.t("還原原版", "还原原版", "Reset to vanilla", "기본값으로", "標準に戻す")
        };
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(u(6.))
            .min_h(u(28.))
            .child(
                topbar_pill("ng-undo", false, false)
                    .when(!desk.can_undo(), |d| d.opacity(0.45))
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_undo_redo(false, cx)))
                    .child("↶")
                    .child(self.t("復原", "撤销", "Undo", "되돌리기", "元に戻す")),
            )
            .child(
                topbar_pill("ng-redo", false, false)
                    .when(!desk.can_redo(), |d| d.opacity(0.45))
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_undo_redo(true, cx)))
                    .child("↷")
                    .child(self.t("重做", "重做", "Redo", "다시 실행", "やり直す")),
            )
            .child(div().flex_1())
            .child(
                topbar_pill("ng-elite", desk.armed_elite, desk.armed_elite)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_elite(cx)))
                    .child(if desk.armed_elite {
                        self.t("套用菁英預設", "应用精英预设", "Apply Elite", "엘리트 적용", "エリートを適用")
                    } else {
                        self.t("菁英預設…", "精英预设…", "Elite preset…", "엘리트 프리셋…", "エリート設定…")
                    }),
            )
            .when(desk.armed_elite, |d| d.child(
                topbar_pill("ng-elite-cancel", false, false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ws.newgen.armed_elite = false;
                        cx.notify();
                    }))
                    .child(self.t("取消", "取消", "Cancel", "취소", "キャンセル")),
            ))
            .child(
                topbar_pill("ng-import", false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_import(cx)))
                    .child(self.t("匯入 CSV…", "导入 CSV…", "Import CSV…", "CSV 가져오기…", "CSV 読込…")),
            )
            .child(
                topbar_pill("ng-export", false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_export(cx)))
                    .child(self.t("匯出 CSV…", "导出 CSV…", "Export CSV…", "CSV 내보내기…", "CSV 出力…")),
            )
            .child(
                topbar_pill("ng-reset", desk.armed_reset, desk.armed_reset)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_reset(cx)))
                    .child(div().text_color(c(if desk.armed_reset { tok::ERR } else { tok::MUTED })).child("↺"))
                    .child(reset_label),
            )
            .child(
                topbar_pill("ng-save", dirty, dirty)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_save(cx)))
                    .when(dirty, |d| d.child(div().w(u(6.)).h(u(6.)).rounded(u(999.)).bg(c(tok::WARN))))
                    .child(self.t("儲存", "保存", "Save", "저장", "保存")),
            )
            .child(div().w_full().flex().gap(u(8.)).items_center()
                .child(div().flex_1().min_w_0().child(if desk.armed_elite {
                    note(self.t(
                        "菁英預設會取代所有模板及生成規則，並啟用 7.5% 非典型球員。可復原，不會自動部署。",
                        "精英预设会替换所有模板和生成规则，并启用 7.5% 非典型球员。可撤销，不会自动部署。",
                        "Elite replaces all templates and generation rules, including 7.5% atypical profiles. You can undo it. It won’t deploy automatically.",
                        "엘리트 설정은 모든 템플릿과 생성 규칙을 교체하고 비정형 선수 7.5%를 활성화합니다. 되돌릴 수 있으며 자동 배포되지 않습니다.",
                        "全テンプレートと生成ルールを置き換え、個性派選手を7.5%で有効にします。元に戻せます。自動配備はしません。",
                    ).to_owned(), tok::WARN)
                } else {
                    note(self.t(
                        "FM27 27.2.1 Windows x64：部署後重新啟動。名稱、手動分組與常數僅供本機使用。",
                        "FM27 27.2.1 Windows x64：部署后重启。名称、手动分组与常数仅供本机使用。",
                        "FM27 27.2.1 Windows x64: restart after deploying. Names, manual groups and constants stay local.",
                        "FM27 27.2.1 Windows x64: 배포 후 다시 시작하세요. 이름, 수동 그룹, 상수는 로컬 전용입니다.",
                        "FM27 27.2.1 Windows x64：配備後に再起動。名前、手動グループ、定数はローカル専用です。",
                    ).to_owned(), tok::MUTED)
                }))
                .when(cfg!(all(windows, target_arch = "x86_64")), |d| d.child(
                    topbar_pill("ng-deploy", false, false)
                        .on_click(cx.listener(|this, _, _, cx| this.newgen_deploy_templates(cx)))
                        .child(self.t("部署新生球員", "部署新生球员", "Deploy Newgens", "유망주 배포", "ニューゲンを配備")),
                )))
            .into_any_element()
    }

    fn render_ng_filters(&self, results: &TemplateResults, cx: &mut Context<Self>) -> Div {
        let desk = &self.ws.newgen;
        let f = &desk.filters;
        let statuses = [
            (TemplateStatus::All, self.t("全部", "全部", "All", "전체", "すべて")),
            (TemplateStatus::Changed, self.t("有變更", "有变更", "Changed", "변경됨", "変更あり")),
            (TemplateStatus::Added, self.t("新增", "新增", "Added", "추가됨", "追加")),
            (TemplateStatus::Disabled, self.t("權重 0", "权重 0", "Weight 0", "가중치 0", "重み 0")),
        ];
        let (short, medium) = self.height_bounds();
        let filter_chip = |id: &'static str, label: String, clear: fn(&mut TemplateFilters)| {
            chip(id, format!("{label}  ×"), true)
                .on_click(cx.listener(move |this, _, _, cx| this.newgen_filter(clear, cx)))
        };
        let active = [
            f.category.map(|cat| filter_chip("ng-clear-cat", cat.code().to_owned(), |f| f.category = None)),
            f.region.map(|r| filter_chip("ng-clear-zone", region_name(r, self.lang), |f| f.region = None)),
            f.size.map(|s| filter_chip("ng-clear-size", size_class_name(s, short, medium, self.lang), |f| f.size = None)),
            f.group.map(|g| filter_chip("ng-clear-group", group_name(g, self.lang), |f| f.group = None)),
            f.role.as_deref().map(|r| filter_chip("ng-clear-role", role_name(r, self.lang), |f| f.role = None)),
        ];
        div().flex_none().flex().flex_col().gap(u(6.))
            .child(div().flex().items_center().gap(u(6.))
                .child(self.render_text_field(
                    "ng-search", EditTarget::NewgenSearch, &f.query,
                    self.t("名稱、角色、地區、#ID…  Ctrl+F", "名称、角色、地区、#ID…  Ctrl+F", "Name, role, zone, #ID…  Ctrl+F", "이름, 역할, 지역, #ID…  Ctrl+F", "名前・役割・地域・#ID…  Ctrl+F"),
                    28., cx,
                ))
                .when(!f.query.is_empty(), |d| d.child(chip("ng-clear-search", "×", false)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_filter(|f| f.query.clear(), cx)))))
                .child(div().flex_none().font_family(FONT_MONO).text_size(u(11.)).text_color(c(tok::MUTED))
                    .child(format!("{} / {}", results.rows.len(), desk.templates.len())))
                .child(topbar_pill("ng-clear-filters", false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.newgen_filter(|f| *f = TemplateFilters::default(), cx)))
                    .child(self.t("清除篩選", "清除筛选", "Clear filters", "필터 지우기", "絞り込み解除")))
                .when(desk.view == NewgenView::Templates, |d| d.child(
                    topbar_pill("ng-add", false, false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.commit_active_edit_buffer();
                            this.ws.newgen.add_template(None, this.lang);
                            cx.notify();
                        }))
                        .child("+")
                        .child(self.t("新增模板", "新增模板", "New template", "새 템플릿", "テンプレート追加")),
                )))
            .child(div().flex().flex_wrap().items_center().gap(u(4.))
                .children(statuses.map(|(status, label)| {
                    chip(format!("ng-status-{status:?}"), label, f.status == status)
                        .on_click(cx.listener(move |this, _, _, cx| this.newgen_filter(|f| f.status = status, cx)))
                }))
                .children(active.into_iter().flatten()))
            .when(results.rows.is_empty(), |d| d.child(note(self.t(
                "沒有符合的模板。請清除篩選或修改搜尋文字。", "没有符合的模板。请清除筛选或修改搜索文字。",
                "No matching templates. Clear filters or change your search.",
                "일치하는 템플릿이 없습니다. 필터를 지우거나 검색어를 바꾸세요.", "該当するテンプレートがありません。絞り込みを解除するか検索語を変更してください。",
            ).to_owned(), tok::MUTED)))
    }

    fn render_newgen_overview(&self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let lang = self.lang;
        let by = desk.overview_by;
        let labels = [
            self.t("位置", "位置", "Position", "포지션", "ポジション"),
            self.t("地區", "地区", "Zone", "지역", "地域"),
            self.t("角色", "角色", "Role", "역할", "役割"),
        ];
        let modes = [OverviewBy::Position, OverviewBy::Zone, OverviewBy::Role];
        let (short, medium) = self.height_bounds();
        let headings = [format!("≤ {short}"), format!("{}–{medium}", short + 1), format!("≥ {}", medium + 1)];
        let groups = desk.overview(&results.rows, by);
        let peak = groups.values().flat_map(|g| g.heights).max().unwrap_or(0).max(1);
        let header = div().flex_none().flex().items_center().gap(u(5.)).px(u(8.)).h(u(24.))
            .text_color(c(tok::SUBTLE)).text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_1().min_w_0().child(format!("{} · cm", labels[by as usize])))
            .children(headings.map(|h| div().w(u(62.)).flex_none().text_center().child(h)))
            .child(div().w(u(68.)).flex_none().text_right().child(self.t("總權重", "总权重", "Weight", "가중치", "重み")))
            .child(div().w(u(57.)).flex_none().text_right().child(self.t("變更", "变更", "Changed", "변경", "変更")));
        let rows: Vec<_> = groups.into_iter().enumerate().map(|(i, (key, stats))| {
            let title = match &key {
                OverviewKey::Position(cat) => format!("{} · {}", cat.code(), category_name(*cat, lang)),
                OverviewKey::Zone(region) => region_name(*region, lang),
                OverviewKey::Role(role) => role_name(role, lang),
            };
            let group = key.clone();
            let cells = SIZE_CLASSES.map(|size| {
                let count = stats.heights[size as usize];
                let key = key.clone();
                div().id(SharedString::from(format!("ng-height-{i}-{size}")))
                    .relative().flex_none().w(u(62.)).h(u(26.)).rounded(u(5.))
                    .flex().items_center().justify_center().bg(c(tok::SURFACE_SUBTLE))
                    .when(count == 0, |d| d.text_color(c(tok::GHOST_INK)))
                    .when(count > 0, |d| d.cursor(CursorStyle::PointingHand)
                        .hover(|s| s.bg(c(tok::PRIMARY_SOFT)))
                        .on_click(cx.listener(move |this, _, _, cx| this.newgen_drill_down(&key, Some(size), cx)))
                        .child(div().absolute().left_0().bottom_0().h(u(3.)).rounded(u(2.))
                            .w(relative(count as f32 / peak as f32)).bg(c(tok::PRIMARY))))
                    .child(count.to_string())
            });
            div().flex_none().flex().items_center().gap(u(5.)).px(u(8.)).h(u(39.))
                .border_b_1().border_color(c(tok::GRID)).font_family(FONT_MONO).text_size(u(11.5))
                .child(div().id(SharedString::from(format!("ng-open-group-{i}")))
                    .flex_1().min_w_0().flex().items_center().gap(u(5.)).cursor(CursorStyle::PointingHand)
                    .hover(|s| s.text_color(c(tok::PRIMARY)))
                    .on_click(cx.listener(move |this, _, _, cx| this.newgen_drill_down(&group, None, cx)))
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .child(div().flex_none().text_color(c(tok::MUTED)).child(stats.heights.iter().sum::<usize>().to_string())))
                .children(cells)
                .child(div().w(u(68.)).flex_none().text_right().child(stats.weight.to_string()))
                .child(div().w(u(57.)).flex_none().text_right()
                    .text_color(c(if stats.changed > 0 { tok::BOOST_INK } else { tok::SUBTLE })).child(stats.changed.to_string()))
        }).collect();
        div().flex_1().min_h_0().flex().flex_col().gap(u(4.))
            .child(div().flex_none().child(self.render_seg_control(
                "ng-overview-by", &labels.map(SharedString::from), by as usize, 28.,
                move |this, i, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.overview_by = modes[i];
                    cx.notify();
                }, cx,
            )))
            .child(header)
            .child(div().id(SharedString::from(format!("ng-overview-{by:?}")))
                .flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(rows))
            .into_any_element()
    }

    fn render_atypical_profiles(&self, cx: &mut Context<Self>) -> AnyElement {
        let label = self.t("非典型球員 7.5%", "非典型球员 7.5%", "Atypical profiles 7.5%", "비정형 선수 7.5%", "個性派選手 7.5%");
        card().child(div().flex().items_center().gap(u(10.))
            .child(chip("ng-atypical", label, self.ws.newgen.params.rules.elite_atypical)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.edit(|_, p| p.rules.elite_atypical = !p.rules.elite_atypical);
                    cx.notify();
                })))
            .child(div().flex_1().min_w_0().child(note(self.t(
                "依位置在訓練組合間轉移權重。5.5% 的球員交換 1 對，2% 交換 2 或 3 對。角色、CA 和 PA 不變。",
                "按位置在训练组合间转移权重。5.5% 的球员交换 1 对，2% 交换 2 或 3 对。角色、CA 和 PA 不变。",
                "Shift weight between training bundles by position. 5.5% of players get one exchange, 2% get two or three. Role, CA and PA stay the same.",
                "포지션별 훈련 묶음 간에 가중치를 옮깁니다. 전체 선수의 5.5%는 한 쌍, 2%는 두세 쌍을 교환합니다. 역할, CA, PA는 그대로입니다.",
                "ポジションに応じて練習項目のグループ間で重みを移します。全選手の5.5%は1組、2%は2～3組が対象です。役割、CA、PA は変わりません。",
            ).to_owned(), tok::MUTED))))
            .into_any_element()
    }

    fn render_preferred_feet(&self, category: Option<PosCategory>, cx: &mut Context<Self>) -> AnyElement {
        let rules = &self.ws.newgen.params.rules;
        let left = self.t("左腳", "左脚", "Left", "왼발", "左足");
        let right = self.t("右腳", "右脚", "Right", "오른발", "右足");
        let custom = self.t("自訂 %", "自定义 %", "Custom %", "직접 설정 %", "指定 %");
        let mut panel = card().child(card_title(
            self.t("主位置慣用腳", "主位置惯用脚", "Preferred foot by primary position", "주 포지션별 주발", "メインポジション別の利き足").to_owned(),
            Some(self.t("左腳機率 (%)", "左脚概率 (%)", "Left-footed (%)", "왼발 확률 (%)", "左利きの確率 (%)").to_owned()),
        ));
        for (pos, _) in PosCategory::POSITIONS {
            if category.is_some_and(|cat| cat != pos && cat != pos.native()) {
                continue;
            }
            let value = rules.left_foot_pct.get(&pos).copied();
            let choice = |label: &'static str, pct: Option<u8>| {
                chip(SharedString::from(format!("ng-foot-{pos:?}-{pct:?}")), label, value == pct)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        if let Some(pct) = pct {
                            this.ws.newgen.set_field(NewgenField::LeftFoot(pos), f64::from(pct));
                        } else {
                            this.ws.newgen.edit(|_, p| { p.rules.left_foot_pct.remove(&pos); });
                        }
                        cx.notify();
                    }))
            };
            let mut name = div().flex_1().min_w_0().flex().flex_col().text_size(u(11.5)).child(category_name(pos, self.lang));
            let pa = self.ws.newgen.preview_pa as u16;
            if rules.elite_weak_foot && let Some(counts) = fm27_tuner_core::newgen::elite::weak_foot_counts(pos, pa) {
                let total = f64::from(counts.iter().sum::<u16>());
                let low = pct(f64::from(counts[..7].iter().sum::<u16>()) / total);
                let high = pct(f64::from(counts[14..].iter().sum::<u16>()) / total);
                name = name.child(div().text_size(u(10.)).text_color(c(tok::MUTED))
                    .child(format!("PA {pa} · ≤7: {low} · ≥15: {high}")));
            }
            let row = div().flex().items_center().gap(u(6.))
                .child(div().w(u(34.)).flex_none().font_family(FONT_MONO).text_size(u(12.)).child(pos.code()))
                .child(name)
                .child(choice("FM", None)).child(choice(left, Some(100))).child(choice(right, Some(0)));
            let field = NewgenField::LeftFoot(pos);
            let target = EditTarget::NewgenNum(field);
            let control = if value.is_some() || self.editing.as_ref().is_some_and(|e| e.target == target) {
                self.render_ng_stepper(field, value.is_some(), cx)
            } else {
                chip(SharedString::from(format!("ng-foot-custom-{pos:?}")), custom, false)
                    .w(u(112.)).justify_center()
                    .on_click(cx.listener(move |this, _, window, cx| this.begin_edit(target, window, cx)))
                    .into_any_element()
            };
            panel = panel.child(row.child(control));
        }
        panel.child(div().flex().flex_wrap().gap(u(6.))
            .child(chip("ng-weak-pa", self.t("各位置與 PA 的弱腳", "各位置与 PA 的弱脚", "Weak foot by position & PA", "포지션·PA별 약발", "ポジション・PA別の逆足"), rules.elite_weak_foot)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.edit(|_, p| p.rules.elite_weak_foot = !p.rules.elite_weak_foot);
                    cx.notify();
                })))
            .child(chip("ng-both-wings", self.t("雙翼約 41%", "双翼约 41%", "Both wings ≈ 41%", "양쪽 윙 약 41%", "両ウイング約41%"), rules.elite_both_wings)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.edit(|_, p| p.rules.elite_both_wings = !p.rules.elite_both_wings);
                    cx.notify();
                }))))
        .child(note(self.t(
            "FM 保留遊戲選擇的慣用腳。自訂機率在角色調整後套用。弱腳與雙翼開關適用於所有地區、身高及相關位置。",
            "FM 保留游戏选择的惯用脚。自定义概率在角色调整后应用。弱脚与双翼开关适用于所有地区、身高及相关位置。",
            "FM keeps the game’s preferred foot. Percentages apply after role swaps. Both switches apply across all zones, heights and eligible positions.",
            "FM은 게임의 주발을 유지합니다. 확률은 역할 보정 후 적용됩니다. 두 옵션은 모든 지역·키 및 해당 포지션에 적용됩니다.",
            "FM は利き足をゲームに任せます。確率は役割の補正後に適用します。両設定とも全地域・全身長・全対象ポジションに適用します。",
        ).to_owned(), tok::MUTED)).into_any_element()
    }

    fn render_role_mix_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let desk = &self.ws.newgen;
        let f = &desk.filters;
        let cat = f.category?;
        let draw = role_draw(&desk.templates, SelectionQuery { categories: &[cat], region: f.region, size_class: f.size, group: f.group });
        let title = match self.lang {
            Lang::ZhTw => format!("{} 的角色分佈", category_name(cat, self.lang)),
            Lang::ZhCn => format!("{} 的角色分布", category_name(cat, self.lang)),
            Lang::En => format!("Role mix – {}", category_name(cat, self.lang)),
            Lang::Ko => format!("역할 분포 – {}", category_name(cat, self.lang)),
            Lang::Ja => format!("役割の分布 – {}", category_name(cat, self.lang)),
        };
        let mut scope = vec![f.region.map_or_else(|| self.t("所有地區", "所有地区", "all zones", "모든 지역", "全地域").to_owned(), |r| region_name(r, self.lang))];
        let (short, medium) = self.height_bounds();
        scope.push(f.size.map_or_else(|| self.t("所有身高", "所有身高", "all heights", "모든 키", "全身長").to_owned(), |s| size_class_name(s, short, medium, self.lang)));
        if let Some(group) = f.group {
            scope.push(group_name(group, self.lang));
        }
        let rows: Vec<AnyElement> = draw
            .roles
            .iter()
            .map(|r| {
                let key = r.role.clone();
                let active = f.role.as_ref() == Some(&key);
                chip(format!("ng-mix-{key}"), format!("{} · {}", role_name(&key, self.lang), pct(r.share)), active)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.newgen_filter(|f| f.role = (!active).then(|| key.clone()), cx);
                    }))
                    .into_any_element()
            })
            .collect();
        Some(
            card()
                .child(card_title(title, Some(scope.join(" · "))))
                .child(div().id("ng-mix-roles").max_h(u(74.)).overflow_y_scroll().flex().flex_wrap().gap(u(4.)).children(rows))
                .when(draw.roles.is_empty(), |d| d.child(note(self.t("沒有可抽選的模板：此組合不會產生角色。", "没有可抽选的模板：此组合不会产生角色。", "No template can be drawn: this combination gets no role.", "뽑을 템플릿이 없어 역할이 정해지지 않습니다.", "抽選できるテンプレートがなく、役割は付きません。").to_owned(), tok::WARN)))
                .when(draw.zone_fallback, |d| d.child(note(self.t("此地區沒有模板，遊戲會改用所有地區的模板。", "此地区没有模板，游戏会改用所有地区的模板。", "No template for this zone: the game falls back to all zones.", "이 지역 템플릿이 없어 모든 지역 템플릿을 사용합니다.", "この地域のテンプレートがないため、全地域から選ばれます。").to_owned(), tok::MUTED)))
                .into_any_element(),
        )
    }

    fn render_newgen_templates(&self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let visible = std::rc::Rc::new(results.rows.clone());
        let total = visible.len();
        let mix = self.render_role_mix_card(cx);
        let desk = &self.ws.newgen;
        let sort = desk.sort;
        let order = [
            (TemplateSort::Table, self.t("原順序", "原顺序", "Table order", "기본 순서", "元の順序")),
            (TemplateSort::Name, self.t("名稱 A–Z", "名称 A–Z", "Name A–Z", "이름순", "名前順")),
            (TemplateSort::WeightDesc, self.t("權重 ↓", "权重 ↓", "Weight ↓", "가중치 ↓", "重み ↓")),
            (TemplateSort::WeightAsc, self.t("權重 ↑", "权重 ↑", "Weight ↑", "가중치 ↑", "重み ↑")),
        ];
        let controls = div().flex_none().flex().flex_wrap().items_center().gap(u(4.))
            .children(order.map(|(mode, label)| {
                chip(format!("ng-sort-{mode:?}"), label, sort == mode)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.sort = mode;
                        this.ws.newgen.list_scroll.scroll_to_item(0, ScrollStrategy::Center);
                        cx.notify();
                    }))
            }))
            .child(div().flex_1())
            .when(total > 0, |d| d.child(chip("ng-bulk", format!("{} · {total}", self.t(
                "批次權重", "批量权重", "Edit weights", "가중치 일괄 편집", "重みの一括編集",
            )), desk.bulk_open)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.bulk_open = !this.ws.newgen.bulk_open;
                    cx.notify();
                }))));
        let batch = (desk.bulk_open && total > 0).then(|| {
            let actions = [
                (WeightEdit::Decrease, "−10 %"),
                (WeightEdit::Increase, "+10 %"),
                (WeightEdit::Restore, self.t("還原原版權重", "还原原版权重", "Restore vanilla weights", "기본 가중치 복원", "標準の重みに戻す")),
            ];
            div().flex_none().flex().flex_wrap().items_center().gap(u(6.)).p(u(6.)).rounded(u(7.)).bg(c(tok::PRIMARY_SOFT))
                .child(div().text_size(u(11.5)).font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{}: {total}", self.t("所有篩選結果", "所有筛选结果", "All matches", "모든 검색 결과", "該当する全件"))))
                .children(actions.into_iter().enumerate().map(|(i, (action, label))| {
                    let rows = visible.clone();
                    chip(format!("ng-bulk-{i}"), label, false)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.commit_active_edit_buffer();
                            let changed = this.ws.newgen.edit_weights(&rows, action);
                            this.ws.newgen.bulk_open = false;
                            let msg = if changed {
                                this.t("權重已更新（Ctrl+Z 可復原）", "权重已更新（Ctrl+Z 可撤销）", "Weights updated · Ctrl+Z to undo", "가중치 변경됨 · Ctrl+Z로 취소", "重みを変更しました · Ctrl+Z で元に戻す")
                            } else {
                                this.t("沒有權重變更", "没有权重变化", "No weights changed", "변경된 가중치 없음", "重みに変更はありません")
                            };
                            this.set_toast(if changed { ToastKind::Success } else { ToastKind::Warning }, msg, None, cx);
                            cx.notify();
                        }))
                }))
        });
        let head = |label: &str, w: Option<f32>| {
            let d = div().text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::SUBTLE)).whitespace_nowrap().child(label.to_owned());
            match w {
                Some(w) => d.w(u(w)).flex_none(),
                None => d.flex_1().min_w_0(),
            }
        };
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(u(8.))
            .px(u(8.))
            .h(u(24.))
            .border_b_1()
            .border_color(c(tok::LINE))
            .child(head(self.t("名稱", "名称", "Name", "이름", "名前"), None))
            .child(head(self.t("地區", "地区", "Zone", "지역", "地域"), Some(85.)))
            .child(head(self.t("身高", "身高", "Height", "키", "身長"), Some(72.)))
            .child(head(self.t("權重", "权重", "Weight", "가중치", "重み"), Some(112.)))
            .child(head(self.t("機率", "概率", "Chance", "확률", "確率"), Some(56.)));
        let list = uniform_list("ng-templates", total, cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range.map(|i| this.render_ng_template_row(visible[i], cx)).collect()
        }))
        .track_scroll(desk.list_scroll.clone())
        .flex_1().w_full();
        div().flex_1().min_h_0().flex().flex_col().gap(u(6.))
            .child(div().id(SharedString::from(format!("ng-rules-{:?}", desk.filters.category)))
                .max_h(relative(0.45)).min_h_0().overflow_y_scroll().flex().flex_col().gap(u(6.))
                .children(desk.filters.category.map(|cat| self.render_preferred_feet(Some(cat), cx)))
                .child(self.render_atypical_profiles(cx))
                .children(mix))
            .child(controls)
            .children(batch)
            .child(div().flex_1().min_h_0().overflow_hidden().rounded(u(8.))
                .border_1().border_color(c(tok::LINE)).flex().flex_col().child(header).child(list))
            .into_any_element()
    }

    fn render_ng_template_row(&self, idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let lang = self.lang;
        let (short, medium) = self.height_bounds();
        let t = &desk.templates[idx];
        let id = t.id;
        let selected = desk.selected == Some(id);
        let marker = match desk.template_state(t) {
            TemplateState::Added => Some(("+", tok::ROLL_INK)),
            TemplateState::Modified => Some(("●", tok::BOOST_INK)),
            TemplateState::Renamed => Some(("✎", tok::MUTED)),
            TemplateState::Vanilla => None,
        };
        let share = template_share(&desk.templates, t);
        div().id(SharedString::from(format!("ng-row-{id}")))
            .relative().w_full().h(u(44.)).flex_none().flex().items_center()
            .gap(u(8.)).px(u(8.)).py(u(3.)).border_b_1().border_color(c(tok::GRID))
            .cursor(CursorStyle::PointingHand)
            .when(selected, |d| d.bg(c(tok::PRIMARY_SOFT))
                .child(div().absolute().left_0().top_0().bottom_0().w(u(3.)).bg(c(tok::PRIMARY))))
            .when(!selected, |d| d.hover(|s| s.bg(c(tok::SURFACE_SUBTLE))))
            .on_click(cx.listener(move |this, _, _, cx| this.newgen_select(id, cx)))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().flex().items_center().gap(u(4.)).text_size(u(12.)).font_weight(FontWeight::MEDIUM)
                    .children(marker.map(|(m, ink)| div().flex_none().text_size(u(10.)).text_color(c(ink)).child(m)))
                    .child(div().min_w_0().truncate().child(desk.display_name(idx))))
                .child(div().text_size(u(10.5)).text_color(c(tok::MUTED)).truncate()
                    .child(format!("#{id} · {} · {} · {}", t.category.code(), role_name(&t.role, lang), group_name(t.dominant_group, lang)))))
            .child(div().w(u(85.)).flex_none().text_size(u(11.5)).truncate().child(region_name(t.region, lang)))
            .child(div().w(u(72.)).flex_none().text_size(u(11.5)).whitespace_nowrap().child(size_class_name(t.size_class, short, medium, lang)))
            .child(self.render_ng_stepper(NewgenField::Weight(id), desk.vanilla_of(id).is_none_or(|v| v.weight != t.weight), cx))
            .child(div().w(u(56.)).flex_none().text_right().font_family(FONT_MONO).text_size(u(11.)).child(pct(share)))
            .into_any_element()
    }

    fn render_newgen_distributions(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let desk = &self.ws.newgen;
        let p = &desk.params;
        let none_line = |g: ParamGroup| {
            let v = p.cascade_none_pct(g);
            let msg = match lang {
                Lang::ZhTw => format!("沒有次要位置：{v:.2} %"),
                Lang::ZhCn => format!("没有次要位置：{v:.2} %"),
                Lang::En => format!("No secondary position: {v:.2} %"),
                Lang::Ko => format!("보조 포지션 없음: {v:.2} %"),
                Lang::Ja => format!("サブポジションなし：{v:.2} %"),
            };
            note(msg, if v < 0.0 { tok::ERR } else { tok::MUTED }).into_any_element()
        };
        let amr = self.param_group_card(
            self.t("次要位置：主位置 AMR", "次要位置：主位置 AMR", "Secondary positions – primary AMR", "보조 포지션 – 주 포지션 AMR", "サブポジション – メイン AMR"),
            Some(self.t("最終機率", "最终概率", "final chances", "최종 확률", "最終確率").to_owned()),
            &[ParamKey::AmrToAml, ParamKey::AmrToMr, ParamKey::AmrToWbr, ParamKey::AmrToAmc],
            vec![none_line(ParamGroup::AmrCascade)],
            cx,
        );
        let aml = self.param_group_card(
            self.t("次要位置：主位置 AML", "次要位置：主位置 AML", "Secondary positions – primary AML", "보조 포지션 – 주 포지션 AML", "サブポジション – メイン AML"),
            Some(self.t("最終機率", "最终概率", "final chances", "최종 확률", "最終確率").to_owned()),
            &[ParamKey::AmlToAmr, ParamKey::AmlToMl, ParamKey::AmlToWbl, ParamKey::AmlToAmc],
            vec![none_line(ParamGroup::AmlCascade)],
            cx,
        );
        let secondary = self.param_group_card(
            self.t("次要位置評分", "次要位置评分", "Secondary position rating", "보조 포지션 평점", "サブポジション評価"),
            Some(self.t("均勻抽選", "均匀抽选", "uniform draw", "균등 추첨", "一様抽選").to_owned()),
            &[ParamKey::SecondaryMin, ParamKey::SecondaryMax],
            vec![],
            cx,
        );

        // Strong foot + role swap + resulting left-footed AMR table.
        let swap_chips = |list: &Vec<String>, cats: &[PosCategory], wing: bool| -> Vec<AnyElement> {
            let mut roles: Vec<String> = Vec::new();
            for cat in cats {
                for r in roles_in_category(&desk.vanilla, *cat) {
                    if !roles.contains(&r) {
                        roles.push(r);
                    }
                }
            }
            roles
                .into_iter()
                .map(|r| {
                    let on = list.contains(&r);
                    let key = r.clone();
                    chip(SharedString::from(format!("ng-swap-{wing}-{r}")), role_name(&r, lang), on)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let key = key.clone();
                            this.ws.newgen.edit(|_, p| {
                                let list = if wing { &mut p.wing_swap_roles } else { &mut p.fullback_swap_roles };
                                fm27_tuner_core::newgen::NewgenParams::toggle_swap_role(list, &key);
                            });
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect()
        };
        let wing_chips = swap_chips(&p.wing_swap_roles, &[PosCategory::Wing, PosCategory::WideMid], true);
        let fb_chips = swap_chips(&p.fullback_swap_roles, &[PosCategory::FullBack, PosCategory::WingBack], false);
        let (short, medium) = self.height_bounds();
        let size_head: Vec<AnyElement> = SIZE_CLASSES
            .iter()
            .map(|s| div().w(u(84.)).flex_none().text_right().text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::SUBTLE)).child(size_class_name(*s, short, medium, lang)).into_any_element())
            .collect();
        let mut foot_rows: Vec<AnyElement> = vec![div().flex().gap(u(4.)).child(div().flex_1()).children(size_head).into_any_element()];
        for r in desk.regions() {
            let cells: Vec<AnyElement> = SIZE_CLASSES
                .iter()
                .map(|s| {
                    let v = amr_left_foot_probability(&desk.templates, p, Some(r), Some(*s));
                    div().w(u(84.)).flex_none().text_right().font_family(FONT_MONO).text_size(u(11.)).child(pct(v)).into_any_element()
                })
                .collect();
            foot_rows.push(
                div()
                    .flex()
                    .gap(u(4.))
                    .py(u(1.))
                    .border_b_1()
                    .border_color(c(tok::GRID))
                    .child(div().flex_1().min_w_0().text_size(u(11.5)).overflow_hidden().whitespace_nowrap().child(region_name(r, lang)))
                    .children(cells)
                    .into_any_element(),
            );
        }
        let swap_title = |s: &str| div().pt(u(4.)).text_size(u(11.5)).font_weight(FontWeight::SEMIBOLD).child(s.to_owned()).into_any_element();
        let foot = self.param_group_card(
            self.t("慣用腳模擬", "惯用脚模拟", "Strong foot simulation", "주발 시뮬레이션", "利き足シミュレーション"),
            None,
            &[ParamKey::LeftFootRightSide, ParamKey::LeftFootLeftSide, ParamKey::LeftFootLeftSideAlt],
            {
                let mut v = vec![
                    swap_title(self.t("交換雙腳的角色（內切邊鋒）", "交换双脚的角色（内切边锋）", "Roles that swap the feet – inverted wingers", "주발을 바꾸는 역할 – 반대발 윙어", "利き足を入れ替える役割 – 逆足ウインガー")),
                    div().flex().flex_wrap().gap(u(4.)).children(wing_chips).into_any_element(),
                    swap_title(self.t("交換雙腳的角色（內收邊後衛）", "交换双脚的角色（内收边后卫）", "Roles that swap the feet – inverted full-backs", "주발을 바꾸는 역할 – 반대발 풀백", "利き足を入れ替える役割 – 逆足サイドバック")),
                    div().flex().flex_wrap().gap(u(4.)).children(fb_chips).into_any_element(),
                    swap_title(self.t("結果：主位置 AMR 新生球員為左腳的機率", "结果：主位置 AMR 新生球员为左脚的概率", "Result – chance that a primary AMR newgen is left-footed", "결과 – 주 포지션 AMR 유망주가 왼발잡이일 확률", "結果 – メイン AMR のニューゲンが左利きになる確率")),
                ];
                v.extend(foot_rows);
                v
            },
            cx,
        );

        // Role mix of an AMR with the cascade (uses rail zone/height filters).
        let mix = amr_role_draw(&desk.templates, p, desk.filters.region, desk.filters.size);
        let mix_rows: Vec<AnyElement> = mix
            .roles
            .iter()
            .take(10)
            .map(|r| {
                div()
                    .flex()
                    .items_center()
                    .gap(u(8.))
                    .text_size(u(11.5))
                    .child(div().w(u(170.)).flex_none().overflow_hidden().whitespace_nowrap().child(role_name(&r.role, lang)))
                    .child(div().flex_1().child(share_bar(r.share, if p.wing_swap_roles.contains(&r.role) { tok::ROLL } else { tok::PRIMARY })))
                    .child(div().w(u(56.)).flex_none().text_right().font_family(FONT_MONO).child(pct(r.share)))
                    .into_any_element()
            })
            .collect();
        let scope = format!(
            "{} · {}",
            desk.filters.region.map_or_else(|| self.t("所有地區", "所有地区", "all zones", "모든 지역", "全地域").to_owned(), |r| region_name(r, lang)),
            desk.filters.size.map_or_else(|| self.t("所有身高", "所有身高", "all heights", "모든 키", "全身長").to_owned(), |s| size_class_name(s, short, medium, lang)),
        );
        let amr_mix = card()
            .child(card_title(self.t("主位置 AMR 的角色分佈（含次要位置）", "主位置 AMR 的角色分布（含次要位置）", "Role mix of a primary AMR (with secondary positions)", "주 포지션 AMR의 역할 분포 (보조 포지션 포함)", "メイン AMR の役割分布（サブポジション込み）").to_owned(), Some(scope)))
            .children(mix_rows)
            .child(note(self.t("左側的地區與身高篩選會套用到這裡。", "左侧的地区与身高筛选会套用到这里。", "The zone and height filters on the left apply here.", "왼쪽의 지역·키 필터가 여기에 적용됩니다.", "左の地域・身長フィルターがここに適用されます。").to_owned(), tok::MUTED))
            .into_any_element();

        // Weak foot preview.
        let (ca, pa) = (desk.preview_ca, desk.preview_pa);
        let mut profiles = vec![(50, 100), (60, 130), (80, 160)];
        if !profiles.contains(&(ca, pa)) {
            profiles.insert(0, (ca, pa));
        }
        let col = |s: &str, w: f32| div().w(u(w)).flex_none().text_right().text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::SUBTLE)).child(s.to_owned());
        let right = self.t("右腳球員", "右脚球员", "Right-footed", "오른발잡이", "右利き");
        let left = self.t("左腳球員", "左脚球员", "Left-footed", "왼발잡이", "左利き");
        let mut wf_rows: Vec<AnyElement> = vec![div()
            .flex()
            .gap(u(4.))
            .child(div().flex_1())
            .child(col(self.t("平均", "平均", "Mean", "평균", "平均"), 52.))
            .child(col("≤ 7", 56.))
            .child(col("≥ 15", 56.))
            .child(col("≥ 18", 56.))
            .into_any_element()];
        for (pca, ppa) in profiles {
            for (weak_left, who) in [(true, right), (false, left)] {
                let d = weak_foot_distribution(p, pca, ppa, weak_left);
                let (mean, low, two) = weak_foot_summary(&d);
                let elite: f64 = d[18..].iter().sum();
                let mono = |s: String, w: f32| div().w(u(w)).flex_none().text_right().font_family(FONT_MONO).text_size(u(11.)).child(s);
                wf_rows.push(
                    div()
                        .flex()
                        .gap(u(4.))
                        .py(u(1.))
                        .border_b_1()
                        .border_color(c(tok::GRID))
                        .when(pca == ca && ppa == pa, |d| d.bg(c(tok::PRIMARY_SOFT)))
                        .child(div().flex_1().min_w_0().text_size(u(11.5)).whitespace_nowrap().overflow_hidden().child(format!("CA {pca} / PA {ppa} · {who}")))
                        .child(mono(format!("{mean:.1}"), 52.))
                        .child(mono(pct(low), 56.))
                        .child(mono(pct(two), 56.))
                        .child(mono(pct(elite), 56.))
                        .into_any_element(),
                );
            }
        }
        let preview_inputs = div()
            .flex()
            .items_center()
            .gap(u(8.))
            .pt(u(4.))
            .child(div().text_size(u(11.5)).font_weight(FontWeight::SEMIBOLD).child(self.t("試算", "试算", "Try a profile", "프로필 시험", "試算")))
            .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child("CA"))
            .child(self.render_ng_stepper(NewgenField::PreviewCa, false, cx))
            .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child("PA"))
            .child(self.render_ng_stepper(NewgenField::PreviewPa, false, cx))
            .into_any_element();
        let mut wf_extra = vec![
            swap_title(self.t("結果：弱腳評分（≥ 15 視為雙腳均衡）", "结果：弱脚评分（≥ 15 视为双脚均衡）", "Result – weak-foot rating (≥ 15 counts as two-footed)", "결과 – 약발 평점 (≥ 15는 양발)", "結果 – 逆足評価（≥ 15 は両足）")),
            preview_inputs,
        ];
        wf_extra.extend(wf_rows);
        let weak = self.param_group_card(
            self.t("弱腳", "弱脚", "Weak foot", "약발", "逆足"),
            Some(self.t("依序嘗試，機率 1/k", "依序尝试，概率 1/k", "tried in order, chance 1/k", "순서대로 시도, 확률 1/k", "順に判定・確率 1/k").to_owned()),
            &[
                ParamKey::WeakBase1,
                ParamKey::WeakBase2,
                ParamKey::WeakBase3,
                ParamKey::WeakBase4,
                ParamKey::WeakPaTier1,
                ParamKey::WeakPaDiv1,
                ParamKey::WeakPaTier2,
                ParamKey::WeakPaDiv2,
                ParamKey::WeakRescueRight,
                ParamKey::WeakRescueLeft,
            ],
            wf_extra,
            cx,
        );
        let height = self.param_group_card(
            self.t("身高分級", "身高分级", "Height classes", "키 등급", "身長区分"),
            None,
            &[ParamKey::HeightShortMax, ParamKey::HeightMediumMax, ParamKey::HeightShortMaxW, ParamKey::HeightMediumMaxW],
            vec![],
            cx,
        );
        let retouch = self.param_group_card(
            self.t("後續修正", "后续修正", "Later retouches", "후속 보정", "後処理の補正"),
            None,
            &[ParamKey::Retouch10, ParamKey::Retouch11, ParamKey::Retouch12, ParamKey::DefensiveCap],
            vec![],
            cx,
        );
        div()
            .id("ng-dist-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(u(8.))
            .child(self.render_preferred_feet(None, cx))
            .child(self.render_atypical_profiles(cx))
            .child(note(self.t(
                "以下常數僅供模擬。次要位置與弱腳的預覽不含上方規則的效果。",
                "以下常数仅供模拟。次要位置与弱脚的预览不含上方规则的效果。",
                "The constants below are for simulation only. Secondary positions and weak-foot results show FM’s draws before the adjustments above.",
                "아래 상수는 미리보기 전용입니다. 보조 포지션과 약발 수치는 위 규칙을 적용하기 전의 결과입니다.",
                "以下の定数はシミュレーション専用です。サブポジションと逆足の結果は上の設定の適用前の値です。",
            ).to_owned(), tok::MUTED))
            .child(amr_mix)
            .child(amr)
            .child(aml)
            .child(secondary)
            .child(foot)
            .child(weak)
            .child(height)
            .child(retouch)
            .into_any_element()
    }

    // -----------------------------------------------------------------------------------------
    // Dossier
    // -----------------------------------------------------------------------------------------

    fn render_ng_summary(&self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.newgen;
        let stats = &results.totals;
        let (modified, added, removed, params) = desk.vanilla_diff();
        let metric = |label: &'static str, value: String| {
            div().flex().items_center().justify_between().text_size(u(12.))
                .child(div().text_color(c(tok::MUTED)).child(label))
                .child(div().font_family(FONT_MONO).font_weight(FontWeight::SEMIBOLD).child(value))
        };
        let changes = card()
            .child(card_title(self.t("全表與原版比較", "全表与原版比较", "All changes vs. vanilla", "전체 기본값 대비 변경", "全体の標準との差分").to_owned(), None))
            .child(metric(self.t("修改或改名", "修改或改名", "Modified or renamed", "수정 또는 이름 변경", "変更・名前変更"), modified.to_string()))
            .child(metric(self.t("新增", "新增", "Added", "추가", "追加"), added.to_string()))
            .child(metric(self.t("刪除", "删除", "Removed", "삭제", "削除"), removed.to_string()))
            .child(metric(self.t("生成常數", "生成常数", "Generator constants", "생성 상수", "生成定数"), params.to_string()));
        let mut summary = div().id("ng-summary").flex_1().min_h_0().overflow_y_scroll()
            .p(u(12.)).flex().flex_col().gap(u(8.));
        if desk.view == NewgenView::Distributions {
            return dossier_frame().child(summary.child(changes)).into_any_element();
        }
        summary = summary.child(card()
            .child(card_title(self.t("篩選結果", "筛选结果", "Matching templates", "검색 결과", "絞り込み結果").to_owned(), Some(format!("{} / {}", results.rows.len(), desk.templates.len()))))
            .child(metric(self.t("可抽選", "可抽选", "Active", "활성", "抽選対象"), (results.rows.len() - stats.disabled).to_string()))
            .child(metric(self.t("權重 0", "权重 0", "Weight 0", "가중치 0", "重み 0"), stats.disabled.to_string()))
            .child(metric(self.t("總權重", "总权重", "Total weight", "총 가중치", "重みの合計"), stats.weight.to_string()))
            .child(metric(self.t("有變更", "有变更", "Changed", "변경됨", "変更あり"), stats.changed.to_string())))
            .child(changes);
        if !results.rows.is_empty() {
            let mut roles: Vec<_> = desk.overview(&results.rows, OverviewBy::Role).into_iter().collect();
            roles.sort_by_key(|(_, s)| std::cmp::Reverse(s.weight));
            let rows = roles.into_iter().map(|(key, s)| {
                let OverviewKey::Role(role) = &key else { unreachable!() };
                let fraction = s.weight as f64 / stats.weight.max(1) as f64;
                div().id(SharedString::from(format!("ng-summary-{role}"))).flex_none()
                    .flex().items_center().gap(u(8.)).py(u(3.)).text_size(u(11.5))
                    .cursor(CursorStyle::PointingHand).hover(|style| style.bg(c(tok::PRIMARY_SOFT)))
                    .child(div().w(u(165.)).flex_none().truncate().child(role_name(role, self.lang)))
                    .child(div().flex_1().child(share_bar(fraction, tok::PRIMARY)))
                    .child(div().w(u(62.)).flex_none().text_right().font_family(FONT_MONO).child(s.weight.to_string()))
                    .on_click(cx.listener(move |this, _, _, cx| this.newgen_drill_down(&key, None, cx)))
            });
            summary = summary.child(card()
                .child(card_title(self.t("各角色權重", "各角色权重", "Weight by role", "역할별 가중치", "役割別の重み").to_owned(),
                    Some(self.t("點選角色以篩選", "点击角色筛选", "Select a role to filter", "역할을 눌러 필터링", "役割を選択して絞り込み").to_owned())))
                .children(rows));
        }
        dossier_frame().child(summary).into_any_element()
    }

    fn render_ng_details(&self, idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let desk = &self.ws.newgen;
        let t = &desk.templates[idx];
        let id = t.id;
        let auto = desk.cached_name(idx).to_owned();
        let (short, medium) = self.height_bounds();
        let share = template_share(&desk.templates, t);

        // Role chips: roles seen in this category, plus the current role.
        let mut roles = roles_in_category(&desk.vanilla, t.category);
        if !roles.contains(&t.role) {
            roles.push(t.role.clone());
        }
        let role_chips: Vec<AnyElement> = roles
            .into_iter()
            .map(|r| {
                let on = r == t.role;
                let key = r.clone();
                chip(SharedString::from(format!("ng-role-{r}")), role_name(&r, lang), on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let key = key.clone();
                        this.commit_active_edit_buffer();
                        this.ws.newgen.update_template(id, |t| t.role = key);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let cat_chips: Vec<AnyElement> = PosCategory::EDITABLE
            .into_iter()
            .map(|cat| {
                chip(SharedString::from(format!("ng-tcat-{cat:?}")), cat.code(), cat == t.category)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.update_template(id, |t| t.category = cat);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let group_chips: Vec<AnyElement> = DOMINANT_GROUPS
            .into_iter()
            .map(|g| {
                chip(SharedString::from(format!("ng-group-{g}")), group_name(g, lang), g == t.dominant_group)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.update_template(id, |t| t.dominant_group = g);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let region_picker = div().flex().flex_wrap().gap(u(4.)).children(desk.regions().into_iter().map(|target| {
            chip(format!("ng-pick-region-{target}"), region_name(target, lang), t.region == target)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.update_template(id, |t| t.region = target);
                    cx.notify();
                }))
        }));
        let size_labels: Vec<SharedString> = SIZE_CLASSES.iter().map(|s| SharedString::from(size_class_name(*s, short, medium, lang))).collect();
        let size_ctl = self.render_seg_control(
            "ng-tsize",
            &size_labels,
            t.size_class as usize,
            26.,
            move |this, i, _, cx| {
                this.commit_active_edit_buffer();
                this.ws.newgen.update_template(id, |t| t.size_class = i as u8);
                cx.notify();
            },
            cx,
        );
        let share_txt = match lang {
            Lang::ZhTw => format!("在同位置／地區／身高的模板中被抽中的機率：{}", pct(share)),
            Lang::ZhCn => format!("在同位置／地区／身高的模板中被抽中的概率：{}", pct(share)),
            Lang::En => format!("Chance to be drawn among templates with the same position, zone and height: {}", pct(share)),
            Lang::Ko => format!("같은 포지션·지역·키 템플릿 중 뽑힐 확률: {}", pct(share)),
            Lang::Ja => format!("同じポジション・地域・身長のテンプレート内で選ばれる確率：{}", pct(share)),
        };

        let name_hint = self.t(
            "留空即使用自動產生的名稱（類型＋角色＋特色）。",
            "留空即使用自动生成的名称（类型＋角色＋特色）。",
            "Leave empty to use the generated name (style + role + signature).",
            "비워 두면 자동 이름(유형 + 역할 + 특징)을 사용합니다.",
            "空欄なら自動名（タイプ＋役割＋特徴）を使います。",
        );
        let label = |s: &str| div().pt(u(6.)).text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(c(tok::SUBTLE)).child(s.to_uppercase());
        let weight_changed = desk.vanilla_of(id).is_none_or(|v| v.weight != t.weight);
        div().id("ng-dossier-scroll").flex_1().min_h_0().overflow_y_scroll().p(u(12.))
            .child(div().w_full().flex().flex_col().gap(u(6.))
                .child(label(self.t("名稱", "名称", "Name", "이름", "名前")))
                .child(self.render_ng_name_field(id, auto, cx))
                .child(note(name_hint.to_owned(), tok::MUTED))
                .child(label(self.t("權重", "权重", "Weight", "가중치", "重み")))
                .child(div().flex().items_center().gap(u(8.))
                    .child(self.render_ng_stepper(NewgenField::Weight(id), weight_changed, cx))
                    .child(div().flex_1().min_w_0().text_size(u(11.)).line_height(u(15.)).text_color(c(tok::MUTED)).child(share_txt)))
                .child(label(self.t("位置類別", "位置类别", "Position category", "포지션 분류", "ポジション区分")))
                .child(div().flex().flex_wrap().gap(u(4.)).children(cat_chips))
                .child(label(self.t("角色", "角色", "Role", "역할", "役割")))
                .child(div().flex().flex_wrap().gap(u(4.)).children(role_chips))
                .child(label(&format!("{} · {}", self.t("地區", "地区", "Zone", "지역", "地域"), t.region)))
                .child(region_picker)
                .child(label(self.t("身高", "身高", "Height", "키", "身長")))
                .child(size_ctl)
                .child(label(self.t("主導屬性組（青訓負責人篩選）", "主导属性组（青训负责人筛选）", "Dominant group (youth recruitment filter)", "주요 능력치 그룹 (유스 담당 필터)", "主要能力グループ（ユース担当フィルター）")))
                .child(div().flex().flex_wrap().gap(u(4.)).children(group_chips)))
            .into_any_element()
    }

    fn render_ng_multipliers(&self, idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let desk = &self.ws.newgen;
        let t = &desk.templates[idx];
        let id = t.id;
        let vanilla = desk.vanilla_of(id);
        let groups: [(AttrCategory, &str); 5] = [
            (AttrCategory::Technical, self.t("技術", "技术", "Technical", "기술", "テクニカル")),
            (AttrCategory::Mental, self.t("精神", "精神", "Mental", "정신", "メンタル")),
            (AttrCategory::Physical, self.t("身體", "身体", "Physical", "신체", "フィジカル")),
            (AttrCategory::Goalkeeping, self.t("守門", "守门", "Goalkeeping", "골키핑", "ゴールキーピング")),
            (AttrCategory::HiddenFoot, self.t("隱藏與雙腳", "隐藏与双脚", "Hidden & feet", "숨김 및 발", "隠し・足")),
        ];
        let not_used = self.t("生成時不使用", "生成时不使用", "not used by the generator", "생성 시 사용 안 함", "生成では未使用");
        let query = desk.attr_query.trim().to_lowercase();
        let mut mult_blocks: Vec<AnyElement> = Vec::new();
        for (cat, label) in groups {
            let mut rows: Vec<AnyElement> = Vec::new();
            for meta in KNOWN_ATTRS.iter().filter(|m| m.category == cat) {
                let slot = (meta.id - NEWGEN_ATTR_FIRST) as u8;
                let cur = t.mults[slot as usize];
                let van = vanilla.map(|v| v.mults[slot as usize]);
                let changed = van.is_none_or(|v| (v - cur).abs() >= 5e-4);
                let name = format!("{} · #{}", attr_name(meta.id, lang), meta.id);
                if (desk.changed_attrs_only && !changed) || !name.to_lowercase().contains(&query) {
                    continue;
                }
                let sub = if FEET_SLOTS.contains(&meta.id) {
                    Some(not_used.to_owned())
                } else {
                    van.filter(|_| changed).map(|v| match lang {
                        Lang::ZhTw | Lang::ZhCn => format!("原版 {v:.3}"),
                        Lang::En => format!("vanilla {v:.3}"),
                        Lang::Ko => format!("기본값 {v:.3}"),
                        Lang::Ja => format!("標準 {v:.3}"),
                    })
                };
                rows.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(u(8.))
                        .py(u(1.))
                        .when(FEET_SLOTS.contains(&meta.id), |d| d.opacity(0.55))
                        .child(field_label(name, sub))
                        .when_some(van.filter(|_| changed), |d, original| d.child(
                            chip(format!("ng-restore-{slot}"), "↺", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.commit_active_edit_buffer();
                                    this.ws.newgen.update_template(id, |t| t.mults[slot as usize] = original);
                                    cx.notify();
                                })),
                        ))
                        .child(div().w(u(50.)).flex_none().child(share_bar(f64::from(cur) / 2.0, if cur >= 1.0 { tok::PRIMARY } else { tok::GHOST })))
                        .child(self.render_ng_stepper(NewgenField::Mult(id, slot), changed, cx))
                        .into_any_element(),
                );
            }
            if !rows.is_empty() {
                mult_blocks.push(card().child(card_title(label.to_owned(), None)).children(rows).into_any_element());
            }
        }
        if mult_blocks.is_empty() {
            mult_blocks.push(note(self.t("沒有符合的屬性", "没有符合的属性", "No matching attributes", "일치하는 능력치 없음", "該当する能力がありません").to_owned(), tok::MUTED).into_any_element());
        }
        div().id("ng-attrs-scroll").flex_1().min_h_0().overflow_y_scroll().px(u(12.)).pb(u(12.))
            .flex().flex_col().gap(u(6.)).children(mult_blocks).into_any_element()
    }

    pub(crate) fn render_newgen_dossier(&self, results: &TemplateResults, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.lang;
        let desk = &self.ws.newgen;
        if desk.view == NewgenView::Overview {
            return self.render_ng_summary(results, cx);
        }
        let Some(idx) = desk.selected.and_then(|id| desk.templates.iter().position(|t| t.id == id)) else {
            return self.render_ng_summary(results, cx);
        };
        let t = &desk.templates[idx];
        let id = t.id;
        let state = desk.template_state(t);
        let (short, medium) = self.height_bounds();
        let subtitle = format!("#{id} · {} · {} · {}", role_name(&t.role, lang), region_name(t.region, lang), size_class_name(t.size_class, short, medium, lang));
        let armed = desk.armed_delete == Some(id);
        let action = |sid: &'static str, label: &str, danger: bool| {
            div()
                .id(sid)
                .flex_none()
                .h(u(26.))
                .px(u(10.))
                .rounded(u(7.))
                .border_1()
                .border_color(c(if danger { tok::ERR } else { tok::LINE_STRONG }))
                .bg(c(if danger && armed { tok::ERR_SOFT } else { tok::SURFACE }))
                .text_color(c(if danger { tok::ERR } else { tok::INK }))
                .text_size(u(11.5))
                .font_weight(FontWeight::MEDIUM)
                .flex()
                .items_center()
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.border_color(c(tok::PRIMARY)))
                .child(label.to_owned())
        };
        let state_chip = match state {
            TemplateState::Added => Some(self.t("新增", "新增", "New", "추가됨", "追加")),
            TemplateState::Modified => Some(self.t("已修改", "已修改", "Modified", "수정됨", "変更済")),
            TemplateState::Renamed => Some(self.t("已改名", "已改名", "Renamed", "이름 변경", "名前変更")),
            TemplateState::Vanilla => None,
        };
        let delete_label = if armed {
            self.t("再按一次刪除", "再按一次删除", "Click again to delete", "한 번 더 누르면 삭제", "もう一度押すと削除")
        } else {
            self.t("刪除", "删除", "Delete", "삭제", "削除")
        };
        let actions = div().flex().flex_wrap().gap(u(6.))
            .child(action("ng-dup", self.t("複製", "复制", "Duplicate", "복제", "複製"), false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.add_template(Some(id), this.lang);
                    cx.notify();
                })))
            .when(matches!(state, TemplateState::Modified | TemplateState::Renamed), |d| {
                d.child(action("ng-revert", self.t("還原此模板", "还原此模板", "Revert template", "템플릿 되돌리기", "テンプレートを戻す"), false)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.revert_template(id);
                        cx.notify();
                    })))
            })
            .child(action("ng-delete", delete_label, true).on_click(cx.listener(move |this, _, _, cx| {
                this.commit_active_edit_buffer();
                if this.ws.newgen.armed_delete == Some(id) {
                    this.ws.newgen.delete_template(id);
                } else {
                    this.ws.newgen.armed_delete = Some(id);
                }
                cx.notify();
            })));
        let tabs = [
            self.t("模板", "模板", "Template", "템플릿", "テンプレート").into(),
            self.t("屬性倍率", "属性倍率", "Attribute multipliers", "능력치 배율", "能力倍率").into(),
        ];
        let header = div().flex_none().flex().flex_col().p(u(12.)).gap(u(6.)).border_b_1().border_color(c(tok::LINE))
            .child(div().flex().items_center().gap(u(6.))
                .child(div().flex_1().min_w_0().truncate().text_size(u(15.)).font_weight(FontWeight::BOLD).child(desk.display_name(idx)))
                .children(state_chip.map(|s| div().flex_none().px(u(7.)).py(u(1.)).rounded(u(999.)).bg(c(tok::BOOST_SOFT)).text_color(c(tok::BOOST_INK)).text_size(u(10.5)).font_weight(FontWeight::SEMIBOLD).child(s)))
                .child(chip("ng-close", "×", false).on_click(cx.listener(|this, _, _, cx| {
                    this.commit_active_edit_buffer();
                    this.ws.newgen.selected = None;
                    this.ws.newgen.armed_delete = None;
                    cx.notify();
                }))))
            .child(div().text_size(u(11.)).text_color(c(tok::MUTED)).child(subtitle))
            .when(desk.view == NewgenView::Templates && !results.rows.contains(&idx), |d| d.child(
                chip("ng-reveal", self.t("不在結果中 · 清除篩選並顯示", "不在结果中 · 清除筛选并显示", "Outside results · Clear filters and show", "결과에 없음 · 필터 지우고 표시", "対象外 · 絞り込みを解除して表示"), true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.commit_active_edit_buffer();
                        this.ws.newgen.reveal_selected(this.lang);
                        cx.notify();
                    })),
            ))
            .child(actions)
            .child(self.render_seg_control("ng-detail-tab", &tabs, usize::from(desk.show_attrs), 28., |this, i, _, cx| {
                this.commit_active_edit_buffer();
                this.ws.newgen.show_attrs = i == 1;
                this.ws.newgen.armed_delete = None;
                cx.notify();
            }, cx));
        dossier_frame().child(header)
            .when(!desk.show_attrs, |d| d.child(self.render_ng_details(idx, cx)))
            .when(desk.show_attrs, |d| d
                .child(div().flex_none().p(u(12.)).flex().flex_col().gap(u(6.))
                    .child(div().flex().items_center().gap(u(5.))
                        .child(self.render_text_field("ng-attr-search", EditTarget::NewgenAttrSearch, &desk.attr_query,
                            self.t("屬性或編號…", "属性或编号…", "Attribute or #ID…", "능력치 또는 #ID…", "能力名・#ID…"), 28., cx))
                        .when(!desk.attr_query.is_empty(), |d| d.child(chip("ng-clear-attrs", "×", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.commit_active_edit_buffer();
                                this.ws.newgen.attr_query.clear();
                                cx.notify();
                            }))))
                        .child(chip("ng-attrs-changed", self.t("僅變更", "仅变更", "Changed only", "변경만", "変更のみ"), desk.changed_attrs_only)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.commit_active_edit_buffer();
                                this.ws.newgen.changed_attrs_only = !this.ws.newgen.changed_attrs_only;
                                cx.notify();
                            }))))
                    .child(note(self.t("1.00 為平均；大於 1 偏強，小於 1 偏弱。", "1.00 为平均；大于 1 偏强，小于 1 偏弱。", "1.00 is average; above 1 favours the attribute, below 1 weakens it.", "1.00이 평균이며, 1보다 크면 강화, 작으면 약화됩니다.", "1.00 が平均。1 より大きいと強く、小さいと弱くなります。").to_owned(), tok::MUTED)))
                .child(self.render_ng_multipliers(idx, cx)))
            .into_any_element()
    }
}
