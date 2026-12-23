//! A small Chinese scene vocabulary. Byte spans keep "the chair on the left"
//! distinct from "move the chair left", even when nouns have several aliases.
use crate::{Issue, Kind, MAX_PROMPT, Result, Side};

pub fn any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}
pub fn first<'a>(s: &str, words: &'a [&str]) -> Option<(usize, &'a str)> {
    words
        .iter()
        .filter_map(|&w| s.find(w).map(|i| (i, w)))
        .min_by_key(|(i, _)| *i)
}

pub fn normalize(input: &str) -> Result<String> {
    if input.trim().is_empty() || input.chars().count() > MAX_PROMPT {
        return Err(Issue::new(
            "INVALID_PROMPT",
            "prompt",
            format!("请提供 1–{MAX_PROMPT} 个字符的场景描述"),
        ));
    }
    let mut s = String::new();
    let mut in_id = false;
    let input = input
        .replace('：', ":")
        .replace("9:16", "9比16")
        .replace("16:9", "16比9")
        .replace("1:1", "1比1");
    for ch in input.chars() {
        if in_id && (ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_')) {
            s.push(ch);
            continue;
        }
        in_id = ch == '#';
        match ch {
            '，' | '。' | ',' | ';' | '；' | '!' | '！' | '?' | '？' | '、' | '\n' | '：' | ':' => {
                s.push('，')
            }
            '０'..='９' => s.push((b'0' + (ch as u32 - '０' as u32) as u8) as char),
            '．' => s.push('.'),
            '％' => s.push('%'),
            '“' | '”' | '「' | '」' | '‘' | '’' | '\"' | '\'' => {}
            _ if ch.is_whitespace() => {}
            _ if ch.is_control() => {
                return Err(Issue::new("INVALID_PROMPT", "prompt", "描述中包含控制字符"));
            }
            _ => s.push(ch.to_ascii_lowercase()),
        }
    }
    for (a, b) in [
        ("公尺", "米"),
        ("公分", "厘米"),
        ("cm", "厘米"),
        ("mm", "毫米"),
        ("米/秒", "米每秒"),
        ("左手边", "左手侧"),
        ("右手边", "右手侧"),
        ("左边", "左侧"),
        ("右边", "右侧"),
        ("左面", "左侧"),
        ("右面", "右侧"),
        ("前边", "前方"),
        ("后边", "后方"),
        ("前面", "前方"),
        ("后面", "后方"),
        ("门口的左", "门的左"),
        ("门口的右", "门的右"),
        ("门口左", "门左"),
        ("门口右", "门右"),
        ("面朝", "面向"),
        ("脸朝", "面向"),
        ("看着", "看向"),
        ("指向", "面向"),
        ("朝向", "面向"),
        ("面对着", "面向"),
        ("正对着", "面向"),
        ("正对", "面向"),
        ("望向", "看向"),
        ("注视着", "看向"),
        ("扭头看", "看向"),
        ("看往", "看向"),
        ("对着", "面向"),
        ("摄影机", "相机"),
        ("摄像机", "相机"),
        ("摄像头", "相机"),
        ("机位", "相机"),
        ("从左侧走到右侧", "从左往右走"),
        ("从右侧走到左侧", "从右往左走"),
        ("从左走到右", "从左往右走"),
        ("从右走到左", "从右往左走"),
        ("从左侧向右侧", "从左往右"),
        ("从右侧向左侧", "从右往左"),
        ("从左侧往右侧", "从左往右"),
        ("从右侧往左侧", "从右往左"),
        ("由左向右走", "从左往右走"),
        ("盆花", "盆绿植"),
        ("由左至右", "从左往右"),
        ("从左向右", "从左往右"),
        ("从左到右", "从左往右"),
        ("由左向右", "从左往右"),
        ("由右至左", "从右往左"),
        ("从右向左", "从右往左"),
        ("从右到左", "从右往左"),
        ("由右向左", "从右往左"),
        ("由右到左", "从右往左"),
        ("由左到右", "从左往右"),
        ("往前走", "向前走"),
        ("往后走", "向后走"),
        ("前进", "向前走"),
        ("后退", "向后走"),
        ("來", "来"),
        ("門", "门"),
        ("擺", "摆"),
        ("臺", "台"),
        ("車", "车"),
        ("個", "个"),
        ("邊", "侧"),
        ("兩", "两"),
    ] {
        s = s.replace(a, b);
    }
    if let Some((_, verb)) = first(
        &s,
        &[
            "坐下",
            "坐在",
            "坐上",
            "坐到",
            "坐着",
            "坐上去",
            "坐椅",
            "坐姿",
            "躺下",
            "躺在",
            "握手",
            "握住",
            "拿起",
            "拿着",
            "端起",
            "跳舞",
            "跳跃",
            "奔跑",
            "跑步",
            "跑过",
            "跑向",
            "跑出",
            "跑到",
            "骑车",
            "骑着",
            "打开门",
            "开门",
            "推门",
            "关门",
            "拥抱",
            "挥手",
            "喝酒",
            "喝水",
            "上楼",
            "爬楼",
            "踢球",
            "飞行",
            "说话",
            "转圈",
            "跑起来",
            "摔倒",
            "下蹲",
            "换镜",
            "切镜",
            "两个镜头",
            "多机位",
        ],
    ) {
        return Err(Issue::new(
            "UNSUPPORTED_ACTION",
            "prompt",
            format!("当前无法实现「{verb}」，可用站立、行走、转身、让车过街或运镜"),
        ));
    }
    if let Some((_, asset)) = first(
        &s,
        &[
            "飞船",
            "机器人",
            "飞机",
            "直升机",
            "自行车",
            "摩托车",
            "公交车",
            "卡车",
            "火车",
            "轮船",
            "宠物",
            "狗",
            "猫",
            "电视机",
            "电脑",
            "书架",
            "钢琴",
            "窗户",
            "楼梯",
            "喷泉",
            "花瓶",
            "咖啡杯",
        ],
    ) {
        return Err(Issue::new(
            "UNSUPPORTED_ASSET",
            "prompt",
            format!("当前没有「{asset}」的白模，请查询 capabilities 选择可用资产"),
        ));
    }
    Ok(s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Noun<'a> {
    Asset(Kind),
    Anchor(&'static str),
    Id(&'a str),
    It,
}

#[derive(Clone, Copy, Debug)]
pub struct Mention<'a> {
    pub noun: Noun<'a>,
    pub start: usize,
    pub end: usize,
}

const WORDS: &[(Kind, &[&str])] = &[
    (
        Kind::Actor,
        &[
            "男演员",
            "女演员",
            "男主角",
            "女主角",
            "男生",
            "女生",
            "行人",
            "人物",
            "人偶",
            "男人",
            "女人",
            "男子",
            "女子",
            "男士",
            "女士",
            "角色",
            "演员",
            "主角",
            "模特",
            "小人",
            "人",
        ],
    ),
    (
        Kind::Chair,
        &["靠背椅", "餐椅", "木椅", "座椅", "椅子", "椅"],
    ),
    (Kind::Stool, &["高脚凳", "矮凳", "凳子", "板凳", "凳"]),
    (
        Kind::Table,
        &[
            "餐桌", "茶几", "长桌", "书桌", "方桌", "木桌", "桌面", "桌子", "桌",
        ],
    ),
    (Kind::Bench, &["长椅", "长凳", "排椅"]),
    (
        Kind::Box,
        &[
            "立方体",
            "正方体",
            "方块",
            "盒子",
            "木箱",
            "纸箱",
            "箱子",
            "箱",
            "盒",
        ],
    ),
    (Kind::Lamp, &["落地灯", "台灯", "桌灯", "灯具", "灯"]),
    (
        Kind::Plant,
        &["绿植", "盆栽", "盆景", "花盆", "植物", "花草", "花"],
    ),
    (Kind::Sofa, &["长沙发", "双人沙发", "沙发"]),
    (
        Kind::Cabinet,
        &[
            "书柜",
            "床头柜",
            "柜子",
            "储物柜",
            "橱柜",
            "衣柜",
            "矮柜",
            "柜",
        ],
    ),
    (Kind::Bed, &["单人床", "双人床", "床铺", "床"]),
    (
        Kind::Car,
        &["汽车", "轿车", "小车", "小汽车", "车辆", "车子", "车"],
    ),
];

pub fn nouns(text: &str) -> Vec<Mention<'_>> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let s = &text[i..];
        let skip = [
            "人行道",
            "人行横道",
            "车道",
            "人字形",
            "人视角",
            "灯光",
            "车速",
            "门框高度",
            "人眼高度",
        ]
        .iter()
        .find(|w| s.starts_with(**w));
        if let Some(skip) = skip {
            i += skip.len();
            continue;
        }
        let mut best = None;
        for (kind, words) in WORDS {
            for &word in *words {
                if s.starts_with(word) && best.is_none_or(|(n, _)| word.len() > n) {
                    best = Some((word.len(), Noun::Asset(*kind)));
                }
            }
        }
        for (word, anchor) in [
            ("门口", "door"),
            ("门洞", "door"),
            ("门框", "door"),
            ("门", "door"),
            ("入口", "door"),
            ("出口", "door"),
            ("房间中央", "center"),
            ("房间中心", "center"),
            ("画面中心", "center"),
            ("画面中央", "center"),
        ] {
            if s.starts_with(word) {
                best = Some((word.len(), Noun::Anchor(anchor)));
                break;
            }
        }
        if s.starts_with('它') {
            best = Some((3, Noun::It));
        } else if s.starts_with(['他', '她']) && !text[..i].ends_with('其') {
            best = Some((3, Noun::Asset(Kind::Actor)));
        }
        if let Some(id) = s.strip_prefix('#') {
            let len = id
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
                .count();
            if len > 0 {
                best = Some((len + 1, Noun::Id(&id[..len])));
            }
        }
        if let Some((len, noun)) = best {
            found.push(Mention {
                noun,
                start: i,
                end: i + len,
            });
            i += len;
        } else {
            i += s.chars().next().unwrap().len_utf8();
        }
    }
    found
}

