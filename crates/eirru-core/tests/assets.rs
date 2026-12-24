use eirru_core::{Asset, Document, Object, Scene, SceneError};
use serde_json::{Value, json};

fn asset() -> Value {
    json!({"schema":"eirru.asset/1","id":"ferry","version":2,"label":"渡船",
        "parameters":{"length":4.0,"roof":true},
        "parts":[{"id":"front","center":[0,0.5,1],"size":[1,1,2]},
                 {"id":"back","center":[0,0.5,-1],"size":[1,1,2],"profile":"cylinder"}],
        "anchors":{"bow":{"position":[0,1,2],"yaw_deg":10}}})
}
fn scene() -> Value {
    json!({"schema":"director.scene/0.3","id":"test","revision":1,"seed":7,
       "objects":[{"kind":"box","id":"pier","center":[-4,1,0],"size":[1,2,1]}],
       "instances":[{"id":"boat","asset":asset(),"at":[1,0,1],"scale":2,"yaw_deg":90},
                    {"id":"distant","asset":asset(),"at":[15,0,-5],"label":"客船"}],
       "camera":{"eye":[1,3,12],"target":[1,1,1],"up":[0,1,0],"fov_y_deg":54,"near":0.05,"far":150},
       "output":{"width":320,"height":180,"pass":"clay"}})
}
fn animated() -> Value {
    let mut v = scene();
    v["schema"] = json!("director.animation/0.3");
    v["timeline"] = json!({"fps":24,"duration_s":2,
        "camera":{"mode":"follow","subject":"boat"},
        "clips":[{"id":"sail","action":"move","target":"boat","start_s":0,"end_s":2,"to":[1,0,5]}]});
    v
}
fn parse(s: &Value) -> Result<Document, SceneError> {
    Document::parse(&serde_json::to_vec(s).unwrap())
}
fn close(a: [f32; 3], b: [f32; 3]) {
    for (v, w) in a.into_iter().zip(b) {
        assert!((v - w).abs() < 0.00001, "{a:?} vs {b:?}");
    }
}
#[test]
fn world_anchors_labels_bounds_and_roundtrip() {
    let blue = Asset::parse(&serde_json::to_vec(&asset()).unwrap()).unwrap();
    close(blue.bounds().size_m, [1., 1., 4.]);
    close(
        blue.align("bow", [5., 2., 1.], 90., 2.).unwrap(),
        [1., 0., 1.],
    );
    assert_eq!(
        blue.align("no-such", [0.; 3], 0., 1.).unwrap_err().code,
        "UNKNOWN_ANCHOR"
    );
    let Document::Still(s) = parse(&scene()).unwrap() else {
        panic!()
    };
    assert_eq!(s.objects().len(), 5);
    assert_eq!(s.loose_objects().len(), 1);
    assert_eq!(s.instances()[0].label(), "渡船");
    assert_eq!(s.instances()[1].label(), "客船");
    assert_eq!(s.objects()[1].id(), "boat.front");
    assert_eq!(s.objects()[4].id(), "distant.back");
    close(s.objects()[1].origin().to_array(), [3., 1., 1.]);
    close(s.objects()[2].origin().to_array(), [-1., 1., 1.]);
    let Object::Box { size, yaw_deg, .. } = s.objects()[1] else {
        panic!()
    };
    assert_eq!(size, [2., 2., 4.]);
    assert_eq!(yaw_deg, Some(90.));
    let a = s.instances()[0].anchors();
    close(a["bow"].position, [5., 2., 1.]);
    assert_eq!(a["bow"].yaw_deg, 100.);
    assert_eq!(json!(s)["objects"].as_array().unwrap().len(), 1);
    let replay = Scene::parse(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(json!(s.objects()), json!(replay.objects()));
}

#[test]
fn movement_camera_and_review_share_one_root_keep_all_physical_parts() {
    let Document::Animated(a) = parse(&animated()).unwrap() else {
        panic!()
    };
    assert_eq!(a.clips().len(), 1);
    close(a.clips()[0].from, [1., 0., 1.]);
    let r = a.review().unwrap();
    assert_eq!(r.camera_subject.as_deref(), Some("boat"));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    for f in 0..48 {
        let s = a.sample_frame(f).unwrap().scene;
        let dz = f as f32 / 12.;
        assert_eq!(s.motions().count(), 1);
        assert_eq!(s.motion(2).unwrap().id, "boat");
        assert!(s.motion(3).is_none() && s.motion(100).is_none());
        close(s.motion(1).unwrap().position, [1., 0., 1. + dz]);
        close(s.camera().eye, [1., 3., 12. + dz]);
        close(
            s.instances()[0].anchors()["bow"].position,
            [5., 2., 1. + dz],
        );
        close(s.objects()[1].origin().to_array(), [3., 1., 1. + dz]);
        close(s.objects()[2].origin().to_array(), [-1., 1., 1. + dz]);
        close(s.objects()[3].origin().to_array(), [15., 0.5, -4.]);
        assert_eq!(s.light_bounds(), a.base().light_bounds());
    }
    assert_eq!(
        a.retime("sail", 2., 1.).unwrap_err().code,
        "RETIME_CONFLICT"
    );
    let mut fixed = animated();
    fixed["timeline"]["camera"] = json!({"mode":"fixed"});
    let Document::Animated(a) = parse(&fixed).unwrap() else {
        panic!()
    };
    let faster = a.retime("sail", 2., 1.).unwrap();
    let Document::Animated(replay) = parse(&json!(faster)).unwrap() else {
        panic!()
    };
    assert_eq!(replay.base().objects().len(), 5);
    assert_eq!(replay.clips()[0].start_s, 0.5);
    close(
        replay.sample_time(1.).unwrap().scene.instances()[0].at,
        [1., 0., 3.],
    );
}

#[test]
fn refuse_ambiguous_geometry_invalid_transforms_and_direct_part_tracks() {
    for (path, value, code) in [
        ("/instances/0/asset/version", json!(0), "INVALID_ASSET"),
        ("/instances/0/asset/id", json!("../p"), "INVALID_ASSET"),
        (
            "/instances/0/asset/parts/1/id",
            json!("front"),
            "INVALID_ASSET",
        ),
        (
            "/instances/0/asset/parts/1/size",
            json!([1, -2, 1]),
            "INVALID_ASSET",
        ),
        ("/instances/0/asset/parts", json!([]), "INVALID_ASSET"),
        ("/instances/0/scale", json!(0), "INVALID_ASSET"),
        ("/instances/0/scale", json!(3e38), "NON_FINITE"),
        ("/instances/1/id", json!("boat"), "DUPLICATE_ID"),
        ("/objects/0/id", json!("boat.back"), "DUPLICATE_ID"),
        ("/objects/0/id", json!("distant"), "DUPLICATE_ID"),
        (
            "/timeline/clips/0/target",
            json!("boat.back"),
            "UNKNOWN_TARGET",
        ),
        (
            "/timeline/camera/subject",
            json!("boat.front"),
            "INVALID_CAMERA_TRACK",
        ),
        (
            "/schema",
            json!("director.animation/0.2"),
            "UNEXPECTED_FIELD",
        ),
    ] {
        let mut data = animated();
        *data.pointer_mut(path).unwrap() = value;
        assert_eq!(parse(&data).unwrap_err().code, code, "{path}");
    }
    let mut data = scene();
    data["instances"][0]["asset"]["command"] = json!("not-allowed");
    assert_eq!(parse(&data).unwrap_err().code, "INVALID_FIELD");
    let parts = (0..4096)
        .map(|i| json!({"id":format!("p{i}"),"center":[0,1,0],"size":[1,1,1]}))
        .collect::<Vec<_>>();
    let mut data = scene();
    data["instances"][0]["asset"]["parts"] = json!(parts);
    assert_eq!(parse(&data).unwrap_err().code, "OBJECT_LIMIT");
}

#[test]
fn every_part_can_obstruct_a_different_subject() {
    let mut v = animated();
    v["instances"][1]["at"] = json!([1, 0, 5]);
    v["instances"][1]["asset"]["parts"][1]["size"] = json!([3, 8, 1]);
    let Document::Animated(a) = parse(&v).unwrap() else {
        panic!()
    };
    let r = a.review().unwrap();
    assert!(
        r.warnings
            .iter()
            .any(|w| w.code == "POSSIBLE_OCCLUSION" && w.by.as_deref() == Some("distant.back"))
    );
    assert!(
        r.warnings
            .iter()
            .all(|w| !w.by.as_deref().unwrap_or_default().starts_with("boat."))
    );
}

fn section_surface() -> Value {
    json!({"rings":[
        [[-0.5,-0.5,-0.5],[0.5,-0.5,-0.5],[0.5,0.5,-0.5],[-0.5,0.5,-0.5]],
        [[-0.2,-0.2,0.5],[0.2,-0.2,0.5],[0.2,0.2,0.5],[-0.2,0.2,0.5]]
    ],"smooth":false})
}

#[test]
fn sections_move_with_their_asset_without_becoming_a_solid_floor() {
    let mut v = animated();
    v["instances"][0]["asset"]["parts"][0]["surface"] = section_surface();
    let Document::Animated(anim) = parse(&v).unwrap() else {
        panic!()
    };
    let first = anim.sample_frame(0).unwrap().scene;
    let later = anim.sample_frame(24).unwrap().scene;
    assert!(first.surface(0).is_none());
    assert!(first.horizontal_support(0));
    assert!(!first.horizontal_support(1));
    let expected = serde_json::from_value(section_surface()).unwrap();
    assert_eq!(first.surface(1), Some(&expected));
    assert!(first.surface(2).is_none());
    assert_ne!(first.objects()[1].origin(), later.objects()[1].origin());
    assert_eq!(first.surface(1), later.surface(1));
    let mut snapshot = json!(first);
    snapshot["schema"] = json!(eirru_core::LAYOUT_SCHEMA);
    let restored = Scene::parse(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
    assert_eq!(restored.surface(1), first.surface(1));
    assert_eq!(restored.objects().len(), first.objects().len());
}

#[test]
fn surfaces_reject_ambiguous_or_unsafe_sections_before_rendering() {
    for (key, value) in [
        ("/rings", json!([])),
        ("/rings/1", json!([[0, 0, 0], [1, 1, 1], [2, 2, 2]])),
        ("/rings/1/0/0", json!(0.6)),
        ("/rings/1/2/2", json!(0.3)),
        ("/rings/1/1", json!([-0.2, -0.2, 0.5])),
        ("/rings/1/2", json!([-0.1, -0.1, 0.5])),
        ("/rings/1", section_surface()["rings"][0].clone()),
    ] {
        let mut data = scene();
        let mut surface = section_surface();
        *surface.pointer_mut(key).unwrap() = value;
        data["instances"][0]["asset"]["parts"][0]["surface"] = surface;
        let error = parse(&data).unwrap_err();
        assert_eq!(error.code, "INVALID_ASSET", "{key}");
        assert!(
            error
                .path
                .starts_with("instances[0].asset.parts[0].surface")
        );
    }
    let mut data = scene();
    data["instances"][0]["asset"]["parts"][1]["surface"] = section_surface();
    assert_eq!(parse(&data).unwrap_err().code, "INVALID_ASSET");
}

fn tetrahedron() -> Value {
    json!({
        "vertices": [[-0.5,-0.5,-0.5],[0.5,-0.5,-0.5],[-0.5,0.5,-0.5],[-0.5,-0.5,0.5]],
        "triangles": [[0,2,1],[0,1,3],[0,3,2],[1,2,3]]
    })
}

#[test]
fn indexed_solids_survive_instancing_animation_and_serialization() {
    let mut data = animated();
    data["instances"][0]["asset"]["parts"][0]["mesh"] = tetrahedron();
    let Document::Animated(anim) = parse(&data).unwrap() else {
        panic!()
    };
    let first = anim.sample_frame(0).unwrap().scene;
    let next = anim.sample_frame(24).unwrap().scene;
    assert!(first.mesh(0).is_none());
    assert_eq!(first.mesh(1).unwrap().triangles().len(), 4);
    assert!(!first.horizontal_support(1));
    assert!(first.surface(1).is_none());
    assert!(first.mesh(2).is_none());
    assert_ne!(first.objects()[1].origin(), next.objects()[1].origin());
    assert_eq!(first.mesh(1), next.mesh(1));
    let Document::Animated(restored) = parse(&json!(anim)).unwrap() else {
        panic!()
    };
    assert_eq!(restored.base().mesh(1), first.mesh(1));
}

#[test]
fn reject_malformed_or_conflicting_indexed_solids() {
    for (path, value) in [
        ("/vertices", json!([])),
        ("/vertices/0/0", json!(0.51)),
        ("/vertices/1", json!([-0.5, -0.5, -0.5])),
        ("/triangles/0", json!([0, 2, 4])),
        ("/triangles/0", json!([0, 1, 1])),
        ("/triangles/0", json!([0, 1, 2])),
        (
            "/triangles",
            json!([[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]),
        ),
        (
            "/triangles",
            json!([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3], [0, 2, 1]]),
        ),
    ] {
        let mut data = scene();
        let mut mesh = tetrahedron();
        *mesh.pointer_mut(path).unwrap() = value;
        data["instances"][0]["asset"]["parts"][0]["mesh"] = mesh;
        let error = parse(&data).unwrap_err();
        assert_eq!(error.code, "INVALID_ASSET");
        assert!(error.path.starts_with("instances[0].asset.parts[0].mesh"));
    }
    for (field, value) in [("profile", json!("sphere")), ("surface", section_surface())] {
        let mut data = scene();
        let part = &mut data["instances"][0]["asset"]["parts"][0];
        part["mesh"] = tetrahedron();
        part[field] = value;
        assert_eq!(parse(&data).unwrap_err().code, "INVALID_ASSET");
    }
}
