//! Human-readable, 5-language names for newgen templates: roles, zones, groups, height classes
//! and generated archetype names such as "Technical Winger – Speedster".

use crate::Lang;
use crate::newgen::{NEWGEN_ATTR_COUNT, NEWGEN_ATTR_FIRST, NewgenTemplate, PosCategory};

type L5 = [&'static str; 5];

fn pick(lang: Lang, t: L5) -> &'static str {
    match lang {
        Lang::ZhTw => t[0],
        Lang::ZhCn => t[1],
        Lang::En => t[2],
        Lang::Ko => t[3],
        Lang::Ja => t[4],
    }
}

/// `(role key, [zh-TW, zh-CN, en, ko, ja])` for every role of the vanilla table.
const ROLE_NAMES: &[(&str, L5)] = &[
    ("Goalkeeper", ["門將", "门将", "Goalkeeper", "골키퍼", "ゴールキーパー"]),
    ("BallPlayingGoalkeeper", ["出球門將", "出球门将", "Ball-Playing Goalkeeper", "빌드업형 골키퍼", "ボールプレーイングGK"]),
    ("NoNonsenseGoalkeeper", ["傳統門將", "传统门将", "No-Nonsense Goalkeeper", "투박한 골키퍼", "堅実なGK"]),
    ("FullBack", ["邊後衛", "边后卫", "Full-Back", "풀백", "サイドバック"]),
    ("InsideFullBack", ["內收邊後衛", "内收边后卫", "Inside Full-Back", "인사이드 풀백", "インサイドSB"]),
    ("WingBack", ["翼衛", "翼卫", "Wing-Back", "윙백", "ウイングバック"]),
    ("InsideWingBack", ["內收翼衛", "内收翼卫", "Inside Wing-Back", "인사이드 윙백", "インサイドWB"]),
    ("PlaymakingWingBack", ["組織型翼衛", "组织型翼卫", "Playmaking Wing-Back", "플레이메이킹 윙백", "組み立て型WB"]),
    ("AdvancedWingBack", ["進攻型翼衛", "进攻型翼卫", "Advanced Wing-Back", "공격형 윙백", "攻撃的WB"]),
    ("CentreBack", ["中後衛", "中后卫", "Centre-Back", "센터백", "センターバック"]),
    ("NoNonsenseCentreBack", ["硬朗中衛", "硬朗中卫", "No-Nonsense Centre-Back", "투박한 센터백", "堅実なCB"]),
    ("BallPlayingCentreBack", ["出球中衛", "出球中卫", "Ball-Playing Centre-Back", "빌드업형 센터백", "ボールプレーイングCB"]),
    ("OverlappingCentreBack", ["套邊中衛", "套边中卫", "Overlapping Centre-Back", "오버래핑 센터백", "オーバーラップCB"]),
    ("AdvancedCentreBack", ["前插中衛", "前插中卫", "Advanced Centre-Back", "전진형 센터백", "前進型CB"]),
    ("WideCentreBack", ["邊路中衛", "边路中卫", "Wide Centre-Back", "와이드 센터백", "ワイドCB"]),
    ("DefensiveMidfielder", ["防守型中場", "防守型中场", "Defensive Midfielder", "수비형 미드필더", "守備的MF"]),
    ("DeepLyingPlaymaker", ["後腰組織者", "后腰组织者", "Deep-Lying Playmaker", "후방 플레이메이커", "ディープライイング・プレーメーカー"]),
    ("BoxToBoxMidfielder", ["全能中場", "全能中场", "Box-to-Box Midfielder", "박스 투 박스 미드필더", "ボックス・トゥ・ボックスMF"]),
    ("HalfBack", ["拖後中場", "拖后中场", "Half-Back", "하프백", "ハーフバック"]),
    ("CentralMidfielder", ["中前衛", "中前卫", "Central Midfielder", "중앙 미드필더", "セントラルMF"]),
    ("MidfieldPlaymaker", ["中場組織者", "中场组织者", "Midfield Playmaker", "미드필드 플레이메이커", "中盤のプレーメーカー"]),
    ("ChannelMidfielder", ["肋部中場", "肋部中场", "Channel Midfielder", "채널 미드필더", "チャンネルMF"]),
    ("AdvancedPlaymaker", ["前場組織核心", "前场组织核心", "Advanced Playmaker", "공격형 플레이메이커", "アドバンスド・プレーメーカー"]),
    ("AttackingMidfielder", ["攻擊型中場", "攻击型中场", "Attacking Midfielder", "공격형 미드필더", "攻撃的MF"]),
    ("SecondStriker", ["影子前鋒", "影子前锋", "Second Striker", "세컨드 스트라이커", "セカンドストライカー"]),
    ("FreeRole", ["自由人", "自由人", "Free Role", "자유 역할", "フリーロール"]),
    ("WideMidfielder", ["邊前衛", "边前卫", "Wide Midfielder", "와이드 미드필더", "ワイドMF"]),
    ("Winger", ["邊鋒", "边锋", "Winger", "윙어", "ウインガー"]),
    ("InsideWinger", ["內切邊鋒", "内切边锋", "Inside Winger", "인사이드 윙어", "インサイドウインガー"]),
    ("PlaymakingWinger", ["組織型邊鋒", "组织型边锋", "Playmaking Winger", "플레이메이킹 윙어", "組み立て型ウインガー"]),
    ("InsideForward", ["內切前鋒", "内切前锋", "Inside Forward", "인사이드 포워드", "インサイドフォワード"]),
    ("WideForward", ["邊路前鋒", "边路前锋", "Wide Forward", "와이드 포워드", "ワイドフォワード"]),
    ("CentreForward", ["中鋒", "中锋", "Centre Forward", "센터 포워드", "センターフォワード"]),
    ("ChannelForward", ["肋部前鋒", "肋部前锋", "Channel Forward", "채널 포워드", "チャンネルフォワード"]),
    ("TargetForward", ["支點前鋒", "支点前锋", "Target Forward", "타깃 포워드", "ターゲットフォワード"]),
    ("Poacher", ["禁區殺手", "禁区杀手", "Poacher", "포처", "ポーチャー"]),
    ("DeepLyingForward", ["回撤前鋒", "回撤前锋", "Deep-Lying Forward", "처진 포워드", "下がり目のFW"]),
    ("FalseNine", ["偽九號", "伪九号", "False Nine", "펄스 나인", "ゼロトップ"]),
];

