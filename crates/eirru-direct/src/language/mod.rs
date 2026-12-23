//! Offline Chinese commands. Parse shot-level settings separately from
//! spatial clauses so inserting an object never changes an unrelated camera.
mod appearance;
mod lex;
pub use appearance::split_appearance;
mod slope;
mod spatial;

use crate::{
    Draft, Intent, Issue, Kind, Movement, Placement, Result, Sequence, Side, Story, Template,
    TravelAxis, View,
};
use lex::{Noun, any, meters, normalize, nouns, quantity};

fn gap(s: &str) -> Issue {
    Issue::new(
        "UNSUPPORTED_PROMPT",
        "prompt",
        format!("不能完整理解「{s}」，请拆成物体、位置和动作，或使用结构化意图"),
    )
}

fn shift_camera(plan: &mut Intent, part: &str) -> Result<bool> {
    use glam::Vec3;
    let Some(view) = plan.shot.camera.as_mut() else {
        return Ok(false);
    };
    if !nouns(part).is_empty()
        || !any(
            part,
            &[
                "平移", "移动", "移", "挪", "抬高", "升高", "降低", "抬起", "下降", "上升",
            ],
        )
    {
        return Ok(false);
    }
    let eye = Vec3::from(view.eye);
    let aim = Vec3::from(view.target);
    let front = (aim - eye).normalize();
    let right = front.cross(Vec3::from(view.up)).normalize();
    let axis = if any(
        part,
        &["上移", "往上", "向上", "升高", "抬高", "抬起", "上升"],
    ) {
        Vec3::Y
    } else if any(part, &["下移", "往下", "向下", "降低", "下降"]) {
        -Vec3::Y
    } else if any(part, &["向左", "往左", "左移"]) {
        -right
    } else if any(part, &["向右", "往右", "右移"]) {
        right
    } else if any(part, &["向前", "往前", "前移"]) {
        front
    } else if any(part, &["向后", "往后", "后移"]) {
        -front
    } else {
        return Ok(false);
    };
    if any(part, &["降到", "升到", "降低到", "抬高到", "移到"]) {
        return Ok(false);
    }
    let distance = meters(part).unwrap_or(0.35);
    if !(0.0..=50.0).contains(&distance) || (eye + axis * distance).y < 0.05 {
        return Err(Issue::new(
            "INVALID_SHOT",
            "shot.camera",
            "相机移动量须在 0 到 50 米之间，且不能移到地面以下",
        ));
    }
    view.eye = (eye + axis * distance).to_array();
    view.target = (aim + axis * distance).to_array();
    Ok(true)
}

fn camera(plan: &mut Intent, s: &str) -> bool {
    let shot = &mut plan.shot;
    let mut modified = false;
    let view = if any(s, &["正上方", "顶视", "鸟瞰", "俯视图", "垂直俯拍"]) {
        Some(View::Overhead)
    } else if any(s, &["俯拍", "高机位", "俯视", "高相机"]) {
        Some(View::High)
    } else if any(
        s,
        &[
            "左前",
            "左斜",
            "左侧拍",
            "从左侧",
            "左侧视角",
            "到左侧",
            "改为左侧",
        ],
    ) {
        Some(View::Left)
    } else if any(
        s,
        &[
            "右前",
            "右斜",
            "右侧拍",
            "从右侧",
            "右侧视角",
            "到右侧",
            "改为右侧",
        ],
    ) {
        Some(View::Right)
    } else if any(s, &["背后", "背面", "后方跟", "从后方"]) {
        Some(View::Behind)
    } else if any(s, &["正面", "平视", "正前", "正视"]) {
        Some(View::Front)
    } else {
        None
    };
    if let Some(view) = view {
        shot.view = view;
        modified = true;
    }
    if any(s, &["环绕", "绕拍", "环拍"]) {
        shot.movement = Movement::Orbit;
        shot.orbit_deg = Some(quantity(s, "度").unwrap_or(90.) as f32);
        modified = true;
    } else if any(s, &["跟拍", "跟随", "跟着", "追拍"]) {
        shot.movement = Movement::Follow;
        modified = true;
    } else if any(s, &["推近", "推进", "拉远", "后拉"]) {
        shot.movement = Movement::Dolly;
        shot.dolly_m = Some(
            meters(s).unwrap_or(1.)
                * if any(s, &["拉远", "后拉"]) {
                    -1.
                } else {
                    1.
                },
        );
        modified = true;
    } else if any(s, &["固定", "静止镜头", "不动"]) {
        shot.movement = Movement::Fixed;
        modified = true;
    }
    if let Some(d) = meters(s) {
        if any(s, &["高", "抬到", "降低到"]) {
            shot.height_m = Some(d);
            modified = true;
        } else if any(s, &["距离", "相距", "镜头离", "相机离", "改为离"]) {
            shot.distance_m = Some(d);
            modified = true;
        }
    }
    if any(s, &["视场角", "视角", "fov"])
        && let Some(n) = quantity(s, "度")
    {
        shot.fov_y_deg = Some(n as f32);
        modified = true;
    }
    if any(s, &["广角", "远景", "全景"]) {
        shot.fov_y_deg = Some(54.);
        modified = true;
    }
    if any(s, &["近景", "特写"]) {
        shot.fov_y_deg = Some(32.);
        modified = true;
    }
    if modified {
        shot.camera = None;
    }
    modified
}

