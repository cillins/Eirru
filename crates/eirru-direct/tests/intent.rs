use eirru_core::Document;
use eirru_direct::{Intent, Kind, Side, Solved, parse_changes, patch, solve};
use serde_json::{Value, json};

fn parse(mut input: Value) -> Intent {
    input["schema"] = json!(eirru_direct::INTENT_SCHEMA);
    input["id"] = json!("test");
    Intent::parse(&serde_json::to_vec(&input).unwrap()).unwrap()
}

fn make(input: Value) -> (Intent, Solved) {
    let mut intent = parse(input);
    let solved = solve(&mut intent).unwrap();
    (intent, solved)
}

fn change(base: &Intent, op: Value) -> eirru_direct::Result<Intent> {
    let steps = parse_changes(&serde_json::to_vec(&[op]).unwrap())?;
    Ok(patch(base, &steps)?.intent)
}

fn retime(factor: f64) -> Value {
    json!({"op":"retime","id":"drive","keep_event":"cross_center","speed_factor":factor})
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

fn doorway() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/language/doorway.intent.json"
    ))
    .unwrap()
}
fn street() -> Value {
    serde_json::from_str(include_str!(
        "../../../examples/language/street.intent.json"
    ))
    .unwrap()
}

#[test]
fn door_and_camera_stay_put_when_chair_moves() {
    let (a, before) = make(doorway());
    let mut next = change(
        &a,
        json!({"op":"place","id":"chair","place":{"anchor":"door","side":"right"}}),
    )
    .unwrap();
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
    let (a, s) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left","gap_m":0.8}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"size_m":[0.6416667,1.75,0.3888889],"facing":"chair"}
        ]
    }));
    let (_, other) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left","gap_m":0.8}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"chair"}
        ]
    }));
    assert_eq!(x(&s, "chair"), x(&other, "chair"));
    assert!((x(&s, "chair") + 1.855).abs() < 1e-4);
    assert!((a.entity("actor").unwrap().size()[1] - 1.75).abs() < 1e-4);
    let mut p = change(&a, json!({"op":"move","id":"chair","offset_m":[-0.5,0]})).unwrap();
    let moved = solve(&mut p).unwrap();
    assert!((x(&moved, "chair") - x(&s, "chair") + 0.5).abs() < 1e-5);
}

#[test]
fn tabletop_and_look_target_follow_a_changed_dependency() {
    let (a, s) = make(json!({
        "entities": [
            {"id":"table","kind":"table","place":{"anchor":"door","side":"right"}},
            {"id":"lamp","kind":"lamp","place":{"anchor":"table","side":"on"},"size_m":[0.27,0.45,0.27]},
            {"id":"plant","kind":"plant","place":{"anchor":"door","side":"left"}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"lamp"}
        ]
    }));
    assert_eq!(x(&s, "table"), x(&s, "lamp"));
    assert_eq!(
        item(&s, "table")["anchors"]["top"],
        item(&s, "lamp")["position"]
    );
    let mut p = change(&a, json!({"op":"move","id":"table","offset_m":[0.3,0]})).unwrap();
    let moved = solve(&mut p).unwrap();
    for name in ["table", "lamp"] {
        assert!((x(&moved, name) - x(&s, name) - 0.3).abs() < 1e-5);
    }
    assert_eq!(item(&moved, "plant"), item(&s, "plant"));
    assert_eq!(s.scene["camera"], moved.scene["camera"]);
}

#[test]
fn duplicated_kinds_are_addressed_by_stable_ids() {
    let (a, s) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}},
            {"id":"chair_2","kind":"chair","place":{"anchor":"door","side":"right"}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"}}
        ]
    }));
    assert!(x(&s, "chair") < 0. && x(&s, "chair_2") > 0.);
    assert_eq!(
        change(&a, json!({"op":"move","id":"missing","offset_m":[0.5,0]}))
            .unwrap_err()
            .code,
        "UNKNOWN_TARGET"
    );
    let mut p = change(&a, json!({"op":"move","id":"chair_2","offset_m":[0.2,0]})).unwrap();
    let moved = solve(&mut p).unwrap();
    assert_eq!(x(&moved, "chair"), x(&s, "chair"));
    assert!((x(&moved, "chair_2") - x(&s, "chair_2") - 0.2).abs() < 1e-5);
}