/// Every known role key, in catalog order.
pub fn known_roles() -> impl Iterator<Item = &'static str> {
    ROLE_NAMES.iter().map(|(k, _)| *k)
}

/// Localized role name; unknown keys are split on capitals (`MyRole` -> `My Role`).
pub fn role_name(role: &str, lang: Lang) -> String {
    if let Some((_, t)) = ROLE_NAMES.iter().find(|(k, _)| *k == role) {
        return pick(lang, *t).to_owned();
    }
    let mut out = String::new();
    for (i, ch) in role.chars().enumerate() {
        if i > 0 && ch.is_uppercase() {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Localized name of a position category ("Attacking wings", ...).
pub fn category_name(cat: PosCategory, lang: Lang) -> &'static str {
    use PosCategory::*;
    pick(lang, match cat {
        Gk => ["門將", "门将", "Goalkeepers", "골키퍼", "ゴールキーパー"],
        FullBack => ["邊後衛", "边后卫", "Full-backs", "풀백", "サイドバック"],
        CentreBack => ["中後衛", "中后卫", "Centre-backs", "센터백", "センターバック"],
        DefMid => ["防守型中場", "防守型中场", "Defensive midfield", "수비형 미드필더", "守備的MF"],
        CentralMid => ["中場", "中场", "Central midfield", "중앙 미드필더", "セントラルMF"],
        WideMid => ["邊前衛", "边前卫", "Wide midfield", "측면 미드필더", "サイドMF"],
        AttMid => ["攻擊型中場", "攻击型中场", "Attacking midfield", "공격형 미드필더", "攻撃的MF"],
        Wing => ["邊鋒", "边锋", "Attacking wings", "윙어", "ウイング"],
        Striker => ["前鋒", "前锋", "Strikers", "스트라이커", "フォワード"],
        WingBack => ["翼衛", "翼卫", "Wing-backs", "윙백", "ウイングバック"],
        Dl => ["左後衛", "左后卫", "Left-back", "왼쪽 풀백", "左サイドバック"],
        Dr => ["右後衛", "右后卫", "Right-back", "오른쪽 풀백", "右サイドバック"],
        Aml => ["左邊鋒", "左边锋", "Left winger", "왼쪽 윙어", "左ウイング"],
        Amr => ["右邊鋒", "右边锋", "Right winger", "오른쪽 윙어", "右ウイング"],
        Wbl => ["左翼衛", "左翼卫", "Left wing-back", "왼쪽 윙백", "左ウイングバック"],
        Wbr => ["右翼衛", "右翼卫", "Right wing-back", "오른쪽 윙백", "右ウイングバック"],
        Ml => ["左邊前衛", "左边前卫", "Left midfield", "왼쪽 미드필더", "左サイドMF"],
        Mr => ["右邊前衛", "右边前卫", "Right midfield", "오른쪽 미드필더", "右サイドMF"],
    })
}

/// Localized zone name (nation or internal continent).
pub fn region_name(region: i32, lang: Lang) -> String {
    let named: Option<L5> = match region {
        765 => Some(["英格蘭", "英格兰", "England", "잉글랜드", "イングランド"]),
        769 => Some(["法國", "法国", "France", "프랑스", "フランス"]),
        771 => Some(["德國", "德国", "Germany", "독일", "ドイツ"]),
        776 => Some(["義大利", "意大利", "Italy", "이탈리아", "イタリア"]),
        796 => Some(["西班牙", "西班牙", "Spain", "스페인", "スペイン"]),
        133 => Some(["沙烏地阿拉伯", "沙特阿拉伯", "Saudi Arabia", "사우디아라비아", "サウジアラビア"]),
        -1 => Some(["非洲", "非洲", "Africa", "아프리카", "アフリカ"]),
        -2 => Some(["亞洲", "亚洲", "Asia", "아시아", "アジア"]),
        -3 => Some(["歐洲", "欧洲", "Europe", "유럽", "ヨーロッパ"]),
        -4 => Some(["北美洲", "北美洲", "North America", "북아메리카", "北アメリカ"]),
        -5 => Some(["大洋洲", "大洋洲", "Oceania", "오세아니아", "オセアニア"]),
        -6 => Some(["南美洲", "南美洲", "South America", "남아메리카", "南アメリカ"]),
        _ => None,
    };
    if let Some(t) = named {
        return pick(lang, t).to_owned();
    }
    match lang {
        Lang::ZhTw => format!("國家 #{region}"),
        Lang::ZhCn => format!("国家 #{region}"),
        Lang::En => format!("Nation #{region}"),
        Lang::Ko => format!("국가 #{region}"),
        Lang::Ja => format!("国 #{region}"),
    }
}

/// Localized height-class label with the default men's thresholds.
pub fn size_class_name(size: u8, short_max: i32, medium_max: i32, lang: Lang) -> String {
    match size {
        0 => format!("≤ {short_max} cm"),
        1 => format!("{}–{medium_max} cm", short_max + 1),
        2 => format!("≥ {} cm", medium_max + 1),
        _ => match lang {
            Lang::ZhTw | Lang::ZhCn => format!("身高級別 {size}"),
            Lang::En => format!("Height class {size}"),
            Lang::Ko => format!("키 등급 {size}"),
            Lang::Ja => format!("身長区分 {size}"),
        },
    }
}

fn group_texts(group: u8) -> Option<(L5, L5)> {
    Some(match group {
        1 => (["均衡", "均衡", "Balanced", "균형", "バランス"], ["均衡型", "均衡型", "Balanced", "밸런스형", "バランス型"]),
        3 => (["身體", "身体", "Physical", "피지컬", "フィジカル"], ["運動型", "运动型", "Athletic", "피지컬형", "フィジカル型"]),
        4 => (["進攻", "进攻", "Attacking", "공격", "攻撃"], ["進攻型", "进攻型", "Attacking", "공격형", "攻撃型"]),
        5 => (["防守", "防守", "Defending", "수비", "守備"], ["防守型", "防守型", "Defensive", "수비형", "守備型"]),
        6 => (["無球跑動與視野", "无球跑动与视野", "Movement & vision", "움직임·시야", "オフザボール・視野"], ["意識型", "意识型", "Intelligent", "지능형", "インテリジェンス型"]),
        7 => (["技術", "技术", "Technique", "테크닉", "テクニック"], ["技術型", "技术型", "Technical", "테크니컬형", "テクニック型"]),
        8 => (["傳球", "传球", "Passing", "패스", "パス"], ["傳球型", "传球型", "Passing", "패스형", "パス型"]),
        9 => (["定位球", "定位球", "Set pieces", "세트피스", "セットプレー"], ["定位球型", "定位球型", "Set-piece", "세트피스형", "セットプレー型"]),
        _ => return None,
    })
}

/// Localized name of a dominant attribute group (youth-recruitment filter).
pub fn group_name(group: u8, lang: Lang) -> String {
    group_texts(group).map_or_else(|| format!("#{group}"), |(n, _)| pick(lang, n).to_owned())
}

/// Profile family used to give each template a recognisable nickname.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    Speed,
    Aerial,
    Power,
    Dribbler,
    Finisher,
    Creator,
    SetPiece,
    Crosser,
    Technician,
    BallWinner,
    Reader,
    Engine,
    Leader,
    Composure,
    Runner,
    ShotStopper,
    Sweeper,
    Distributor,
}

impl Signature {
    pub const ALL: [Self; 18] = [
        Self::Speed, Self::Aerial, Self::Power, Self::Dribbler, Self::Finisher, Self::Creator,
        Self::SetPiece, Self::Crosser, Self::Technician, Self::BallWinner, Self::Reader, Self::Engine,
        Self::Leader, Self::Composure, Self::Runner, Self::ShotStopper, Self::Sweeper, Self::Distributor,
    ];

    /// Attribute ids defining the family.
    pub fn attrs(self) -> &'static [i32] {
        match self {
            Self::Speed => &[49, 53],
            Self::Aerial => &[18, 54],
            Self::Power => &[51, 58],
            Self::Dribbler => &[16, 41, 61],
            Self::Finisher => &[17, 19],
            Self::Creator => &[22, 25],
            Self::SetPiece => &[42, 50, 23],
            Self::Crosser => &[15],
            Self::Technician => &[37, 38],
            Self::BallWinner => &[24, 20, 60],
            Self::Reader => &[32, 35, 33],
            Self::Engine => &[52, 44, 43],
            Self::Leader => &[55, 29, 66],
            Self::Composure => &[67, 68, 59],
            Self::Runner => &[21],
            Self::ShotStopper => &[26, 36, 34],
            Self::Sweeper => &[47, 28, 27],
            Self::Distributor => &[30, 31],
        }
    }

    pub fn name(self, lang: Lang) -> &'static str {
        pick(lang, match self {
            Self::Speed => ["飛毛腿", "飞毛腿", "Speedster", "스피드스터", "快足"],
            Self::Aerial => ["制空強者", "制空强者", "Aerial Threat", "공중전 강자", "空中戦の名手"],
            Self::Power => ["力量型", "力量型", "Powerhouse", "파워하우스", "パワー自慢"],
            Self::Dribbler => ["盤帶高手", "盘带高手", "Dribbler", "드리블러", "ドリブラー"],
            Self::Finisher => ["終結者", "终结者", "Finisher", "피니셔", "フィニッシャー"],
            Self::Creator => ["創造者", "创造者", "Creator", "찬스 메이커", "チャンスメーカー"],
            Self::SetPiece => ["定位球專家", "定位球专家", "Dead-Ball Specialist", "세트피스 전문가", "プレースキッカー"],
            Self::Crosser => ["傳中手", "传中手", "Crosser", "크로서", "クロッサー"],
            Self::Technician => ["技術大師", "技术大师", "Technician", "테크니션", "テクニシャン"],
            Self::BallWinner => ["搶球者", "抢球者", "Ball-Winner", "볼 위너", "ボール奪取役"],
            Self::Reader => ["閱讀比賽", "阅读比赛", "Reader of the Game", "전술 지능", "読みの鋭さ"],
            Self::Engine => ["發動機", "发动机", "Engine", "엔진", "ハードワーカー"],
            Self::Leader => ["領袖", "领袖", "Leader", "리더", "リーダー"],
            Self::Composure => ["冷靜大腦", "冷静大脑", "Cool Head", "침착함", "冷静沈着"],
            Self::Runner => ["無球跑位", "无球跑位", "Runner", "침투 전문", "裏抜け職人"],
            Self::ShotStopper => ["撲救專家", "扑救专家", "Shot-Stopper", "선방 전문", "ショットストッパー"],
            Self::Sweeper => ["清道夫", "清道夫", "Sweeper", "스위퍼", "スイーパー"],
            Self::Distributor => ["出球手", "出球手", "Distributor", "배급 전문", "キック精度"],
        })
    }
}