fn camera_clause(s: &str) -> bool {
    (any(
        s,
        &[
            "镜头",
            "相机",
            "视角",
            "视场角",
            "俯拍",
            "俯视",
            "鸟瞰",
            "环绕",
            "环拍",
            "正面拍",
            "正视",
            "跟拍",
            "跟随",
            "平视",
            "全景",
            "远景",
            "近景",
            "广角",
            "顶视",
            "背后拍",
            "推近",
            "拉远",
        ],
    ) && !any(
        s,
        &["面向镜头", "看向镜头", "面向相机", "看向相机", "正对相机"],
    )) || s == "正面"
}

fn settings(plan: &mut Intent, s: &str) -> bool {
    let mut matched = false;
    if any(s, &["竖屏", "竖版", "纵向构图", "9比16"]) {
        plan.resolution = [720, 1280];
        matched = true;
    }
    if any(s, &["横屏", "横版", "16比9"]) {
        plan.resolution = [1280, 720];
        matched = true;
    }
    if any(s, &["正方形画幅", "方形画面", "1比1"]) {
        plan.resolution = [960, 960];
        matched = true;
    }
    if s.contains("1080p") {
        plan.resolution = if plan.resolution[0] < plan.resolution[1] {
            [1080, 1920]
        } else {
            [1920, 1080]
        };
        matched = true;
    }
    for (i, c) in s.char_indices() {
        if c == 'x' || c == '×' || c == '*' {
            let left = &s[..i];
            let start = left
                .char_indices()
                .rev()
                .take_while(|(_, c)| c.is_ascii_digit())
                .last()
                .map_or(i, |(j, _)| j);
            let right: String = s[i + c.len_utf8()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let (Ok(w), Ok(h)) = (left[start..].parse(), right.parse()) {
                plan.resolution = [w, h];
                matched = true;
            }
        }
    }
    if let Some(n) = meters(s) {
        if any(s, &["门宽", "门洞宽", "门的宽", "米宽的门", "厘米宽的门"]) {
            plan.world.door_width_m = n;
            matched = true;
        }
        if any(s, &["门高", "门洞高", "门的高", "米高的门"]) {
            plan.world.door_height_m = n;
            matched = true;
        }
        if any(
            s,
            &[
                "路宽",
                "街宽",
                "车道宽",
                "米宽的街",
                "米宽的路",
                "道路宽",
                "米宽的马路",
                "米宽的道路",
            ],
        ) {
            plan.world.road_width_m = n;
            matched = true;
        }
    }
    matched
}

fn is_keep(s: &str) -> bool {
    any(
        s,
        &[
            "不变",
            "锁定",
            "保持原样",
            "不要动",
            "不动",
            "保持固定",
            "不改",
            "不调整",
            "别动",
            "照旧",
            "不用改",
            "保持不变",
        ],
    )
}

/// Explicitly named invariants apply to the solved result, not just to the
/// text of a relation. "人物位置不变" permits a turn, unlike "人物不变".
pub fn requested_locks(base: &Intent, text: &str) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for part in normalize_clauses(&normalize(text)?)
        .split('，')
        .filter(|part| is_keep(part))
    {
        if any(part, &["其他", "其它", "其余", "剩下"]) {
            continue;
        }
        if any(part, &["相机", "镜头", "机位"]) {
            ids.push("camera".into());
        }
        for mention in nouns(part) {
            let mut id = spatial::reference(base, part, mention)?;
            if any(part, &["位置", "站位", "脚点", "原地"]) {
                id.push_str(".position");
            }
            if any(part, &["朝向", "面向", "方向"]) {
                id.push_str(".forward");
            }
            ids.push(id);
        }
    }
    Ok(ids)
}