pub fn side(text: &str) -> Option<Side> {
    for (words, dir) in [
        (
            &[
                "左侧", "左方", "左手", "门左", "靠左", "偏左", "向左", "往左", "左移", "的左",
                "桌左", "左面",
            ][..],
            Side::Left,
        ),
        (
            &[
                "右侧", "右方", "右手", "门右", "靠右", "偏右", "向右", "往右", "右移", "的右",
                "桌右",
            ],
            Side::Right,
        ),
        (
            &[
                "前方", "门前", "正前", "前侧", "向前", "往前", "前移", "桌前", "的前",
            ],
            Side::Front,
        ),
        (
            &[
                "后方", "门后", "正后", "后侧", "向后", "往后", "后移", "桌后", "的后",
            ],
            Side::Behind,
        ),
        (
            &[
                "上面",
                "上方",
                "顶上",
                "顶部",
                "桌上",
                "柜上",
                "箱上",
                "子上",
                "桌面上",
                "柜顶",
                "箱顶",
            ],
            Side::On,
        ),
        (&["中间", "居中", "中心", "中央", "正中"], Side::Center),
    ] {
        if any(text, words) {
            return Some(dir);
        }
    }
    match text.chars().last()? {
        '左' => Some(Side::Left),
        '右' => Some(Side::Right),
        '前' => Some(Side::Front),
        '后' => Some(Side::Behind),
        '上' => Some(Side::On),
        _ => None,
    }
}