#[test]
fn cycle_missing_object_overlap_and_blocked_exit_rejected() {
    let (a, _) = make(doorway());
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
    let mut invalid = doorway();
    invalid["entities"][0]["kind"] = json!("spaceship");
    assert_eq!(
        Intent::parse(&serde_json::to_vec(&invalid).unwrap())
            .unwrap_err()
            .code,
        "INVALID_INTENT"
    );
}

fn movie(s: &Solved) -> Box<eirru_core::Animation> {
    match Document::parse(&serde_json::to_vec(&s.scene).unwrap()).unwrap() {
        Document::Animated(a) => a,
        _ => panic!("required animation"),
    }
}

#[test]
fn street_and_followup_keep_the_event_and_actors() {
    let (p, s) = make(street());
    let a = movie(&s);
    assert_eq!(a.frame_count(), 192);
    assert_eq!(s.validation["warnings"], json!([]));
    let mut updated = change(&p, retime(1.2)).unwrap();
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
    let (_, s) = make(json!({
        "world": {"template":"street","door_width_m":2.06,"door_height_m":2.55,"road_width_m":7.0},
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"exit"},"facing":"back"},
            {"id":"car","kind":"car","place":{"anchor":"road","offset_m":[12.0,0.0]},"facing":"left"}
        ],
        "shot": {"view":"behind","movement":"follow"},
        "sequence": {"story":"crossing","subject":"actor","duration_s":10.0,"fps":30,"right_to_left":true}
    }));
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
    let (_, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"center","offset_m":[-1.5,0.0]},"facing":"right"}
        ],
        "shot": {"view":"front","movement":"follow"},
        "sequence": {"story":"traverse","subject":"actor","duration_s":4.0,"fps":24,"distance_m":3.0}
    }));
    assert_eq!(movie(&s).frame_count(), 96);
    let (_, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"actor","kind":"actor"}
        ],
        "shot": {"view":"front","movement":"orbit","orbit_deg":90.0},
        "sequence": {"story":"hold","subject":"actor","duration_s":5.0,"fps":24}
    }));
    assert_eq!(movie(&s).frame_count(), 120);
}

#[test]
fn changing_facing_retargets_the_actor_only() {
    let (plan, before) = make(json!({
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"chair"},
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}},
            {"id":"lamp","kind":"lamp","place":{"anchor":"door","side":"right"}}
        ]
    }));
    assert_eq!(item(&before, "actor")["facing"], "chair");
    let mut updated = change(&plan, json!({"op":"face","id":"actor","target":"lamp"})).unwrap();
    let after = solve(&mut updated).unwrap();
    assert_eq!(item(&after, "actor")["facing"], "lamp");
    assert_eq!(item(&after, "lamp"), item(&before, "lamp"));
    let (_, implicit) = make(json!({
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"chair"},
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"right"}}
        ]
    }));
    assert_eq!(item(&implicit, "actor")["facing"], "chair");
    assert!(x(&implicit, "chair") > 0.);
}

#[test]
fn screen_left_and_subject_left_are_different_constraints() {
    let (_, local) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"actor","kind":"actor","facing":"camera"},
            {"id":"chair","kind":"chair","place":{"anchor":"actor","side":"left","space":"local"}}
        ],
        "shot": {"view":"right","movement":"fixed"}
    }));
    let (_, screen) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"actor","kind":"actor","facing":"camera"},
            {"id":"chair","kind":"chair","place":{"anchor":"center","side":"left","space":"screen"}}
        ],
        "shot": {"view":"right","movement":"fixed"}
    }));
    assert!(x(&local, "chair") > 0.);
    assert!(x(&screen, "chair") < 0.);
    assert_eq!(item(&local, "chair")["place"]["space"], "local");
    assert_eq!(item(&screen, "chair")["place"]["space"], "screen");
    assert!(item(&screen, "chair")["center_px"][0].as_f64().unwrap() < 640.);
    let mut cyclic = parse(json!({"world":{"template":"studio"},"entities":[
        {"id":"actor","kind":"actor","facing":"chair"},
        {"id":"chair","kind":"chair","place":{"anchor":"actor","side":"left","space":"local"}}
    ]}));
    assert_eq!(solve(&mut cyclic).unwrap_err().code, "RELATION_CYCLE");
}