fn normalize_clauses(s: &str) -> String {
    let mut text = s.to_owned();
    for word in ["然后", "并且", "同时", "接着", "随后"] {
        text = text.replace(word, "，");
    }
    for word in [
        "让",
        "再把",
        "再放",
        "再加",
        "再摆",
        "再添",
        "镜头从",
        "相机从",
        "其他不变",
        "其他保持",
        "其余不变",
        "其余保持",
        "其他都不变",
        "其余都不变",
    ] {
        text = text.replace(word, &format!("，{word}"));
    }
    text.replace("并让", "，让")
        .replace("，并，", "，")
        .replace("并面向", "面向")
        .replace("并看向", "看向")
}

fn time(s: &str) -> Option<f64> {
    quantity(s, "秒").or_else(|| quantity(s, "s"))
}

fn timing(plan: &mut Intent, s: &str, story: Story, subject: String) -> Result<()> {
    let pause = |part: &str| {
        any(
            part,
            &[
                "停留", "停顿", "停下", "停住", "停在", "站定", "停一", "停两", "停半",
            ],
        )
    };
    let slope = slope::parse(s)?;
    let duration_s = s
        .split('，')
        .filter(|part| !pause(part))
        .find_map(time)
        .or_else(|| {
            s.split('，')
                .filter(|part| any(part, &["时长", "持续", "共计", "总共"]))
                .find_map(time)
        })
        .unwrap_or(if slope.is_some_and(|r| r.across_m.is_some()) {
            10.
        } else if story == Story::Crossing
            || slope.is_some_and(|r| r.mode == crate::SlopeMode::Return)
        {
            8.
        } else {
            4.
        });
    let rate = quantity(s, "帧")
        .or_else(|| quantity(s, "fps"))
        .unwrap_or(24.);
    if rate.fract() != 0. || !(1.0..=120.0).contains(&rate) {
        return Err(Issue::new(
            "INVALID_FPS",
            "prompt",
            "帧率应为 1 到 120 的整数",
        ));
    }
    let right_to_left = any(
        s,
        &[
            "从右往左",
            "向左行驶",
            "向左走",
            "往左走",
            "从右侧驶入",
            "从右侧开",
        ],
    );
    let is_car = plan.entity(&subject).is_some_and(|e| e.kind == Kind::Car);
    let mut distance_m = if is_car {
        18.
    } else if slope.is_some_and(|r| r.mode == crate::SlopeMode::Return) {
        3.2
    } else {
        4.
    };
    let mut axis = TravelAxis::Horizontal;
    let mut stop_s = 0.;
    if story == Story::Traverse {
        if any(
            s,
            &[
                "向前走",
                "走出",
                "朝前走",
                "从后往前",
                "走向镜头",
                "朝镜头走",
                "向前行驶",
                "从门内出来",
                "从门里出来",
            ],
        ) {
            axis = TravelAxis::Forward;
        } else if any(
            s,
            &[
                "向后走",
                "走进",
                "进门",
                "从前往后",
                "背对镜头走",
                "向后行驶",
            ],
        ) {
            axis = TravelAxis::Backward;
        }
        if plan.world.template == Template::Doorway && axis != TravelAxis::Horizontal {
            distance_m = 3.;
        }
        if let Some(part) = s.split('，').find(|part| pause(part)) {
            stop_s = time(part).unwrap_or((duration_s * 0.2).min(1.));
        }
        let approach = if slope.is_some() {
            slope::approach(s)
        } else {
            s
        };
        for sentence in approach.split('，') {
            if any(
                sentence,
                &[
                    "走", "步行", "行驶", "开", "穿行", "移动", "行进", "上坡", "下坡",
                ],
            ) && !any(sentence, &["路宽", "米宽", "身高", "米高"])
                && let Some(n) = meters(sentence)
            {
                distance_m = n;
            }
        }
    }
    let mut speed = None;
    if story == Story::Crossing {
        if let Some(x) = quantity(s, "米每秒") {
            speed = Some(x);
        }
        if let Some((_, tail)) = s.split_once("每秒")
            && let Some(x) = meters(tail)
        {
            speed = Some(x as f64);
        }
    }
    plan.sequence = Some(Sequence {
        story,
        subject,
        opponent: None,
        duration_s,
        fps: rate as u32,
        right_to_left,
        distance_m,
        axis,
        stop_s,
        car_speed_m_s: speed,
        slope,
    });
    Ok(())
}