fn role_means(templates: &[NewgenTemplate], role: &str) -> [f32; NEWGEN_ATTR_COUNT] {
    let mut sum = [0f32; NEWGEN_ATTR_COUNT];
    let mut n = 0f32;
    for t in templates.iter().filter(|t| t.role == role) {
        for (s, m) in sum.iter_mut().zip(t.mults) {
            *s += m;
        }
        n += 1.0;
    }
    if n > 0.0 {
        for s in &mut sum {
            *s /= n;
        }
    }
    sum
}

/// Strongest profile family of `t` relative to the other templates of the same role.
pub fn signature_of(t: &NewgenTemplate, role_mean: &[f32; NEWGEN_ATTR_COUNT]) -> Signature {
    let score = |sig: Signature| -> f32 {
        let mut acc = 0f32;
        let mut n = 0f32;
        for &id in sig.attrs() {
            let i = (id - NEWGEN_ATTR_FIRST) as usize;
            if role_mean[i] < 0.6 {
                continue;
            }
            acc += t.mults[i] / role_mean[i] + 0.05 * t.mults[i];
            n += 1.0;
        }
        if n == 0.0 { f32::MIN } else { acc / n }
    };
    Signature::ALL.into_iter().max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(Signature::Technician)
}

fn compose(adj: Option<&str>, role: &str, sig: &str, lang: Lang) -> String {
    match (lang, adj) {
        (Lang::En | Lang::Ko, Some(a)) => format!("{a} {role} – {sig}"),
        (Lang::En | Lang::Ko, None) => format!("{role} – {sig}"),
        (_, Some(a)) => format!("{a}{role}・{sig}"),
        (_, None) => format!("{role}・{sig}"),
    }
}

