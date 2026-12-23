use eirru_core::Document;
use eirru_direct::{Intent, Kind, Side, Solved, create, edit, solve};
use serde_json::{Value, json};

fn make(text: &str) -> (Intent, Solved) {
    let mut intent = create(text, "test", 41)
        .unwrap_or_else(|e| panic!("{text}: {e:?}"))
        .intent;
    let solved = solve(&mut intent).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    (intent, solved)
}
fn item<'a>(data: &'a Solved, id: &str) -> &'a Value {
    data.layout["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
}
fn x(data: &Solved, id: &str) -> f64 {
    item(data, id)["position"][0].as_f64().unwrap()
}

const CHAIR: &str = "在门左边放一把椅子，让人物面向它";
const STREET: &str = "一个男人走出酒吧，在路边让一辆从左往右驶过的车先行，然后穿过街道。摄影机从背后跟拍，八秒，一个连续镜头。";

#[test]
fn door_and_camera_stay_put_when_chair_moves() {
    let (a, before) = make(CHAIR);
    let mut next = edit(&a, "把椅子挪到右边，其他保持不变").unwrap().intent;
    let after = solve(&mut next).unwrap();
    assert!(x(&before, "chair") < 0. && x(&after, "chair") > 0.);
    assert_eq!(before.scene["camera"], after.scene["camera"]);
    assert_eq!(
        item(&before, "actor")["position"],
        item(&after, "actor")["position"]
    );
    assert!(item(&before, "actor")["forward"][0].as_f64().unwrap() < 0.);
    assert!(item(&after, "actor")["forward"][0].as_f64().unwrap() > 0.);
    assert_eq!(next.revision, 2);
    for (l, r) in before.scene["objects"]
        .as_array()
        .unwrap()
        .iter()
        .zip(after.scene["objects"].as_array().unwrap())
    {
        let id = l["id"].as_str().unwrap();
        if !id.starts_with("chair.") && id != "actor" {
            assert_eq!(l, r);
        }
    }
}

#[test]
fn distance_units_and_relative_edits() {
    let (a, s) = make("在门的左侧八十厘米摆一把木椅，门口站一位身高一米七五的女士看向椅子");
    let (_, other) = make("椅子放在门左侧0.8米，让人物面向它");
    assert_eq!(x(&s, "chair"), x(&other, "chair"));
    assert!((x(&s, "chair") + 1.855).abs() < 1e-4);
    assert!((a.entity("actor").unwrap().size()[1] - 1.75).abs() < 1e-4);
    let mut p = edit(&a, "把它往左挪半米").unwrap().intent;
    let moved = solve(&mut p).unwrap();
    assert!((x(&moved, "chair") - x(&s, "chair") + 0.5).abs() < 1e-5);
}

#[test]
fn tabletop_and_look_target_follow_a_changed_dependency() {
    let (a, s) = make("门的右侧放一张书桌，桌上摆一盏台灯，门左边放一盆绿植，让人物面向台灯");
    assert_eq!(x(&s, "table"), x(&s, "lamp"));
    assert_eq!(
        item(&s, "table")["anchors"]["top"],
        item(&s, "lamp")["position"]
    );
    let mut p = edit(&a, "把桌子向右移30厘米，其他不变").unwrap().intent;
    let moved = solve(&mut p).unwrap();
    for name in ["table", "lamp"] {
        assert!((x(&moved, name) - x(&s, name) - 0.3).abs() < 1e-5);
    }
    assert_eq!(item(&moved, "plant"), item(&s, "plant"));
    assert_eq!(s.scene["camera"], moved.scene["camera"]);
}

#[test]
fn duplicated_kinds_require_disambiguation() {
    let (a, s) = make("门两侧各放一把椅子，一名男子站在门前");
    assert!(x(&s, "chair") < 0. && x(&s, "chair_2") > 0.);
    assert_eq!(
        edit(&a, "把椅子右移半米").unwrap_err().code,
        "AMBIGUOUS_TARGET"
    );
    let mut p = edit(&a, "把第二把椅子往右移二十厘米").unwrap().intent;
    let moved = solve(&mut p).unwrap();
    assert_eq!(x(&moved, "chair"), x(&s, "chair"));
    assert!((x(&moved, "chair_2") - x(&s, "chair_2") - 0.2).abs() < 1e-5);
}