fn paired_fight(text: &str) -> bool {
    any(
        text,
        &[
            "近身打斗",
            "近身对打",
            "近身格斗",
            "双人打斗",
            "双人对打",
            "双人格斗",
            "双人搏斗",
            "两人交手",
            "两个人打斗",
            "近身搏斗",
            "两人对打",
            "两人打斗",
        ],
    )
}

fn add_opponent(plan: &mut Intent, notes: &mut Vec<String>) -> Result<()> {
    let Some(seq) = plan
        .sequence
        .as_ref()
        .filter(|seq| seq.story == Story::Crossing)
    else {
        return Err(Issue::new(
            "UNSUPPORTED_STORY",
            "sequence",
            "请先选择过街镜头，或新建双人近身打斗镜头",
        ));
    };
    if seq.opponent.is_some() {
        return Ok(());
    }
    let subject = seq.subject.clone();
    plan.entity_mut(&subject)?.place.offset_m[0] = -0.36;
    let mut place = Placement::at("exit", Side::Center);
    place.offset_m = [1.17, -3.11];
    let other = plan.add(Kind::Actor, place)?;
    let second = plan.entity_mut(&other)?;
    second.facing = Some("left".into());
    second.size_m = Some(Kind::Actor.size().map(|v| v * 1.74 / 1.80));
    plan.sequence.as_mut().unwrap().opponent = Some(other);
    notes.push("主角向画面左侧错开 36 厘米，两人在路边交手，等整车通过后侧步过街继续交锋".into());
    Ok(())
}