#[test]
fn studio_furniture_pairs_and_tabletops_obey_counts_and_dimensions() {
    let (p, s) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}},
            {"id":"chair_2","kind":"chair","place":{"anchor":"door","side":"right"}},
            {"id":"chair_3","kind":"chair","place":{"anchor":"door","side":"left","gap_m":1.21}},
            {"id":"chair_4","kind":"chair","place":{"anchor":"door","side":"right","gap_m":1.21}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"}}
        ]
    }));
    assert_eq!(
        p.entities.iter().filter(|e| e.kind == Kind::Chair).count(),
        4
    );
    assert!(x(&s, "chair_3") < x(&s, "chair") && x(&s, "chair_4") > x(&s, "chair_2"));
    let (_, s) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}},
            {"id":"chair_2","kind":"chair","place":{"anchor":"door","side":"right"}},
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"},"facing":"chair"}
        ]
    }));
    assert_eq!(item(&s, "actor")["facing"], "chair");
    let (_, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"table","kind":"table"},
            {"id":"plant","kind":"plant","place":{"anchor":"table","side":"on","offset_m":[-0.21,0.0]}},
            {"id":"plant_2","kind":"plant","place":{"anchor":"table","side":"on","offset_m":[0.21,0.0]}},
            {"id":"lamp","kind":"lamp","place":{"anchor":"table","side":"left"}}
        ]
    }));
    assert!(x(&s, "plant") < 0. && x(&s, "plant_2") > 0.);
    let (plan, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"sofa","kind":"sofa"},
            {"id":"table","kind":"table","place":{"anchor":"sofa","side":"front"},"size_m":[1.06,0.43,0.64]},
            {"id":"lamp","kind":"lamp","place":{"anchor":"table","side":"on","offset_m":[-0.16999997,0.0]},"size_m":[0.27,0.45,0.27]},
            {"id":"box","kind":"box","place":{"anchor":"table","side":"on","offset_m":[0.17500004,0.0]},"size_m":[0.26,0.22,0.26]},
            {"id":"plant","kind":"plant","place":{"anchor":"sofa","side":"left"}}
        ]
    }));
    assert_eq!(
        item(&s, "lamp")["position"][1],
        item(&s, "table")["anchors"]["top"][1]
    );
    let mut invalid = plan.clone();
    invalid.entity_mut("box").unwrap().place.offset_m[0] = 0.8;
    assert_eq!(solve(&mut invalid).unwrap_err().code, "NO_SUPPORT");
    let (_, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"bed","kind":"bed"},
            {"id":"cabinet","kind":"cabinet","place":{"anchor":"bed","side":"left"},"size_m":[0.51,0.6,0.42]},
            {"id":"cabinet_2","kind":"cabinet","place":{"anchor":"bed","side":"right"},"size_m":[0.51,0.6,0.42]}
        ]
    }));
    assert!(x(&s, "cabinet") < 0. && x(&s, "cabinet_2") > 0.);
}