#[test]
fn cycle_missing_object_overlap_and_blocked_exit_rejected() {
    let (a, _) = make(CHAIR);
    for (id, reference, side, code) in [
        ("chair", "chair", Side::Left, "RELATION_CYCLE"),
        ("actor", "absent", Side::Front, "UNKNOWN_TARGET"),
        ("chair", "door", Side::Center, "BLOCKED_EXIT"),
        ("chair", "actor", Side::Center, "INVALID_FACING"),
    ] {
        let mut p = a.clone();
        p.entity_mut(id).unwrap().place = eirru_direct::Placement::at(reference, side);
        assert_eq!(solve(&mut p).unwrap_err().code, code);
    }
    let mut p = a.clone();
    let placement = p.entity("chair").unwrap().place.clone();
    p.add(Kind::Stool, placement).unwrap();
    assert_eq!(solve(&mut p).unwrap_err().code, "COLLISION");
    assert_eq!(
        create("让一个人坐在椅子上", "a", 1).unwrap_err().code,
        "UNSUPPORTED_ACTION"
    );
    assert!(create("在门边放一艘宇宙飞船", "a", 1).is_err());
}

fn movie(s: &Solved) -> Box<eirru_core::Animation> {
    match Document::parse(&serde_json::to_vec(&s.scene).unwrap()).unwrap() {
        Document::Animated(a) => a,
        _ => panic!("required animation"),
    }
}

#[test]
fn street_and_followup_keep_the_event_and_actors() {
    let (p, s) = make(STREET);
    let a = movie(&s);
    assert_eq!(a.frame_count(), 192);
    assert_eq!(s.validation["warnings"], json!([]));
    let mut updated = edit(&p, "车开快一点，其他都不变").unwrap().intent;
    let b = movie(&solve(&mut updated).unwrap());
    for i in 0..192 {
        let x = a.sample_frame(i).unwrap();
        let y = b.sample_frame(i).unwrap();
        assert_eq!(json!(x.scene.camera()), json!(y.scene.camera()));
        assert_eq!(
            json!(x.scene.motions().find(|m| m.id == "actor")),
            json!(y.scene.motions().find(|m| m.id == "actor"))
        );
    }
    let s = b.sample_time(2.8).unwrap();
    let car = s.scene.motions().find(|m| m.id == "car").unwrap();
    assert!(car.position[0].abs() < 1e-5);
    assert!((car.speed_m_s - 9.6).abs() < 1e-5);
}

#[test]
fn novel_shots_change_width_direction_timing_and_view() {
    let (_, s) = make("一个行人在路口等汽车从右往左开过，再穿过马路，路宽七米，背后跟拍十秒，30帧");
    let a = movie(&s);
    assert_eq!(a.frame_count(), 300);
    let finish = a.sample_time(10.).unwrap();
    assert!(
        (finish
            .scene
            .motions()
            .find(|m| m.id == "actor")
            .unwrap()
            .position[2]
            + 7.3)
            .abs()
            < 1e-5
    );
    assert!(
        a.sample_time(3.)
            .unwrap()
            .scene
            .motions()
            .find(|m| m.id == "car")
            .unwrap()
            .position[0]
            > 0.
    );
    let (_, s) = make("一名女子从左往右步行三米，侧面跟拍，四秒");
    assert_eq!(movie(&s).frame_count(), 96);
    let (_, s) = make("一个人站在中间，镜头环绕九十度，五秒");
    assert_eq!(movie(&s).frame_count(), 120);
}