fn motion(plan: &mut Intent, text: &str, story: Story, notes: &mut Vec<String>) -> Result<()> {
    let mentions = nouns(text);
    let has = |kind| mentions.iter().any(|n| n.noun == Noun::Asset(kind));
    let street = plan.world.template == Template::Street;
    let crossing = story == Story::Crossing;
    let subject_kind = if crossing || has(Kind::Actor) {
        Kind::Actor
    } else if has(Kind::Car) {
        Kind::Car
    } else {
        return Err(gap(text));
    };
    if !crossing && has(Kind::Actor) && has(Kind::Car) {
        return Err(Issue::new(
            "UNSUPPORTED_STORY",
            "prompt",
            "同时移动人物和车辆时请指明过街和让行关系",
        ));
    }
    let anchor = if crossing {
        "exit"
    } else if subject_kind == Kind::Car && street {
        "road"
    } else {
        "center"
    };
    let subject = plan.add(subject_kind, Placement::at(anchor, Side::Center))?;
    timing(plan, text, story, subject.clone())?;
    let seq = plan.sequence.as_ref().unwrap();
    if let Some(r) = seq.slope {
        notes.push(format!(
            "沿前进方向的初始坡度为 {:.1}%，距离以水平投影计算，折返时为单程距离",
            r.grade * 100.
        ));
        if let Some(m) = r.across_m {
            let side = if m > 0. { "右" } else { "左" };
            notes.push(format!(
                "按人物朝向向{side}转 90°，横穿坡面 {:.2} 米",
                m.abs()
            ));
        }
    }
    let reverse = seq.right_to_left;
    let distance = seq.distance_m;
    let axis = seq.axis;
    let forward = if reverse { "left" } else { "right" };
    if crossing {
        plan.entity_mut(&subject)?.facing = Some("back".into());
        let duel = paired_fight(text);
        if duel {
            add_opponent(plan, notes)?;
        }
        if !duel && !has(Kind::Car) {
            notes.push("未指定车辆，人物直接步行过街".into());
        } else {
            let mut place = Placement::at("road", Side::Center);
            place.offset_m[0] = if reverse { 12. } else { -12. };
            let car = plan.add(Kind::Car, place)?;
            plan.entity_mut(&car)?.facing = Some(forward.into());
            notes.push("车在镜头时长的 35% 处经过路口，人物等整车离开后再过街".into());
        }
        plan.shot.movement = Movement::Follow;
        plan.shot.view = View::Behind;
    } else if axis != TravelAxis::Horizontal {
        let sign = if axis == TravelAxis::Forward { 1. } else { -1. };
        let door = plan.world.template == Template::Doorway
            && any(text, &["走出", "走进", "进门", "从门内出来", "从门里出来"]);
        if door && distance < 1.5 {
            return Err(Issue::new(
                "INVALID_STORY",
                "sequence.distance_m",
                "需要至少 1.5 米才能完成穿门动作",
            ));
        }
        let e = plan.entity_mut(&subject)?;
        if door {
            e.place = Placement::at("door", Side::Center);
        }
        e.place.offset_m[1] = if door {
            -1.1 * sign
        } else {
            -distance * 0.5 * sign
        };
        e.facing = Some(if sign > 0. { "front" } else { "back" }.into());
    } else {
        let e = plan.entity_mut(&subject)?;
        e.place.offset_m[0] = distance * if reverse { 0.5 } else { -0.5 };
        e.facing = Some(forward.into());
    }
    plan.focus = Some(subject.clone());
    for sentence in text.split('，') {
        settings(plan, sentence);
        let items = nouns(sentence);
        if items
            .iter()
            .any(|m| matches!(m.noun,Noun::Asset(k) if !matches!(k,Kind::Actor|Kind::Car)))
        {
            if items
                .iter()
                .any(|m| matches!(m.noun, Noun::Asset(Kind::Actor | Kind::Car)))
                || crossing
            {
                return Err(Issue::new(
                    "UNSUPPORTED_STORY",
                    "prompt",
                    "请单独描述道具位置，过街场景的额外布景可通过结构化意图提交",
                ));
            }
            spatial::clause(plan, sentence, false, notes)?;
        } else if items
            .iter()
            .any(|m| matches!(m.noun, Noun::Asset(Kind::Actor)))
        {
            spatial::sized(plan, &subject, subject_kind, sentence)?;
        }
        if camera_clause(sentence) {
            camera(plan, sentence);
        }
    }
    Ok(())
}

fn configure(plan: &mut Intent, s: &str, editing: bool, notes: &mut Vec<String>) -> Result<()> {
    let clauses = normalize_clauses(s);
    let mut handled = false;
    let mut directive =
        time(s).is_some() || quantity(s, "帧").is_some() || quantity(s, "fps").is_some();
    for sentence in clauses.split('，').filter(|s| !s.is_empty()) {
        if is_keep(sentence) {
            continue;
        }
        if sentence == "并" || sentence == "让" || sentence == "再" {
            continue;
        }
        let options = settings(plan, sentence);
        let camera_command = camera_clause(sentence);
        if editing && camera_command && shift_camera(plan, sentence)? {
            handled = true;
            continue;
        }
        let camera_changed = camera_command && camera(plan, sentence);
        if camera_command
            && !camera_changed
            && !options
            && nouns(sentence).is_empty()
            && !any(sentence, &["连续镜头", "一镜到底", "单镜头"])
        {
            return Err(Issue::new(
                "UNSUPPORTED_SHOT",
                "shot",
                format!("不能确定「{sentence}」所指的机位或镜头移动方式"),
            ));
        }
        if options || camera_changed {
            handled = true;
        }
        if camera_command
            && (camera_changed || any(sentence, &["连续镜头", "一镜到底", "单镜头"]))
            && (!any(
                sentence,
                &[
                    "放", "摆", "站", "加", "有一", "有两", "挪", "移动", "移到", "移至", "看向",
                    "面向",
                ],
            ) || sentence.starts_with("相机"))
        {
            continue;
        }
        if time(sentence).is_some()
            || quantity(sentence, "帧").is_some()
            || quantity(sentence, "fps").is_some()
        {
            directive = true;
            if nouns(sentence).is_empty() {
                continue;
            }
        }
        if options
            && !nouns(sentence)
                .iter()
                .any(|m| matches!(m.noun, Noun::Asset(_)))
        {
            continue;
        }
        if nouns(sentence).is_empty()
            && any(
                sentence,
                &[
                    "房间",
                    "室内",
                    "场景",
                    "搭建",
                    "白模",
                    "工作室",
                    "摄影棚",
                    "空地",
                    "空间",
                    "客厅",
                    "街景",
                    "卧室",
                    "一镜到底",
                ],
            )
            && !any(sentence, &["放", "摆", "加", "挪", "坐", "站"])
        {
            continue;
        }
        spatial::clause(plan, sentence, editing, notes)?;
        handled = true;
    }
    if !handled && !directive {
        return Err(gap(s));
    }
    if (directive || plan.shot.movement != Movement::Fixed) && plan.sequence.is_none() {
        let subject = plan
            .entities
            .iter()
            .find(|e| e.kind == Kind::Actor)
            .or_else(|| plan.entities.first())
            .ok_or_else(|| gap(s))?
            .id
            .clone();
        timing(plan, s, Story::Hold, subject)?;
    } else if let Some(seq) = &mut plan.sequence {
        if let Some(t) = time(s) {
            seq.duration_s = t;
        }
        if let Some(f) = quantity(s, "帧").or_else(|| quantity(s, "fps")) {
            if f.fract() != 0. {
                return Err(Issue::new("INVALID_FPS", "prompt", "帧率必须是整数"));
            }
            seq.fps = f as u32;
        }
    }
    Ok(())
}

