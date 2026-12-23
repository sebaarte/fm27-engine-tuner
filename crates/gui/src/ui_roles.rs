use crate::app::{ToastKind, TunerApp};
use crate::i18n::{Lang, pick};
use crate::roles::{Field, File, LINES, Plugin, Value};
use crate::tokens::{c, tok, u};
use crate::ui_hero_drawer::{mini, switch};
use crate::ui_kit::{StepView, card_title, note};
use crate::ui_ws_switch::{bench_frame, dossier_frame_w, rail_context_head, rail_frame};
use fm27_tuner_core::newgen::PosCategory;
use fm27_tuner_core::newgen_names::{category_name, role_name};
use gpui::{AnyElement, Context, CursorStyle, Div, FontWeight, div, prelude::*, relative};

fn label(key: &str, lang: Lang) -> String {
    let text = match key {
        "BoxToBoxPlaymaker" => pick(
            lang,
            "全能組織者",
            "全能组织者",
            "Box-to-Box Playmaker",
            "박스 투 박스 플레이메이커",
            "ボックス・トゥ・ボックス司令塔",
        ),
        "WideCentralMidfielder" => {
            pick(lang, "拉邊中前衛", "拉边中前卫", "Wide Central Midfielder", "와이드 중앙 미드필더", "ワイドCM")
        }
        "Enabled" => pick(lang, "啟用", "启用", "Enabled", "사용", "有効"),
        "RunningSpeed" => pick(lang, "跑動速度", "跑动速度", "Running speed", "달리기 속도", "走る速度"),
        "KeepMoving" => pick(lang, "等待接球時移動", "等待接球时移动", "Move while waiting", "대기 중 움직임", "受ける前の動き"),
        "WingSupport" => pick(lang, "邊路支援", "边路支援", "Wing support", "측면 지원", "サイドのサポート"),
        "Spacing" => pick(lang, "隊友間距", "队友间距", "Spacing", "선수 간격", "選手間の距離"),
        "CalmPace" => pick(lang, "放慢跑位節奏", "放慢跑位节奏", "Ease off between runs", "평상시 속도 조절", "平常時のペース抑制"),
        "WalkingByPlayer" => pick(
            lang,
            "自由人依體能步行",
            "自由人依体能步行",
            "Free Role: work rate effect",
            "자유 역할: 활동량 반영",
            "自由役の運動量を反映",
        ),
        "ForwardRuns" => pick(lang, "向前跑動", "向前跑动", "Forward runs", "전진 움직임", "前方への走り込み"),
        "RealPlaces" => {
            pick(lang, "依進攻階段站位", "依进攻阶段站位", "Phase-based positioning", "단계별 위치 선정", "攻撃段階別の位置取り")
        }
        "TimedRuns" => pick(lang, "等待傳球時機", "等待传球时机", "Time runs for a pass", "침투 타이밍", "パスに合わせた動き"),
        "UpWithTheAttack" => pick(lang, "跟上進攻", "跟上进攻", "Join the attack", "공격 가담", "攻撃への参加"),
        "StrikersOwnRuns" => pick(
            lang,
            "門前沿用 FM 跑位",
            "门前沿用 FM 跑位",
            "FM striker runs near goal",
            "골 앞 FM 공격수 움직임",
            "ゴール前はFMのFWの動き",
        ),
        "Traits" => pick(lang, "球員習慣影響", "球员习惯影响", "Player trait influence", "선수 특성 영향", "選手特性の影響"),
        "LookForPlaymakers" => {
            pick(lang, "優先傳給組織者", "优先传给组织者", "Find playmakers", "플레이메이커 우선", "司令塔を探す")
        }
        "LookForFreeRole" => {
            pick(lang, "優先傳給自由人", "优先传给自由人", "Find the Free Role", "자유 역할 우선", "フリーロールを探す")
        }
        "LastThirdPatience" => {
            pick(lang, "進攻三區耐心", "进攻三区耐心", "Final-third patience", "공격 지역 인내심", "敵陣深くでの粘り")
        }
        "PassingStyles" => pick(lang, "依角色選擇傳球", "依角色选择传球", "Role-based passing", "역할별 패스", "役割別のパス"),
        "CalmGoalkeeper" => pick(
            lang,
            "出球門將短傳",
            "出球门将短传",
            "Ball-playing GK: short passes",
            "빌드업형 GK 짧은 패스",
            "組み立て型GKの短いパス",
        ),
        "OldMovement" => pick(lang, "舊版跑位", "旧版跑位", "Legacy movement", "이전 움직임", "旧式の動き"),
        "Strength" => pick(lang, "跑位強度", "跑位强度", "Positioning strength", "위치 조정 강도", "位置調整の強さ"),
        "PassLength" => pick(lang, "接球距離", "接球距离", "Receiving distance", "패스 수신 거리", "受ける距離"),
        "Freedom" => pick(lang, "自由度", "自由度", "Roaming freedom", "이동 자유도", "移動の自由度"),
        "Width" => pick(lang, "最大寬度", "最大宽度", "Max width from centre", "중앙에서 최대 폭", "中央からの最大幅"),
        "DropIntoOwnHalf" => {
            pick(lang, "回撤至己方半場", "回撤至己方半场", "Drop into own half", "자기 진영까지 후퇴", "自陣への下がり幅")
        }
        "SideBias" => pick(lang, "偏左 − / 偏右 +", "偏左 − / 偏右 +", "Left − / right +", "왼쪽 − / 오른쪽 +", "左 − / 右 +"),
        "LateRunsIntoBox" => {
            pick(lang, "後插上進禁區", "后插上进禁区", "Late runs into the box", "박스 안 늦은 침투", "遅れてエリアに進入")
        }
        "RunsInBehind" => pick(lang, "衝刺至防線身後", "冲刺至防线身后", "Runs in behind", "뒷공간 침투", "裏への飛び出し"),
        "PassPreference" => pick(
            lang,
            "優先傳給偽九號",
            "优先传给伪九号",
            "Passes to the False Nine",
            "펄스 나인 패스 선호",
            "ゼロトップへのパス優先",
        ),
        "LongestShot" => pick(lang, "吊射上限", "吊射上限", "Lob limit", "로빙 슛 한도", "ループ上限"),
        _ => return role_name(key, lang),
    };
    text.to_owned()
}

