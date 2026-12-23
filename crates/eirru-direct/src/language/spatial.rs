use super::lex::{Mention, Noun, any, count, first, meters, nouns, number, side};
use crate::{Intent, Issue, Kind, Placement, Result, Side, Space, Template};

fn bad(code: &'static str, msg: impl Into<String>) -> Issue {
    Issue::new(code, "prompt", msg)
}
fn named(plan: &Intent, id: &str) -> Result<String> {
    plan.entity(id)
        .map(|e| e.id.clone())
        .ok_or_else(|| bad("UNKNOWN_TARGET", format!("没有找到 {id}，请查询可用 ID")))
}

fn selector(text: &str, mention: Mention<'_>) -> Option<Side> {
    let prefix = &text[..mention.start];
    let prefix = [
        "那把", "那张", "那盆", "那个", "这把", "这张", "这盆", "这个",
    ]
    .iter()
    .find_map(|&q| prefix.strip_suffix(q))
    .unwrap_or(prefix);
    let qualifier = prefix
        .rsplit(['把', '将', '移', '让', '着', '向', '选'])
        .next()
        .unwrap_or(prefix);
    if qualifier.ends_with('的')
        || any(qualifier, &["左侧", "右侧"]) && !any(qualifier, &["摆", "放", "有", "加", "站"])
    {
        side(qualifier)
    } else {
        None
    }
}

pub(super) fn reference(plan: &Intent, text: &str, m: Mention<'_>) -> Result<String> {
    match m.noun {
        Noun::Id(id) => named(plan, id),
        Noun::Anchor(id) => Ok(id.into()),
        Noun::It => plan.focus.clone().ok_or_else(|| {
            bad(
                "AMBIGUOUS_TARGET",
                "「它」没有明确指向，请指明对象或使用 #ID",
            )
        }),
        Noun::Asset(kind) => {
            let items = plan
                .entities
                .iter()
                .filter(|e| e.kind == kind)
                .collect::<Vec<_>>();
            let prefix = &text[..m.start];
            if let Some((_, n)) = prefix.rsplit_once('第') {
                let n = n.trim_end_matches(['个', '把', '张', '盏', '台', '盆', '位', '名']);
                if let Some(i) =
                    number(n).and_then(|v| (v >= 1. && v.fract() == 0.).then_some(v as usize))
                {
                    return items.get(i - 1).map(|e| e.id.clone()).ok_or_else(|| {
                        bad("UNKNOWN_TARGET", format!("找不到第 {i} 个{}", kind.label()))
                    });
                }
            }
            if items.len() == 1 {
                return Ok(items[0].id.clone());
            }
            if let Some(dir) = selector(text, m) {
                let matching = items
                    .iter()
                    .filter(|e| e.place.side == dir)
                    .collect::<Vec<_>>();
                if matching.len() == 1 {
                    return Ok(matching[0].id.clone());
                }
            }
            if items.is_empty() {
                Err(bad(
                    "UNKNOWN_TARGET",
                    format!("没有找到{}，请先放置它", kind.label()),
                ))
            } else {
                Err(bad(
                    "AMBIGUOUS_TARGET",
                    format!(
                        "有多个{}，请说明序号或指定 {}",
                        kind.label(),
                        items
                            .iter()
                            .map(|e| format!("#{}", e.id))
                            .collect::<Vec<_>>()
                            .join("、")
                    ),
                ))
            }
        }
    }
}

fn default_place(plan: &Intent, kind: Kind) -> Placement {
    if kind == Kind::Actor && plan.world.template == Template::Doorway {
        return Placement::at("door", Side::Front);
    }
    let Some(center) = plan
        .entities
        .iter()
        .find(|e| e.place.anchor == "center" && e.place.side == Side::Center)
    else {
        return Placement::default();
    };
    let mut anchor = &center.id;
    for side in [Side::Right, Side::Left, Side::Front, Side::Behind] {
        if !plan
            .entities
            .iter()
            .any(|e| e.place.anchor == *anchor && e.place.side == side)
        {
            return Placement::at(anchor, side);
        }
    }
    while let Some(next) = plan
        .entities
        .iter()
        .find(|e| e.place.anchor == *anchor && e.place.side == Side::Right)
    {
        anchor = &next.id;
    }
    Placement::at(anchor, Side::Right)
}

fn dir_name(dir: Side) -> Option<&'static str> {
    match dir {
        Side::Left => Some("left"),
        Side::Right => Some("right"),
        Side::Front => Some("front"),
        Side::Behind => Some("back"),
        _ => None,
    }
}