// Pack newly requested items across a support without shifting objects which
// were already present in an earlier revision. Explicit offsets are preserved.
fn arrange_surface(plan: &mut Intent, from: usize) {
    let mut groups = std::collections::BTreeMap::<String, Vec<usize>>::new();
    for (i, e) in plan.entities.iter().enumerate() {
        if e.place.side == Side::On {
            groups.entry(e.place.anchor.clone()).or_default().push(i);
        }
    }
    for (base, ids) in groups {
        if ids.len() < 2 {
            continue;
        }
        let Some(parent) = plan.entity(&base) else {
            continue;
        };
        let width = parent.size()[0];
        let gap = 0.08;
        let total = ids.iter().map(|&i| plan.entities[i].size()[0]).sum::<f32>()
            + gap * (ids.len() - 1) as f32;
        if total > width {
            continue;
        }
        if ids
            .iter()
            .all(|&i| i >= from && plan.entities[i].place.offset_m == [0., 0.])
        {
            let mut x = -0.5 * total;
            for i in ids {
                let e = &mut plan.entities[i];
                e.place.offset_m[0] = x + e.size()[0] * 0.5;
                x += e.size()[0] + gap;
            }
        } else {
            for &i in ids.iter().filter(|&&i| i >= from) {
                if plan.entities[i].place.offset_m != [0., 0.] {
                    continue;
                }
                let radius = plan.entities[i].size()[0] * 0.5;
                let fits = |x: f32| {
                    ids.iter().filter(|&&j| j < i).all(|&j| {
                        let other = &plan.entities[j];
                        (other.place.offset_m[0] - x).abs()
                            >= radius + other.size()[0] * 0.5 + 0.015
                    })
                };
                let edge = width * 0.5 - radius - 0.015;
                if let Some(x) = [0., -edge, edge].into_iter().find(|x| fits(*x)) {
                    plan.entities[i].place.offset_m[0] = x;
                }
            }
        }
    }
}

fn traverse(text: &str) -> bool {
    slope::requested(text)
        || any(
            text,
            &[
                "从左往右",
                "从右往左",
                "向右走",
                "向左走",
                "往右走",
                "往左走",
                "步行",
                "向右行驶",
                "向左行驶",
                "驶过",
                "走过",
                "走了",
                "走出",
                "走进",
                "进门",
                "向前走",
                "向后走",
                "朝前走",
                "朝镜头走",
                "走向镜头",
                "从后往前",
                "从前往后",
                "向前行驶",
                "向后行驶",
                "从门内出来",
                "从门里出来",
                "行走",
            ],
        )
}