impl TunerApp {
    pub(crate) fn reload_roles(&mut self, discard: bool) {
        if let Some(game) = &self.fm27_info {
            self.ws.roles.load(&game.path, discard, self.lang);
        } else if discard {
            self.ws.roles = Default::default();
        }
    }

    pub(crate) fn roles_status(&self) -> ([Option<u32>; 2], &'static str) {
        let desk = &self.ws.roles;
        let dirty = desk.dirty(Plugin::Roles) || desk.dirty(Plugin::Shots);
        let status = if dirty {
            self.t("尚未儲存", "尚未保存", "Unsaved changes", "저장하지 않은 변경", "未保存の変更")
        } else {
            "Realistic Roles 2.0.2"
        };
        ([dirty.then_some(tok::BOOST), None], status)
    }

    fn save_roles(&mut self, plugin: Plugin, cx: &mut Context<Self>) {
        let Some(info) = &self.fm27_info else {
            let msg = self.t(
                "請先選擇 FM27 資料夾。",
                "请先选择 FM27 文件夹。",
                "Select an FM27 folder first.",
                "FM27 폴더를 먼저 선택하세요.",
                "先に FM27 フォルダーを選択してください。",
            );
            self.set_toast(ToastKind::Error, msg, None, cx);
            return;
        };
        match self.ws.roles.save(plugin, &info.path, self.lang) {
            Ok(path) => {
                let msg = self.t(
                    "設定已儲存，請重新啟動 FM27。",
                    "设置已保存，请重启 FM27。",
                    "Settings saved. Restart FM27.",
                    "설정을 저장했습니다. FM27을 재시작하세요.",
                    "設定を保存しました。FM27 を再起動してください。",
                );
                self.set_toast(ToastKind::Success, msg, Some(path), cx);
            }
            Err(e) => self.set_toast(ToastKind::Error, format!("{e:#}"), None, cx),
        }
        cx.notify();
    }