/// Generated archetype name of every template (parallel to `templates`).
///
/// Templates sharing role, zone and height class get distinct names (`II`, `III`, ...).
pub fn archetype_names(templates: &[NewgenTemplate], lang: Lang) -> Vec<String> {
    let mut means: Vec<(&str, [f32; NEWGEN_ATTR_COUNT])> = Vec::new();
    let mut names: Vec<String> = Vec::with_capacity(templates.len());
    for t in templates {
        let mean = match means.iter().find(|(r, _)| *r == t.role) {
            Some((_, m)) => *m,
            None => {
                let m = role_means(templates, &t.role);
                means.push((&t.role, m));
                m
            }
        };
        let adj = group_texts(t.dominant_group).map(|(_, a)| pick(lang, a));
        names.push(compose(adj, &role_name(&t.role, lang), signature_of(t, &mean).name(lang), lang));
    }
    for i in 0..templates.len() {
        let dup_rank = (0..i)
            .filter(|&j| {
                names[j] == names[i]
                    && (templates[j].category == templates[i].category
                        || templates[j].category.native() != templates[i].category.native())
                    && templates[j].region == templates[i].region
                    && templates[j].size_class == templates[i].size_class
            })
            .count();
        if dup_rank > 0 {
            const ROMAN: [&str; 6] = ["II", "III", "IV", "V", "VI", "VII"];
            let suffix = ROMAN.get(dup_rank - 1).map_or_else(|| (dup_rank + 1).to_string(), |s| (*s).to_owned());
            names[i] = format!("{} {suffix}", names[i]);
        }
    }
    names
}