fn look_target(plan: &Intent, s: &str, previous: Option<&str>) -> Result<String> {
    if any(s, &["镜头", "相机"]) {
        return Ok("camera".into());
    }
    if let Some(m) = nouns(s).last() {
        if m.noun == Noun::It
            && let Some(id) = previous
        {
            return Ok(id.to_string());
        }
        return reference(plan, s, *m);
    }
    if let Some(dir) = side(s).and_then(dir_name) {
        return Ok(dir.into());
    }
    Err(bad(
        "UNKNOWN_TARGET",
        format!("无法确定看向「{s}」中的哪个对象"),
    ))
}

pub(super) fn sized(plan: &mut Intent, id: &str, kind: Kind, s: &str) -> Result<bool> {
    let mut size = plan.entity(id).unwrap().size();
    let mut changed = false;
    if kind == Kind::Lamp && s.contains("台灯") {
        size = [0.27, 0.45, 0.27];
        changed = true;
    }
    if kind == Kind::Table && s.contains("茶几") {
        size = [1.06, 0.43, 0.64];
        changed = true;
    }
    if kind == Kind::Cabinet && s.contains("床头柜") {
        size = [0.51, 0.6, 0.42];
        changed = true;
    }
    if kind == Kind::Box && any(s, &["小箱", "小盒", "小方块"]) {
        size = [0.26, 0.22, 0.26];
        changed = true;
    }
    if any(
        s,
        &["高度", "身高", "宽", "深", "边长", "高", "长为", "长度"],
    ) && !any(s, &["路宽", "门宽", "门高", "高机", "高角", "高脚凳"])
    {
        for (names, axis) in [
            (&["宽度", "宽", "长度", "长为"][..], 0),
            (&["身高", "高度", "高"], 1),
            (&["深度", "深"], 2),
            (&["边长"], 3),
        ] {
            if let Some((i, w)) = first(s, names) {
                let n = meters(&s[i + w.len()..]).or_else(|| meters(&s[..i]));
                if let Some(n) = n {
                    if kind == Kind::Actor && axis == 1 {
                        size = [0.66 * n / 1.8, n, 0.40 * n / 1.8];
                    } else if axis == 3 {
                        size = [n; 3];
                    } else {
                        size[axis] = n;
                    }
                    changed = true;
                }
            }
        }
    }
    if changed {
        plan.entity_mut(id)?.size_m = Some(size);
    }
    Ok(changed)
}

fn add_many(
    plan: &mut Intent,
    kind: Kind,
    mut place: Placement,
    n: usize,
    pair: bool,
    text: &str,
) -> Result<Vec<String>> {
    if n == 0 || n > 16 {
        return Err(bad("INVALID_COUNT", "一次请放置 1 至 16 个同类对象"));
    }
    let mut ids = Vec::new();
    for i in 0..n {
        if pair {
            place.side = if i % 2 == 0 { Side::Left } else { Side::Right };
        }
        let id = plan.add(kind, place.clone())?;
        sized(plan, &id, kind, text)?;
        if n > 1 {
            let entity = plan.entity_mut(&id)?;
            let width = entity.size()[0];
            if matches!(place.side, Side::Left | Side::Right) {
                let index = if pair { i / 2 } else { i };
                if index > 0 {
                    entity.place.gap_m =
                        Some(place.gap_m.unwrap_or(0.38) + index as f32 * (width + 0.32));
                }
            } else {
                let gap = if place.side == Side::On { 0.10 } else { 0.40 };
                entity.place.offset_m[0] += (i as f32 - (n - 1) as f32 * 0.5) * (width + gap);
            }
        }
        ids.push(id);
    }
    Ok(ids)
}