    fn roles_save_button(&self, plugin: Plugin, cx: &mut Context<Self>) -> Div {
        let desk = &self.ws.roles;
        let ready = desk.can_save(plugin);
        let text = match plugin {
            Plugin::Roles => self.t(
                "儲存角色與偽九號",
                "保存角色与伪九号",
                "Save roles & False Nine",
                "역할 및 펄스 나인 저장",
                "役割とゼロトップを保存",
            ),
            Plugin::Shots => self.t("儲存吊射設定", "保存吊射设置", "Save lob settings", "로빙 슛 설정 저장", "ループ設定を保存"),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(u(5.))
            .children(desk.errors[plugin as usize].as_ref().map(|e| {
                let preview = self.t("僅預覽", "仅预览", "Preview only", "미리보기 전용", "プレビューのみ");
                note(format!("{preview} · {e}"), tok::WARN)
            }))
            .child(
                div()
                    .id(("roles-save", plugin as usize))
                    .h(u(32.))
                    .rounded(u(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(u(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(ready, |d| {
                        d.bg(c(tok::PRIMARY))
                            .text_color(c(tok::PRIMARY_INK))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.bg(c(tok::PRIMARY_HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| this.save_roles(plugin, cx)))
                    })
                    .when(!ready, |d| d.bg(c(tok::FILL)).text_color(c(tok::MUTED)))
                    .child(text),
            )
    }

    fn role_control(&self, file: File, field: &Field, cx: &mut Context<Self>) -> AnyElement {
        let key = field.key;
        let id = format!("role-{}-{key}", file as usize);
        let (n, lo, hi, unit) = match field.value {
            Value::Flag(on) => {
                return switch(id.into(), on, true)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ws.roles.doc_mut(file).field_mut(key).value = Value::Flag(!on);
                        cx.notify();
                    }))
                    .into_any_element();
            }
            Value::Metres(n, lo, hi) => (n, lo, hi, " m"),
            Value::Percent(n, lo, hi) => (n, lo, hi, "%"),
        };
        let step = move |up| {
            move |this: &mut Self, _: &gpui::MouseDownEvent, _: &mut gpui::Window, cx: &mut Context<Self>| {
                this.ws.roles.doc_mut(file).field_mut(key).value.step(up);
                cx.notify();
            }
        };
        let view = StepView {
            id: id.into(),
            text: format!("{}{unit}", if n.fract() == 0. { n.to_string() } else { format!("{n:.2}") }),
            placeholder: false,
            editing: false,
            typable: false,
            selected: false,
            changed: field.dirty(),
            error: false,
            can_down: n > lo,
            can_up: n < hi,
        };
        div()
            .flex_none()
            .w(u(116.))
            .child(self.render_step_field(view, step(false), step(true), |_, _, _, _| {}, cx))
            .into_any_element()
    }

    fn role_setting(&self, file: File, field: &Field, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(u(8.))
            .min_h(u(32.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(u(12.))
                    .text_color(c(if field.dirty() { tok::BOOST_INK } else { tok::INK }))
                    .child(label(field.key, self.lang)),
            )
            .child(self.role_control(file, field, cx))
    }

    pub(crate) fn render_roles_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.roles;
        let main = desk.doc(File::Roles);
        let shots = desk.doc(File::Shots);
        let is_preset = main.is_default() && desk.doc(File::Nine).is_default();
        let intro = if !cfg!(all(windows, target_arch = "x86_64")) {
            self.t(
                "此平台僅供預覽",
                "此平台仅供预览",
                "Preview only on this platform",
                "이 플랫폼은 미리보기 전용입니다.",
                "この環境ではプレビューのみ",
            )
        } else if self.fm27_info.is_none() {
            self.t(
                "請先在部署中選擇 FM27。",
                "请先在部署中选择 FM27。",
                "Select your FM27 folder in Deploy first.",
                "먼저 배포에서 FM27 폴더를 선택하세요.",
                "先に配備で FM27 のフォルダーを選択してください。",
            )
        } else {
            self.t(
                "外掛另裝於 BepInEx/plugins。儲存後重新啟動 FM27。",
                "插件另装于 BepInEx/plugins。保存后重启 FM27。",
                "Install separately in BepInEx/plugins. Restart FM27 after saving.",
                "BepInEx/plugins에 별도 설치하세요. 저장 후 FM27을 재시작하세요.",
                "BepInEx/plugins に別途導入し、保存後に FM27 を再起動してください。",
            )
        };
        rail_frame()
            .text_color(c(tok::INK))
            .child(rail_context_head("Realistic Roles 2.0.2", "Ctrl+9 · FM 27.2.1 · Windows x64"))
            .child(
                div()
                    .id("roles-rail")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(u(12.))
                    .pb(u(12.))
                    .flex()
                    .flex_col()
                    .gap(u(9.))
                    .child(note(intro.into(), tok::MUTED))
                    .child(self.role_setting(File::Roles, main.field("Enabled"), cx))
                    .child(self.render_opt_row(
                        "roles-preset",
                        "Realistic Roles",
                        self.t(
                            "還原 40 個角色、跑位、習慣與傳球",
                            "还原 40 个角色、跑位、习惯与传球",
                            "Reset all 40 roles, movement, traits and passing",
                            "역할 40개, 움직임, 특성, 패스 초기화",
                            "40 の役割・動き・特性・パスを初期化",
                        ),
                        is_preset,
                        |this, _, _, cx| {
                            this.ws.roles.preset(Plugin::Roles);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(self.render_opt_row(
                        "roles-off",
                        self.t("FM 原版", "FM 原版", "Original FM", "기본 FM", "FM 標準"),
                        self.t(
                            "停用角色外掛，保留數值",
                            "停用角色插件，保留数值",
                            "Disable roles, keep your values",
                            "역할만 끄고 설정 유지",
                            "数値を残して役割をオフ",
                        ),
                        !main.enabled(),
                        |this, _, _, cx| {
                            this.ws.roles.doc_mut(File::Roles).field_mut("Enabled").value = Value::Flag(false);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(self.roles_save_button(Plugin::Roles, cx))
                    .child(
                        div()
                            .flex_none()
                            .mt(u(6.))
                            .pt(u(12.))
                            .border_t_1()
                            .border_color(c(tok::LINE))
                            .child(card_title("Realistic Long Shots".into(), Some("1.0.0".into()))),
                    )
                    .child(note(
                        self.t(
                            "選用。門將大幅出擊時仍可吊射。",
                            "可选。门将大幅出击时仍可吊射。",
                            "Optional. A keeper far off the line can still be lobbed.",
                            "선택 사항. 골키퍼가 멀리 나왔을 때는 예외입니다.",
                            "任意。GK が大きく前に出た場合は例外です。",
                        )
                        .into(),
                        tok::MUTED,
                    ))
                    .children(shots.fields.iter().map(|f| self.role_setting(File::Shots, f, cx)))
                    .child(
                        mini(
                            "lob-default".into(),
                            self.t(
                                "還原預設 · 35 m",
                                "恢复默认 · 35 m",
                                "Reset to default · 35 m",
                                "기본값 · 35 m",
                                "既定値 · 35 m",
                            ),
                            true,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ws.roles.preset(Plugin::Shots);
                            cx.notify();
                        })),
                    )
                    .child(self.roles_save_button(Plugin::Shots, cx)),
            )
            .child(
                div().flex_none().p(u(12.)).border_t_1().border_color(c(tok::LINE)).child(
                    mini(
                        "roles-reload".into(),
                        self.t(
                            "捨棄變更並重新載入",
                            "放弃更改并重新加载",
                            "Discard edits & reload",
                            "변경 취소 후 다시 로드",
                            "変更を破棄して再読み込み",
                        ),
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_roles(true);
                        cx.notify();
                    })),
                ),
            )
            .into_any_element()
    }

    fn role_row(&self, key: &'static str, cx: &mut Context<Self>) -> Div {
        let field = self.ws.roles.doc(File::Roles).field(key);
        let Value::Percent(n, ..) = field.value else { unreachable!() };
        div()
            .flex_none()
            .h(u(37.))
            .flex()
            .items_center()
            .gap(u(10.))
            .border_b_1()
            .border_color(c(tok::LINE))
            .child(div().flex_1().min_w_0().text_size(u(12.5)).child(label(key, self.lang)))
            .child(
                div()
                    .w(relative(0.15))
                    .h(u(5.))
                    .rounded(u(3.))
                    .bg(c(tok::TRACK))
                    .child(div().w(relative(n / 100.)).h_full().rounded(u(3.)).bg(c(tok::PRIMARY))),
            )
            .children([(0., "FM"), (50., "50%"), (100., "100%")].map(|(v, name)| {
                mini(format!("roles-{key}-{v}").into(), name, n != v).on_click(cx.listener(move |this, _, _, cx| {
                    this.ws.roles.doc_mut(File::Roles).field_mut(key).value = Value::Percent(v, 0., 100.);
                    cx.notify();
                }))
            }))
            .child(self.role_control(File::Roles, field, cx))
    }

    pub(crate) fn render_roles_bench(&self, cx: &mut Context<Self>) -> AnyElement {
        let desk = &self.ws.roles;
        let nine = desk.doc(File::Nine);
        let mut list = div().id("roles-list").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().pr(u(8.));
        for &(cat, keys) in LINES {
            list = list
                .child(
                    div()
                        .flex_none()
                        .pt(u(12.))
                        .pb(u(5.))
                        .text_color(c(tok::PRIMARY))
                        .child(card_title(category_name(cat, self.lang).into(), None)),
                )
                .children(keys.iter().map(|key| self.role_row(key, cx)));
            if cat == PosCategory::Striker {
                list = list.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(u(12.))
                        .py(u(8.))
                        .child(div().flex_1().text_size(u(12.5)).child(role_name("FalseNine", self.lang)))
                        .child(
                            mini(
                                "nine-details".into(),
                                self.t("詳細設定 →", "详细设置 →", "Settings →", "세부 설정 →", "詳細設定 →"),
                                true,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ws.roles.show_nine = true;
                                cx.notify();
                            })),
                        )
                        .child(self.role_control(File::Nine, nine.field("Enabled"), cx)),
                );
            }
        }
        bench_frame()
            .text_color(c(tok::INK))
            .child(card_title(
                self.t(
                    "控球時的 40 個角色",
                    "控球时的 40 个角色",
                    "40 in-possession roles",
                    "공 소유 시 역할 40개",
                    "ボール保持時の40の役割",
                )
                .into(),
                Some(
                    self.t(
                        "所有完整模擬賽事",
                        "所有完整模拟比赛",
                        "All full-detail matches",
                        "모든 상세 시뮬레이션 경기",
                        "フル詳細の全試合",
                    )
                    .into(),
                ),
            ))
            .child(note(
                self.t(
                    "FM = 0%。50% 取中間值，100% 套用完整角色調整。",
                    "FM = 0%。50% 取中间值，100% 应用完整角色调整。",
                    "FM = 0%. Choose 50% for a blend or 100% for the full role adjustment.",
                    "FM = 0%. 50%는 절반, 100%는 역할 변경 전체를 적용합니다.",
                    "FM = 0%。50% は中間、100% は役割の調整をすべて反映します。",
                )
                .into(),
                tok::MUTED,
            ))
            .when(!desk.doc(File::Roles).enabled(), |d| {
                d.child(note(
                    self.t(
                        "角色外掛已停用",
                        "角色插件已停用",
                        "Realistic Roles is switched off",
                        "Realistic Roles 꺼짐",
                        "Realistic Roles はオフです",
                    )
                    .into(),
                    tok::WARN,
                ))
            })
            .child(list)
            .into_any_element()
    }

    pub(crate) fn render_roles_dossier(&self, cx: &mut Context<Self>) -> AnyElement {
        let nine = self.ws.roles.show_nine;
        let file = if nine { File::Nine } else { File::Roles };
        let doc = self.ws.roles.doc(file);
        let mut list = div()
            .id(("role-controls", file as usize))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(u(4.))
            .pr(u(8.))
            .child(note(file.name().into(), tok::MUTED));
        if nine {
            list = list.child(note(
                self.t(
                    "單獨控制回撤、接球及後插上。停用後沿用 FM 的偽九號。",
                    "单独控制回撤、接球及后插上。停用后沿用 FM 的伪九号。",
                    "Adjust how deep he drops and when he runs. Switch off to use the FM role.",
                    "내려오기, 볼 받기, 늦은 침투를 조정합니다. 끄면 FM 기본 역할을 사용합니다.",
                    "下がり方、受け方、遅れての進入を調整します。オフで FM 標準に戻ります。",
                )
                .into(),
                tok::MUTED,
            ));
        }
        for group in doc.fields.chunk_by(|a, b| a.section == b.section) {
            let title = match group[0].section {
                "General" if nine => role_name("FalseNine", self.lang),
                "General" => self.t("跑位與習慣", "跑位与习惯", "Movement & traits", "움직임 및 특성", "動きと特性").into(),
                "Passing" => self.t("傳球選擇", "传球选择", "Passing decisions", "패스 선택", "パスの選択").into(),
                "Position" => self.t("站位", "站位", "Position", "위치", "位置取り").into(),
                "Roaming" => self.t("活動範圍", "活动范围", "Roaming", "활동 범위", "行動範囲").into(),
                "Runs" => self.t("前插", "前插", "Runs", "침투", "走り込み").into(),
                "TeamMates" => self.t("隊友", "队友", "Teammates", "동료", "味方").into(),
                _ => continue,
            };
            list = list
                .child(
                    div().flex_none().pt(u(10.)).pb(u(4.)).border_b_1().border_color(c(tok::LINE)).child(card_title(title, None)),
                )
                .children(group.iter().filter(|f| nine || f.key != "Enabled").map(|f| self.role_setting(file, f, cx)));
        }
        dossier_frame_w(356.)
            .p(u(12.))
            .gap(u(10.))
            .text_color(c(tok::INK))
            .child(self.render_seg_control(
                "roles-detail",
                &[self.t("全隊", "全队", "Team", "팀", "チーム").into(), role_name("FalseNine", self.lang).into()],
                usize::from(nine),
                30.,
                |this, i, _, cx| {
                    this.ws.roles.show_nine = i == 1;
                    cx.notify();
                },
                cx,
            ))
            .child(list)
            .into_any_element()
    }
}