/// Display name: custom name when set, otherwise the generated archetype.
pub fn display_name(t: &NewgenTemplate, archetype: &str) -> String {
    t.custom_name.clone().unwrap_or_else(|| archetype.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::test_support::assert_localized;
    use crate::newgen::vanilla_templates;

    #[test]
    fn every_vanilla_role_and_zone_has_a_readable_localized_name() {
        let t = vanilla_templates();
        for tpl in &t {
            assert!(ROLE_NAMES.iter().any(|(k, _)| *k == tpl.role), "missing role {}", tpl.role);
        }
        for (key, _) in ROLE_NAMES {
            assert_localized(key, |l| role_name(key, l));
        }
        for g in crate::newgen::DOMINANT_GROUPS {
            assert_localized("group", |l| group_name(g, l));
        }
        for cat in PosCategory::ALL.into_iter().chain(PosCategory::POSITIONS.map(|(pos, _)| pos)) {
            assert_localized("category", |l| category_name(cat, l).to_owned());
        }
        for sig in Signature::ALL {
            assert_localized("signature", |l| sig.name(l).to_owned());
        }
        assert_eq!(region_name(765, Lang::En), "England");
        for (id, name) in [(-1, "Africa"), (-2, "Asia"), (-3, "Europe"), (-4, "North America"), (-5, "Oceania"), (-6, "South America")] {
            assert_eq!(region_name(id, Lang::En), name);
            assert_localized(name, |l| region_name(id, l));
        }
        assert_eq!(role_name("MyCustomRole", Lang::En), "My Custom Role");
    }

    #[test]
    fn archetype_names_are_readable_and_unique_within_a_pool() {
        let t = vanilla_templates();
        let names = archetype_names(&t, Lang::En);
        let england_wing: Vec<&str> = t.iter().zip(&names)
            .filter(|(x, _)| x.region == 765 && x.size_class == 1 && x.category == PosCategory::Wing)
            .map(|(_, n)| n.as_str())
            .collect();
        assert!(england_wing.iter().any(|n| n.starts_with("Technical Winger – ")), "{england_wing:?}");
        assert!(england_wing.iter().any(|n| n.starts_with("Athletic Winger – ")), "{england_wing:?}");
        for (i, a) in t.iter().enumerate() {
            for (j, b) in t.iter().enumerate().skip(i + 1) {
                if a.region == b.region && a.size_class == b.size_class {
                    assert_ne!(names[i], names[j], "duplicate name in pool for #{} and #{}", a.id, b.id);
                }
            }
        }
        for lang in Lang::ALL {
            assert!(archetype_names(&t, lang).iter().all(|n| !n.trim().is_empty()));
        }
    }
}