#[test]
fn camera_truck_and_orbit_do_not_move_the_previous_prop() {
    let (base, s) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}}
        ],
        "resolution": [720,1280]
    }));
    assert_eq!(base.resolution, [720, 1280]);
    let mut shot = json!(base.shot);
    for key in ["eye", "target"] {
        let x = shot["camera"][key][0].as_f64().unwrap();
        shot["camera"][key][0] = json!(x + 0.5);
    }
    let mut next = change(&base, json!({"op":"shot","shot":shot})).unwrap();
    let shifted = solve(&mut next).unwrap();
    for key in ["eye", "target"] {
        let x = |v: &Solved| v.scene["camera"][key][0].as_f64().unwrap();
        assert!((x(&shifted) - x(&s) - 0.5).abs() < 1e-5);
    }
    assert_eq!(s.scene["objects"], shifted.scene["objects"]);
    assert_eq!(
        change(&base, json!({"op":"shot","shot":{"movement":"unknown"}}))
            .unwrap_err()
            .code,
        "INVALID_CHANGE"
    );
    let (_, orbit) = make(json!({
        "entities": [
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}}
        ],
        "shot": {"view":"front","movement":"orbit","orbit_deg":90.0},
        "sequence": {"story":"hold","subject":"chair","duration_s":5.0,"fps":24}
    }));
    assert_eq!(movie(&orbit).frame_count(), 120);
    assert_eq!(orbit.scene["timeline"]["camera"]["mode"], "orbit");
    let (_, rear) = make(json!({
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"door","side":"front"}}
        ],
        "shot": {"view":"behind","movement":"fixed"}
    }));
    assert!(rear.scene["camera"]["eye"][2].as_f64().unwrap() < 0.);
}

#[test]
fn travel_segments_check_door_height_path_clearance_and_hold() {
    let (_, s) = make(json!({
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"door","offset_m":[0.0,-1.1]},"facing":"front"},
            {"id":"chair","kind":"chair","place":{"anchor":"door","side":"left"}}
        ],
        "sequence": {"story":"traverse","subject":"actor","duration_s":5.0,"fps":24,"distance_m":3.0,"axis":"forward","stop_s":1.0}
    }));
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
    let through: Value = serde_json::from_str(include_str!(
        "../../../examples/language/through.intent.json"
    ))
    .unwrap();
    let mut blocked = through.clone();
    blocked["entities"][1]["place"]["side"] = json!("front");
    let mut low = through;
    low["entities"][0]["size_m"] = json!([0.77, 2.1, 0.46666667]);
    low["world"]["door_height_m"] = json!(2.);
    for mut plan in [parse(blocked), parse(low)] {
        assert_eq!(solve(&mut plan).unwrap_err().code, "PATH_BLOCKED");
    }
    let (_, reverse) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"actor","kind":"actor","place":{"anchor":"center","offset_m":[2.0,0.0]},"facing":"left"}
        ],
        "sequence": {"story":"traverse","subject":"actor","duration_s":4.0,"fps":24,"right_to_left":true}
    }));
    let start = movie(&reverse).sample_frame(0).unwrap();
    assert!(start.scene.motions().next().unwrap().position[0] > 0.);
}

#[test]
fn generic_motion_limits_and_cues_are_explicit() {
    for bytes in [
        b"".as_slice(),
        "门左放椅子".as_bytes(),
        br#"{"text":"scene"}"#,
    ] {
        assert_eq!(Intent::parse(bytes).unwrap_err().code, "INVALID_INTENT");
    }
    let (base, _) = make(street());
    let mut invalid = base.clone();
    invalid.sequence.as_mut().unwrap().fps = 121;
    assert!(solve(&mut invalid).is_err());
    assert_eq!(
        change(
            &base,
            json!({"op":"retime","id":"walk","keep_event":"cross_center","speed_factor":1.2})
        )
        .unwrap_err()
        .code,
        "UNKNOWN_CLIP"
    );
    assert_eq!(
        change(&base, retime(0.)).unwrap_err().code,
        "INVALID_FACTOR"
    );
    let mut slower = change(&base, retime(3. / 8.)).unwrap();
    assert_eq!(solve(&mut slower).unwrap_err().code, "TIME_CONFLICT");
    let mut faster = change(&base, retime(1.25)).unwrap();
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
    let (_, s) = make(json!({
        "world": {"template":"studio"},
        "entities": [
            {"id":"plant","kind":"plant"}
        ]
    }));
    let mut scene = s.scene;
    scene["schema"] = json!(eirru_core::SCHEMA);
    for o in scene["objects"].as_array_mut().unwrap() {
        o.as_object_mut().unwrap().remove("tone");
    }
    assert!(Document::parse(&serde_json::to_vec(&scene).unwrap()).is_err());
}