#[test]
fn direction_and_reference_are_independent_of_gender_words() {
    let (plan, before) =
        make("一扇门，门口站一位女士，门左侧摆一把木椅，门右侧放一盏落地灯，让她看向椅子");
    assert_eq!(item(&before, "actor")["facing"], "chair");
    let mut updated = edit(&plan, "让她面向台灯").unwrap().intent;
    let after = solve(&mut updated).unwrap();
    assert_eq!(item(&after, "actor")["facing"], "lamp");
    assert_eq!(item(&after, "lamp"), item(&before, "lamp"));
    let (_, implicit) = make("一个人站在门前，望向门右侧的一把椅子");
    assert_eq!(item(&implicit, "actor")["facing"], "chair");
    assert!(x(&implicit, "chair") > 0.);
}

#[test]
fn screen_left_and_subject_left_are_different_constraints() {
    let (_, local) = make("人物站在房间中央，镜头从右前拍，人物面向镜头，他左手边放一把椅子");
    let (_, screen) = make("人物站在房间中央，镜头从右前拍，人物面向镜头，画面左边放一把椅子");
    assert!(x(&local, "chair") > 0.);
    assert!(x(&screen, "chair") < 0.);
    assert_eq!(item(&local, "chair")["place"]["space"], "local");
    assert_eq!(item(&screen, "chair")["place"]["space"], "screen");
    assert!(item(&screen, "chair")["center_px"][0].as_f64().unwrap() < 640.);
    let mut cyclic = create("一个人在房间中心，左手边一把椅子，人物看向椅子", "x", 42)
        .unwrap()
        .intent;
    assert_eq!(solve(&mut cyclic).unwrap_err().code, "RELATION_CYCLE");
}

#[test]
fn studio_furniture_pairs_and_tabletops_obey_counts_and_dimensions() {
    let (p, s) = make("在门两侧各放两把椅子，门口站一个人");
    assert_eq!(
        p.entities.iter().filter(|e| e.kind == Kind::Chair).count(),
        4
    );
    assert!(x(&s, "chair_3") < x(&s, "chair") && x(&s, "chair_4") > x(&s, "chair_2"));
    let (_, s) = make("门左侧一把椅子，门右侧一把椅子，人物面朝左边那把椅子");
    assert_eq!(item(&s, "actor")["facing"], "chair");
    let (_, s) = make("一张桌子放在中间，桌面摆两盆绿植，左边一盏灯");
    assert!(x(&s, "plant") < 0. && x(&s, "plant_2") > 0.);
    let (plan, s) = make("沙发前摆茶几，茶几上摆一盏台灯和一个小盒子，左边放一盆绿植");
    assert_eq!(
        item(&s, "lamp")["position"][1],
        item(&s, "table")["anchors"]["top"][1]
    );
    let mut invalid = plan.clone();
    invalid.entity_mut("box").unwrap().place.offset_m[0] = 0.8;
    assert_eq!(solve(&mut invalid).unwrap_err().code, "NO_SUPPORT");
    let (_, s) = make("房间中央摆一张床，左右各摆一个床头柜");
    assert!(x(&s, "cabinet") < 0. && x(&s, "cabinet_2") > 0.);
}

#[test]
fn camera_truck_and_orbit_do_not_move_the_previous_prop() {
    let (base, s) = make("门左侧有一把椅子，竖屏9:16");
    assert_eq!(base.resolution, [720, 1280]);
    let mut next = edit(&base, "镜头向右移动半米").unwrap().intent;
    let shifted = solve(&mut next).unwrap();
    for key in ["eye", "target"] {
        let x = |v: &Solved| v.scene["camera"][key][0].as_f64().unwrap();
        assert!((x(&shifted) - x(&s) - 0.5).abs() < 1e-5);
    }
    assert_eq!(s.scene["objects"], shifted.scene["objects"]);
    assert_eq!(
        edit(&base, "镜头随便挪一下").unwrap_err().code,
        "UNSUPPORTED_SHOT"
    );
    let (_, orbit) = make("一把椅子在门左侧，镜头环绕九十度，五秒");
    assert_eq!(movie(&orbit).frame_count(), 120);
    assert_eq!(orbit.scene["timeline"]["camera"]["mode"], "orbit");
    let (_, rear) = make("人物站在门外，镜头从背后拍摄");
    assert!(rear.scene["camera"]["eye"][2].as_f64().unwrap() < 0.);
}