fn subject_index(s: &str, mentions: &[Mention<'_>]) -> usize {
    if mentions.len() < 2 {
        return 0;
    }
    let a = mentions[0];
    let b = mentions[1];
    if matches!(a.noun, Noun::Anchor(_)) {
        return 1;
    }
    if matches!(b.noun, Noun::Anchor(_)) {
        return 0;
    }
    if s[..a.end].ends_with("桌面") {
        return 1;
    }
    let between = &s[a.end..b.start];
    if any(
        between,
        &[
            "挪到",
            "移到",
            "放到",
            "移至",
            "摆到",
            "摆在",
            "放在",
            "靠近",
            "移至",
            "搬到",
            "放于",
            "放回",
            "放置在",
            "在",
            "站到",
            "站在",
        ],
    ) {
        return 0;
    }
    if side(between).is_some()
        || between.starts_with(['上', '前', '后', '左', '右'])
        || any(
            between,
            &[
                "旁边", "旁", "上摆", "上放", "上有", "两侧", "两旁", "左放", "右放",
            ],
        )
    {
        return 1;
    }
    0
}

fn offset(place: &mut Placement, dir: Side, n: f32) -> Result<()> {
    match dir {
        Side::Left => place.offset_m[0] -= n,
        Side::Right => place.offset_m[0] += n,
        Side::Front => place.offset_m[1] += n,
        Side::Behind => place.offset_m[1] -= n,
        _ => return Err(bad("INVALID_RELATION", "请指定水平移动方向")),
    }
    Ok(())
}

/// Interpret one spatial clause with explicit reference and subject spans.
/// The reference is never treated as a second insertion in an edit.
pub(super) fn clause(
    plan: &mut Intent,
    text: &str,
    editing: bool,
    notes: &mut Vec<String>,
) -> Result<()> {
    if let Some((left, right)) = text.split_once("以及").or_else(|| text.split_once('和'))
        && nouns(left).len() >= 2
        && !nouns(right).is_empty()
        && !any(text, &["互相", "彼此", "面对面"])
    {
        let reference = nouns(left)[0];
        clause(plan, left, editing, notes)?;
        if side(right).is_none()
            && (side(left) == Some(Side::On) || left[reference.end..].starts_with('上'))
        {
            let anchor = &left[reference.start..reference.end];
            return clause(plan, &format!("{anchor}上再放{right}"), editing, notes);
        }
        return clause(plan, right, editing, notes);
    }
    let mut s = text;
    if any(
        s,
        &[
            "互相面对",
            "相对而立",
            "相向而立",
            "面对面",
            "互相看",
            "彼此面向",
        ],
    ) {
        let mut people = plan
            .entities
            .iter()
            .filter(|e| e.kind == Kind::Actor)
            .map(|e| e.id.clone())
            .collect::<Vec<_>>();
        if people.is_empty() && !editing {
            people = add_many(plan, Kind::Actor, Placement::default(), 2, false, "")?;
        }
        if people.len() != 2 {
            return Err(bad("AMBIGUOUS_TARGET", "相向站立需要两个人物"));
        }
        plan.entity_mut(&people[0])?.facing = Some(people[1].clone());
        plan.entity_mut(&people[1])?.facing = Some(people[0].clone());
        plan.focus = Some(people[0].clone());
        return Ok(());
    }
    let before_focus = plan.focus.clone();
    let facing =
        first(s, &["面向", "看向", "面对", "转向", "朝着", "望着", "看着"]).map(|(i, word)| {
            let to = &s[i + word.len()..];
            s = &s[..i];
            to
        });
    let mentions = nouns(s);
    if mentions.is_empty() && facing.is_none() {
        if before_focus.is_some()
            && (side(s).is_some()
                || any(
                    s,
                    &[
                        "移", "挪", "调", "改", "身高", "高度", "宽度", "删除", "去掉",
                    ],
                ))
        {
            return clause(plan, &format!("它{s}"), editing, notes);
        }
        return Err(bad(
            "UNSUPPORTED_PROMPT",
            format!("无法识别「{text}」中的道具或操作，可查询 capabilities"),
        ));
    }
    if mentions.len() == 1 && mentions[0].noun == Noun::Anchor("door") && facing.is_none() {
        if !editing
            && (s.ends_with("一扇门")
                || s.ends_with("一个门")
                || s.ends_with("门洞")
                || s.ends_with("一道门"))
        {
            return Ok(());
        }
        if any(s, &["摆", "放", "加", "有", "移", "挪", "删", "去掉"]) {
            return Err(bad(
                "UNSUPPORTED_ASSET",
                format!("未能识别门附近要求的物体「{s}」"),
            ));
        }
        if !editing || plan.world.template == Template::Doorway {
            return Ok(());
        }
    }
    let at = subject_index(s, &mentions);
    let subject = mentions.get(at).copied();
    let explicit_ref = if mentions.len() >= 2 {
        Some(mentions[1 - at])
    } else {
        None
    };
    if mentions.len() > 2 {
        return Err(bad(
            "AMBIGUOUS_TARGET",
            format!("「{text}」包含多个参照物，请分句说明每个位置"),
        ));
    }
    if any(
        s,
        &[
            "移除", "删除", "拿掉", "去掉", "撤掉", "不要", "删掉", "搬走", "去除",
        ],
    ) {
        let target = reference(
            plan,
            s,
            subject.ok_or_else(|| bad("UNKNOWN_TARGET", "请指定要删除的对象"))?,
        )?;
        if plan.entity(&target).is_none() {
            return Err(bad("INVALID_RELATION", "不能删除环境锚点"));
        }
        plan.entities.retain(|e| e.id != target);
        if plan.focus.as_deref() == Some(&target) {
            plan.focus = None;
        }
        return Ok(());
    }
    let mut implicit_id = None;
    let kind = match subject.map(|m| m.noun) {
        Some(Noun::Asset(k)) => k,
        Some(Noun::Anchor(_)) => {
            return Err(bad("UNSUPPORTED_PROMPT", "请指定相对于锚点放置的对象"));
        }
        Some(_) => {
            let id = reference(plan, s, subject.unwrap())?;
            let kind = plan.entity(&id).unwrap().kind;
            implicit_id = Some(id);
            kind
        }
        None => {
            if let Some(id) = before_focus
                .clone()
                .filter(|id| plan.entity(id).is_some_and(|e| e.kind == Kind::Actor))
            {
                implicit_id = Some(id);
            }
            Kind::Actor
        }
    };
    let pair = any(
        s,
        &[
            "两侧",
            "两旁",
            "两边",
            "左右各",
            "左右分别",
            "左右两",
            "左侧和右侧",
            "左、右",
        ],
    ) && !s.contains("第");
    let quantity = subject.and_then(|m| count(&s[..m.start]));
    let count = if pair {
        if s.contains('各') {
            quantity.unwrap_or(1).saturating_mul(2)
        } else {
            2
        }
    } else {
        quantity.unwrap_or(1)
    };
    let explicit_add = any(
        s,
        &[
            "新增",
            "添加",
            "添一",
            "再加",
            "加一",
            "增加",
            "再放",
            "再摆",
            "另一个",
            "另外",
            "新放",
            "放一",
            "放两",
            "摆一",
            "摆两",
            "各放",
            "各摆",
        ],
    );
    let exists = plan.entities.iter().any(|e| e.kind == kind);
    let place_new = implicit_id.is_none()
        && ((!editing && (!exists || (quantity.is_some() && !s.contains('第'))))
            || explicit_add
            || (!exists && any(s, &["放", "摆", "添", "加", "有一", "站一", "站着一"])));
    let current = if place_new {
        None
    } else if let Some(id) = implicit_id {
        Some(id)
    } else if let Some(m) = subject {
        Some(reference(plan, s, m)?)
    } else {
        Some(reference(
            plan,
            "",
            Mention {
                start: 0,
                end: 0,
                noun: Noun::Asset(kind),
            },
        )?)
    };
    let mut place = current.as_ref().map_or_else(
        || default_place(plan, kind),
        |id| plan.entity(id).unwrap().place.clone(),
    );
    let movement = first(
        s,
        &[
            "挪到",
            "挪至",
            "移到",
            "移至",
            "移向",
            "搬到",
            "放到",
            "移动到",
            "向左",
            "向右",
            "向前",
            "向后",
            "往左",
            "往右",
            "往前",
            "往后",
            "左移",
            "右移",
            "前移",
            "后移",
        ],
    );
    let direction_text = if let Some((i, _)) = movement {
        &s[i..]
    } else {
        s
    };
    let mut dir = side(direction_text);
    if any(s, &["另一侧", "另一边", "对侧", "换边"]) {
        dir = Some(match place.side {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            _ => return Err(bad("AMBIGUOUS_TARGET", "原先没有左右关系，无法判断另一侧")),
        });
    }
    let anchor = if let Some(m) = explicit_ref {
        let reference = match reference(plan, s, m) {
            Ok(x) => x,
            Err(e) if e.code == "UNKNOWN_TARGET" && !editing => {
                let Noun::Asset(k) = m.noun else {
                    return Err(e);
                };
                let id = plan.add(k, default_place(plan, k))?;
                notes.push(format!("为相对位置补充参照物 {id}"));
                id
            }
            Err(e) => return Err(e),
        };
        if dir.is_none() {
            let tail = &s[m.end..];
            if tail.starts_with('上') || s[..m.end].ends_with("桌面") {
                dir = Some(Side::On);
            } else if tail.starts_with(['前', '后', '左', '右']) {
                dir = side(&tail[..tail.chars().next().unwrap().len_utf8()]);
            } else if any(s, &["旁边", "旁", "边上", "靠近"]) {
                dir = Some(Side::Right);
                notes.push("未指定左右，默认放在参照物右侧".into());
            } else if reference == "door" {
                dir = Some(Side::Front);
            } else if reference != "center" {
                return Err(bad(
                    "AMBIGUOUS_TARGET",
                    format!("请说明 {} 和 {reference} 的位置关系", kind.label()),
                ));
            }
        }
        Some(reference)
    } else {
        None
    };
    let scale_text = any(
        s,
        &[
            "身高",
            "高度",
            "宽度",
            "边长",
            "高为",
            "宽为",
            "深度",
            "长为",
            "米高",
            "厘米高",
            "米宽",
            "米深",
            "米长",
        ],
    );
    let distance = if scale_text {
        None
    } else {
        meters(direction_text)
    };
    let incremental = current.is_some()
        && anchor.is_none()
        && dir.is_some()
        && (any(
            s,
            &[
                "左移", "右移", "前移", "后移", "往左", "往右", "往前", "往后", "向左", "向右",
                "向前", "向后",
            ],
        ) || (s.contains("挪") && distance.is_some() && !s.contains("到")));
    let mut changed = place_new;
    if incremental {
        let delta = distance.unwrap_or(0.35);
        if distance.is_none() {
            notes.push("未指定平移量，默认移动 0.35 米".into());
        }
        offset(&mut place, dir.unwrap(), delta)?;
        changed = true;
    } else if anchor.is_some() || dir.is_some() || pair {
        if let Some(id) = anchor {
            place = Placement::at(&id, dir.unwrap_or(Side::Center));
        } else if place_new {
            // A central table has a footprint. Unqualified "left" and "right"
            // in the next clause should use its edge rather than the origin.
            let anchor = if dir == Some(Side::Center) || any(s, &["画面", "屏幕"]) {
                "center"
            } else if plan.world.template == Template::Doorway {
                "door"
            } else {
                &place.anchor
            };
            place = Placement::at(anchor, dir.unwrap_or_default());
        }
        if let Some(dir) = dir {
            place.side = dir;
        }
        place.offset_m = [0., 0.];
        if let Some(d) = distance {
            place.gap_m = Some(d);
        }
        if any(s, &["画面", "屏幕"]) {
            place.space = Space::Screen;
        } else if any(s, &["左手", "右手", "自身", "本人"])
            || plan
                .entity(&place.anchor)
                .is_some_and(|e| e.kind == Kind::Actor)
        {
            place.space = Space::Local;
        }
        changed = true;
    }
    let ids = if let Some(id) = current {
        if changed {
            plan.entity_mut(&id)?.place = place;
        }
        changed |= sized(plan, &id, kind, s)?;
        vec![id]
    } else {
        add_many(plan, kind, place, count, pair, s)?
    };
    if let Some(to) = facing {
        let target = match look_target(plan, to, before_focus.as_deref()) {
            Ok(target) => target,
            Err(err) if !editing && err.code == "UNKNOWN_TARGET" => {
                let Some(m) = nouns(to).last().copied() else {
                    return Err(err);
                };
                let Noun::Asset(kind) = m.noun else {
                    return Err(err);
                };
                if plan.entities.iter().any(|e| e.kind == kind) {
                    return Err(err);
                }
                if side(to).is_some() || nouns(to).len() > 1 {
                    clause(plan, to, false, notes)?;
                } else {
                    let id = plan.add(kind, Placement::at(&ids[0], Side::Front))?;
                    sized(plan, &id, kind, to)?;
                    notes.push(format!("将面向的对象 {id} 放在 {} 前方", ids[0]));
                }
                reference(plan, to, m)?
            }
            Err(err) => return Err(err),
        };
        for id in &ids {
            plan.entity_mut(id)?.facing = Some(target.clone());
        }
        plan.focus = if plan.entity(&target).is_some() {
            Some(target)
        } else {
            ids.last().cloned()
        };
        changed = true;
    } else {
        plan.focus = ids.last().cloned();
    }
    if !changed && editing {
        return Err(bad(
            "UNSUPPORTED_EDIT",
            format!("没有识别出「{text}」要如何修改，请说明方向、尺寸或朝向"),
        ));
    }
    Ok(())
}