/// Convert a sentence to explicit relations. No numbers are read from saved
/// demo scenes and no user-supplied string is evaluated as a program.
pub fn create(text: &str, id: &str, seed: u64) -> Result<Draft> {
    let text = normalize(text)?;
    let mut p = Intent::empty(id, seed);
    let mut assumptions = Vec::new();
    let duel = paired_fight(&text);
    let crossing = duel
        || (text.contains("横穿") && !slope::requested(&text))
        || any(
            &text,
            &[
                "穿过街",
                "穿过马路",
                "穿过道路",
                "过马路",
                "过街",
                "走到对面",
                "走过斑马线",
                "穿越马路",
                "穿越街",
                "让车先行",
            ],
        );
    let traverse = traverse(&text);
    let street = crossing
        || any(
            &text,
            &[
                "马路",
                "街道",
                "街头",
                "街景",
                "车道",
                "斑马线",
                "酒吧",
                "路边",
                "道路",
            ],
        )
        || (traverse && text.contains('车'));
    p.world.template = if street {
        Template::Street
    } else if any(&text, &["门", "入口", "出口"]) {
        Template::Doorway
    } else {
        Template::Studio
    };
    if street {
        p.world.bar = duel || text.contains("酒吧");
        p.world.door_width_m = 2.06;
        p.world.door_height_m = 2.55;
    }
    if crossing || traverse {
        motion(
            &mut p,
            &text,
            if crossing {
                Story::Crossing
            } else {
                Story::Traverse
            },
            &mut assumptions,
        )?;
    } else {
        configure(&mut p, &text, false, &mut assumptions)?;
        arrange_surface(&mut p, 0);
    }
    if p.entities.is_empty() && p.world.template != Template::Doorway {
        return Err(gap(&text));
    }
    Ok(Draft {
        intent: p,
        assumptions,
    })
}

fn speed_edit(plan: &mut Intent, s: &str, notes: &mut Vec<String>) -> Result<()> {
    let clauses = normalize_clauses(s);
    let parts = clauses
        .split('，')
        .filter(|part| !part.is_empty() && !is_keep(part) && *part != "让")
        .collect::<Vec<_>>();
    if parts.len() != 1
        || nouns(parts[0])
            .iter()
            .any(|m| matches!(m.noun,Noun::Asset(k) if k!=Kind::Car))
        || any(parts[0], &["镜头", "相机", "不要", "别加速"])
    {
        return Err(Issue::new(
            "UNSUPPORTED_EDIT",
            "prompt",
            "过街调速请单独指定车辆，人物与相机须保持不变",
        ));
    }
    let s = parts[0];
    let decrease = any(s, &["慢", "降低", "减速", "减少", "降速"]);
    let scale = if let Some(n) = quantity(s, "%") {
        n * 0.01
    } else {
        0.2
    };
    let factor = quantity(s, "倍").unwrap_or(if decrease { 1. - scale } else { 1. + scale });
    let absolute = quantity(s, "米每秒").or_else(|| {
        s.split_once("每秒")
            .and_then(|(_, tail)| meters(tail))
            .map(f64::from)
    });
    let note = crate::patch::retime(plan, factor, absolute)?;
    notes.push(format!("{note}，人物和相机不变"));
    Ok(())
}