#[test]
fn travel_segments_check_door_height_path_clearance_and_hold() {
    let (_, s) = make("一个人从门里走出来，门左边放一把靠背椅，停留一秒，固定镜头，五秒");
    let a = movie(&s);
    let z = |t: f64| {
        a.sample_time(t)
            .unwrap()
            .scene
            .motions()
            .find(|m| m.id == "actor")
            .unwrap()
            .position[2]
    };
    assert!(z(0.) < 0. && z(2.) > 0.);
    assert_eq!(z(4.), z(5.));
    for prompt in [
        "门前放一把椅子，人物走出门",
        "身高两米一的男人走出门，门高2米",
    ] {
        let mut plan = create(prompt, "walk", 7).unwrap().intent;
        assert_eq!(solve(&mut plan).unwrap_err().code, "PATH_BLOCKED");
    }
    let (_, reverse) = make("一个人从右边走到左边，持续四秒");
    let start = movie(&reverse).sample_frame(0).unwrap();
    assert!(start.scene.motions().next().unwrap().position[0] > 0.);
}

#[test]
fn generic_motion_limits_and_cues_are_explicit() {
    for (text, code) in [
        ("", "INVALID_PROMPT"),
        ("一个人在飞船旁站着", "UNSUPPORTED_ASSET"),
        ("骑车过马路", "UNSUPPORTED_ACTION"),
        ("放十七把椅子", "INVALID_COUNT"),
        ("人物站着，镜头跟拍，60秒，121帧", "INVALID_FPS"),
    ] {
        assert_eq!(create(text, "x", 0).unwrap_err().code, code, "{text}");
    }
    let (base, _) = make(STREET);
    assert_eq!(
        edit(&base, "让人物走快一点").unwrap_err().code,
        "UNSUPPORTED_EDIT"
    );
    assert_eq!(
        edit(&base, "把车速降低100%").unwrap_err().code,
        "INVALID_FACTOR"
    );
    let mut slower = edit(&base, "车速改为每秒三米").unwrap().intent;
    assert_eq!(solve(&mut slower).unwrap_err().code, "TIME_CONFLICT");
    let mut faster = edit(&base, "让车提速25%，相机保持不变").unwrap().intent;
    let speed = movie(&solve(&mut faster).unwrap())
        .sample_time(2.8)
        .unwrap();
    assert_eq!(
        speed
            .scene
            .motions()
            .find(|m| m.id == "car")
            .unwrap()
            .speed_m_s,
        10.
    );
}

#[test]
fn every_asset_compiles_and_legacy_inputs_keep_strict_fields() {
    for kind in Kind::ALL {
        let mut p = Intent::empty("asset", 7);
        p.world.template = eirru_direct::Template::Studio;
        let id = p.add(kind, Default::default()).unwrap();
        p.entity_mut(&id).unwrap().facing = Some("right".into());
        let solved = solve(&mut p).unwrap();
        assert_eq!(item(&solved, &id)["kind"], kind.id());
        assert!(solved.layout["primitive_count"].as_u64().unwrap() > 2);
        let bytes = serde_json::to_vec(&p).unwrap();
        let mut restored = Intent::parse(&bytes).unwrap();
        assert_eq!(solve(&mut restored).unwrap().scene, solved.scene);
    }
    let (_, s) = make("一盆绿植");
    let mut scene = s.scene;
    scene["schema"] = json!(eirru_core::SCHEMA);
    for o in scene["objects"].as_array_mut().unwrap() {
        o.as_object_mut().unwrap().remove("tone");
    }
    assert!(Document::parse(&serde_json::to_vec(&scene).unwrap()).is_err());
}