fn digit(c: char) -> Option<u32> {
    if let Some(n) = c.to_digit(10) {
        return Some(n);
    }
    Some(match c {
        '零' | '〇' => 0,
        '一' => 1,
        '二' | '两' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '七' => 7,
        '八' => 8,
        '九' => 9,
        _ => return None,
    })
}
fn numeric(c: char) -> bool {
    digit(c).is_some() || matches!(c, '十' | '百' | '千' | '点' | '.' | '半' | '-')
}
pub fn number(s: &str) -> Option<f64> {
    if s == "半" {
        return Some(0.5);
    }
    if let Ok(n) = s.parse::<f64>() {
        return Some(n);
    }
    let sign = if s.starts_with('-') { -1. } else { 1. };
    let s = s.trim_start_matches('-');
    if s.is_empty() {
        return None;
    }
    let mut sum = 0.;
    let mut current = 0.;
    let mut scale = 0.;
    for c in s.chars() {
        if matches!(c, '点' | '.') {
            if scale > 0. {
                return None;
            }
            scale = 0.1;
        } else if let Some(d) = digit(c) {
            if scale > 0. {
                current += d as f64 * scale;
                scale *= 0.1;
            } else {
                current = current * 10. + d as f64;
            }
        } else {
            let power = match c {
                '十' => 10.,
                '百' => 100.,
                '千' => 1000.,
                _ => return None,
            };
            sum += current.max(1.) * power;
            current = 0.;
        }
    }
    Some(sign * (sum + current))
}
pub fn suffix_number(s: &str) -> Option<f64> {
    let start = s
        .char_indices()
        .rev()
        .take_while(|(_, c)| numeric(*c))
        .last()?
        .0;
    number(&s[start..])
}
pub fn quantity(s: &str, unit: &str) -> Option<f64> {
    s.match_indices(unit)
        .find_map(|(i, _)| suffix_number(&s[..i]))
}
pub fn meters(s: &str) -> Option<f32> {
    for (i, ch) in s.char_indices() {
        if ch != '米' && ch != 'm' {
            continue;
        }
        let prefix = &s[..i];
        let (digits, unit) = if let Some(x) = prefix.strip_suffix('厘') {
            (x, 0.01)
        } else if let Some(x) = prefix.strip_suffix('毫') {
            (x, 0.001)
        } else {
            (prefix, 1.)
        };
        if let Some(mut n) = suffix_number(digits) {
            if unit == 1.0 && n.fract() == 0.0 {
                let after = &s[i + ch.len_utf8()..];
                if after.starts_with('半') {
                    n += 0.5;
                } else {
                    let tail: String = after
                        .chars()
                        .take_while(|c| digit(*c).is_some())
                        .take(2)
                        .collect();
                    let rest = &after[tail.len()..];
                    if !tail.is_empty()
                        && !rest.starts_with([
                            '秒', '度', '帧', '个', '把', '张', '盏', '台', '辆', '厘', '毫',
                        ])
                    {
                        n += number(&tail)? / 10.0_f64.powi(tail.chars().count() as i32);
                    }
                }
            }
            return Some((n * unit) as f32);
        }
    }
    None
}
pub fn count(before: &str) -> Option<usize> {
    let num = before
        .strip_suffix([
            '把', '张', '位', '个', '盆', '盏', '台', '辆', '只', '组', '套', '名', '棵', '支',
            '床', '扇',
        ])
        .unwrap_or(before);
    if num.ends_with('第') {
        return None;
    }
    suffix_number(num).and_then(|n| (n.fract() == 0.).then_some(n as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_units() {
        for (s, x) in [
            ("向右挪半米", 0.5),
            ("一米七五高", 1.75),
            ("身高一米八", 1.8),
            ("宽一点二米", 1.2),
            ("门左八十厘米", 0.8),
            ("往左150毫米", 0.15),
            ("距离2.5m", 2.5),
        ] {
            assert!((meters(s).unwrap() - x).abs() < 1e-5, "{s}");
        }
        assert_eq!(quantity("一百二十帧", "帧"), Some(120.));
        assert_eq!(count("摆两把"), Some(2));
    }
}