// Keep the existing subject's origin and all unrelated placements when the
// user adds a walk or drive to a static layout. An explicit doorway crossing
// specifies a new start on the opposite side of the threshold.
fn animate_existing(plan: &mut Intent, text: &str, notes: &mut Vec<String>) -> Result<()> {
    let clauses = normalize_clauses(text);
    let moves = clauses
        .split('，')
        .filter(|part| traverse(part))
        .collect::<Vec<_>>();
    let on_slope = slope::requested(&clauses);
    if (moves.len() != 1 && !on_slope)
        || plan
            .sequence
            .as_ref()
            .is_some_and(|seq| seq.story == Story::Crossing)
    {
        return Err(Issue::new(
            "UNSUPPORTED_STORY",
            "prompt",
            "请为当前镜头指定一段直线行走或行驶，过街剧情请单独搭建",
        ));
    }
    let action = moves.first().copied().ok_or_else(|| gap(text))?;
    let targets = nouns(action)
        .into_iter()
        .filter(|m| !matches!(m.noun, Noun::Anchor(_)))
        .collect::<Vec<_>>();
    let id = match &targets[..] {
        [m] => spatial::reference(plan, action, *m)?,
        [] => {
            let kind = if action.contains("行驶") {
                Kind::Car
            } else {
                Kind::Actor
            };
            spatial::reference(
                plan,
                "",
                lex::Mention {
                    start: 0,
                    end: 0,
                    noun: Noun::Asset(kind),
                },
            )?
        }
        _ => {
            return Err(Issue::new(
                "AMBIGUOUS_TARGET",
                "prompt",
                "请为一位人物或一辆车指定行进方向与距离",
            ));
        }
    };
    if !plan
        .entity(&id)
        .is_some_and(|e| matches!(e.kind, Kind::Actor | Kind::Car))
    {
        return Err(Issue::new(
            "UNSUPPORTED_ACTION",
            "prompt",
            "当前只有人物和汽车可沿路径行动",
        ));
    }
    let old = plan.sequence.take();
    timing(plan, &clauses, Story::Traverse, id.clone())?;
    let seq = plan.sequence.as_mut().unwrap();
    if let Some(old) = old {
        if time(text).is_none() {
            seq.duration_s = old.duration_s;
        }
        if quantity(text, "帧").is_none() && quantity(text, "fps").is_none() {
            seq.fps = old.fps;
        }
    }
    let forward = match seq.axis {
        TravelAxis::Horizontal if seq.right_to_left => "left",
        TravelAxis::Horizontal => "right",
        TravelAxis::Forward => "front",
        TravelAxis::Backward => "back",
    };
    let door = any(
        action,
        &["走出", "走进", "进门", "从门内出来", "从门里出来"],
    );
    if door && (plan.world.template != Template::Doorway || seq.distance_m < 1.5) {
        return Err(Issue::new(
            "INVALID_STORY",
            "prompt",
            "穿门需要门口场景和至少 1.5 米行程",
        ));
    }
    let subject = plan.entity_mut(&id)?;
    subject.facing = Some(forward.into());
    if door {
        subject.place = Placement::at("door", Side::Center);
        subject.place.offset_m[1] = if forward == "front" { -1.1 } else { 1.1 };
        notes.push("按穿门要求将起点放在门槛另一侧 1.1 米处".into());
    }
    for part in clauses.split('，').filter(|s| !s.is_empty() && !is_keep(s)) {
        let settings_changed = settings(plan, part);
        if camera_clause(part) {
            camera(plan, part);
        } else if part != action
            && !(on_slope
                && (slope::requested(part)
                    || slope::across(part)
                    || any(part, &["坡度", "折返", "掉头", "转身"])))
            && !settings_changed
            && time(part).is_none()
            && !any(part, &["停下", "停住", "停留", "停顿", "站定", "帧", "fps"])
        {
            return Err(gap(part));
        }
    }
    plan.focus = Some(id);
    Ok(())
}

pub fn edit(base: &Intent, text: &str) -> Result<Draft> {
    let text = normalize(text)?;
    let mut p = base.clone();
    p.revision = base
        .revision
        .checked_add(1)
        .ok_or_else(|| Issue::new("REVISION_LIMIT", "revision", "版本号已用尽"))?;
    let mut assumptions = vec![];
    if paired_fight(&text) {
        add_opponent(&mut p, &mut assumptions)?;
    } else if text.contains("坡度") && !traverse(&text) {
        let Some(slope) = p.sequence.as_mut().and_then(|seq| seq.slope.as_mut()) else {
            return Err(Issue::new(
                "UNSUPPORTED_STORY",
                "sequence.slope",
                "先指定上坡、下坡或翻过坡顶的行走路线",
            ));
        };
        let grade = slope::grade(&text)?.ok_or_else(|| gap(&text))?;
        slope.grade = grade.copysign(slope.grade);
    } else if any(
        &text,
        &[
            "快一",
            "慢一",
            "加速",
            "减速",
            "快些",
            "慢些",
            "车速",
            "开快",
            "开慢",
            "提高速度",
            "提速",
            "降速",
            "快点",
            "慢点",
        ],
    ) {
        speed_edit(&mut p, &text, &mut assumptions)?;
    } else if traverse(&text) {
        animate_existing(&mut p, &text, &mut assumptions)?;
    } else if any(
        &text,
        &[
            "改成静帧",
            "改为静帧",
            "取消动画",
            "去掉动画",
            "取消运镜和动作",
        ],
    ) {
        p.sequence = None;
        p.shot.movement = Movement::Fixed;
    } else {
        configure(&mut p, &text, true, &mut assumptions)?;
        arrange_surface(&mut p, base.entities.len());
    }
    Ok(Draft {
        intent: p,
        assumptions,
    })
}
