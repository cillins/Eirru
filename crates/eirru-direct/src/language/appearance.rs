use crate::{Issue, MAX_PROMPT, Result};
use eirru_core::Appearance;

/// A standalone appearance clause must not become a spatial command. Keep
/// other text unchanged, including all names, numeric dimensions and ratios.
pub fn split_appearance(
    text: &str,
    explicit: Option<Appearance>,
) -> Result<(String, Option<Appearance>)> {
    if text.chars().count() > MAX_PROMPT
        || text.chars().any(|c| c.is_control() && !c.is_whitespace())
    {
        return Err(Issue::new(
            "INVALID_PROMPT",
            "prompt",
            format!("请提供最多 {MAX_PROMPT} 个字符的有效场景描述"),
        ));
    }
    let mut selected = explicit;
    let mut parts = Vec::new();
    let mut matched = false;
    for clause in text.split(['，', '。', ',', ';', '；', '!', '！', '?', '？', '、', '\n']) {
        if let Some(appearance) = parse_clause(clause) {
            if selected.is_some_and(|prior| prior != appearance) {
                return Err(Issue::new(
                    "APPEARANCE_CONFLICT",
                    "appearance",
                    "一次只能选择一个外观档位，请统一文字和参数中的档位",
                ));
            }
            selected = Some(appearance);
            matched = true;
        } else if !clause.trim().is_empty() {
            parts.push(clause);
        }
    }
    Ok((
        if matched {
            parts.join("，")
        } else {
            text.to_owned()
        },
        selected,
    ))
}

fn parse_clause(input: &str) -> Option<Appearance> {
    let s: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let mut value = s.as_str();
    for prefixes in [
        &["请", "帮我"][..],
        &[
            "把外观信息量",
            "将外观信息量",
            "外观信息量",
            "把外观",
            "将外观",
            "外观档位",
            "参考档位",
            "外观",
            "档位",
        ][..],
        &[
            "切回",
            "切换到",
            "切换成",
            "切换为",
            "切换",
            "调整为",
            "设为",
            "改成",
            "改为",
            "换成",
            "使用",
            "采用",
            "切到",
            "换到",
            "启用",
            "用",
            "开",
            "：",
            ":",
        ][..],
    ] {
        if let Some(rest) = prefixes
            .iter()
            .find_map(|prefix| value.strip_prefix(prefix))
        {
            value = rest;
        }
    }
    for suffix in ["参考模式", "参考档", "模式", "档位", "参考", "档"] {
        if let Some(rest) = value.strip_suffix(suffix) {
            value = rest;
            break;
        }
    }
    value.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_clauses_change_the_appearance() {
        let text = "门前站一个人，正面镜头，16:9";
        assert_eq!(split_appearance(text, None).unwrap(), (text.into(), None));
        for (s, a) in [
            ("极简参考模式", Appearance::Minimal),
            ("把外观信息量切换到骨架档", Appearance::Pose),
            ("换成简化体块", Appearance::Structure),
            ("切回白模", Appearance::Clay),
            ("用导演白模模式", Appearance::Director),
            ("动作白模", Appearance::Action),
            ("用动作白模模式", Appearance::Action),
            ("把外观切换到导演白模", Appearance::Director),
        ] {
            assert_eq!(
                split_appearance(&format!("{s}，{text}"), None).unwrap(),
                (text.into(), Some(a))
            );
            assert_eq!(
                split_appearance(s, Some(a)).unwrap(),
                (String::new(), Some(a))
            );
        }
        let named = "白模人物站在门前，#minimal向右移10厘米";
        assert_eq!(split_appearance(named, None).unwrap(), (named.into(), None));
    }

    #[test]
    fn conflicting_appearance_choices_do_not_silently_win() {
        for (text, option) in [
            ("骨架模式，体块模式", None),
            ("极简参考", Some(Appearance::Clay)),
        ] {
            assert_eq!(
                split_appearance(text, option).unwrap_err().code,
                "APPEARANCE_CONFLICT"
            );
        }
    }
}
