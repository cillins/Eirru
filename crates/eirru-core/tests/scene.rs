use eirru_core::{MAX_INPUT_BYTES, MAX_OBJECTS, Object, Scene};
use glam::Vec3;
use serde_json::{Value, json};

const DOOR: &[u8] = include_bytes!("../../../examples/doorway.json");

fn sample() -> Value {
    serde_json::from_slice(DOOR).unwrap()
}

fn parse(value: &Value) -> Scene {
    Scene::parse(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn near(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} expected {expected} ±{tolerance}"
    );
}

#[test]
fn scene_round_trips_and_matches_doorway_dimensions() {
    let scene = Scene::parse(DOOR).unwrap();
    let copy = Scene::parse(&serde_json::to_vec(&scene).unwrap()).unwrap();
    assert_eq!(copy.projections(), scene.projections());
    assert_eq!(
        (scene.id(), scene.revision(), scene.seed()),
        ("doorway", 1, 42)
    );
    let bounds = |name| {
        let Object::Box { center, size, .. } =
            scene.objects().iter().find(|o| o.id() == name).unwrap()
        else {
            panic!("expected a box")
        };
        let c = Vec3::from(*center);
        let half = Vec3::from(*size) * 0.5;
        (c - half, c + half)
    };
    near(bounds("floor").1.y, 0.0, 1e-5);
    near(bounds("wall_l").1.x, -0.8, 1e-5);
    near(bounds("wall_r").0.x, 0.8, 1e-5);
    near(bounds("lintel").0.y, 2.2, 1e-5);
    assert_eq!((scene.output().width, scene.output().height), (1280, 720));
}

#[test]
fn doorway_landmarks_and_lateral_motion() {
    let mut data = sample();
    let first = parse(&data);
    data["objects"][4]["feet"][0] = json!(0.5);
    let second = parse(&data);
    assert_eq!(first.view_projection(), second.view_projection());
    let [a, b] = [&first, &second].map(|s| s.projections().remove(0));
    assert!(a.in_frame && b.in_frame);
    let head = a.head_px.unwrap();
    let feet = a.feet_px.unwrap();
    near(head[0], 640.0, 0.001);
    near(feet[0], 640.0, 0.001);
    near(feet[1] - head[1], 393.0, 1.0);
    near(a.height_px.unwrap(), 393.0, 1.0);
    near(b.head_px.unwrap()[0] - head[0], 110.0, 2.0);
    near(b.feet_px.unwrap()[0] - feet[0], 110.0, 2.0);
    assert_eq!(a.height_px, b.height_px);
    println!("base = {a:?}\nshifted = {b:?}");
}

#[test]
fn right_handed_webgpu_clip_range() {
    let mut data = sample();
    data["camera"]["eye"] = json!([0, 0, 0]);
    data["camera"]["target"] = json!([0, 0, -1]);
    let scene = parse(&data);
    let matrix = scene.view_projection();
    near(matrix.project_point3(Vec3::NEG_Z * 0.05).z, 0.0, 1e-5);
    near(matrix.project_point3(Vec3::NEG_Z * 100.0).z, 1.0, 1e-5);
    assert!(matrix.project_point3(Vec3::new(1.0, 1.0, -3.0)).x > 0.0);
    let p = scene.projections().remove(0);
    assert_eq!(p.head_px, None);
    assert_eq!(p.feet_px, None);
    assert!(!p.in_frame);
}

#[test]
fn independent_of_ids_order_and_object_count() {
    let mut data = sample();
    data["id"] = json!("另一个场景");
    data["objects"] = json!([]);
    assert!(parse(&data).projections().is_empty());
    data["objects"] = json!([
        {"id":"b","kind":"mannequin","feet":[4,0,1],"forward":[-1,0,0],"height":0.8},
        {"id":"a","kind":"mannequin","feet":[0,0,1],"forward":[0,0,-3],"height":1.65}
    ]);
    let scene = parse(&data);
    let p = scene.projections();
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].id, "b");
    assert!(!p[0].in_frame);
    assert!(p[1].in_frame);
    assert!(p[0].height_px < p[1].height_px);
}

#[test]
fn invalid_inputs_name_the_offending_field() {
    for (pointer, value, path, code) in [
        (
            "/schema",
            json!("director.scene/0.2"),
            "schema",
            "UNSUPPORTED_SCHEMA",
        ),
        ("/id", json!(" "), "id", "INVALID_ID"),
        (
            "/objects/2/id",
            json!("floor"),
            "objects[2].id",
            "DUPLICATE_ID",
        ),
        (
            "/objects/0/size/1",
            json!(-0.1),
            "objects[0].size[1]",
            "INVALID_SIZE",
        ),
        (
            "/objects/1/size/2",
            json!(0),
            "objects[1].size[2]",
            "INVALID_SIZE",
        ),
        (
            "/objects/1/size/2",
            json!("m"),
            "objects[1].size[2]",
            "INVALID_FIELD",
        ),
        (
            "/objects/4/height",
            json!(-1),
            "objects[4].height",
            "INVALID_HEIGHT",
        ),
        (
            "/objects/4/forward",
            json!([0, 1, 0]),
            "objects[4].forward",
            "INVALID_FORWARD",
        ),
        (
            "/objects/4/kind",
            json!("misc"),
            "objects[4].kind",
            "UNKNOWN_KIND",
        ),
        (
            "/camera/target",
            json!([0, 1.3, 6]),
            "camera.target",
            "INVALID_CAMERA",
        ),
        ("/camera/up", json!([0, 0, 0]), "camera.up", "INVALID_UP"),
        (
            "/camera/up",
            json!([0, 0.3, 4.5]),
            "camera.up",
            "INVALID_UP",
        ),
        (
            "/camera/fov_y_deg",
            json!(0),
            "camera.fov_y_deg",
            "INVALID_FOV",
        ),
        (
            "/camera/fov_y_deg",
            json!(180),
            "camera.fov_y_deg",
            "INVALID_FOV",
        ),
        ("/camera/near", json!(0), "camera.near", "INVALID_CLIP"),
        ("/camera/far", json!(0.05), "camera.far", "INVALID_CLIP"),
        ("/camera/up/2", json!(1e100), "camera.up[2]", "NON_FINITE"),
        (
            "/output/pass",
            json!("normals"),
            "output.pass",
            "UNSUPPORTED_PASS",
        ),
        (
            "/output/width",
            json!(0),
            "output.width",
            "INVALID_RESOLUTION",
        ),
        (
            "/output/height",
            json!(8193),
            "output.height",
            "INVALID_RESOLUTION",
        ),
        (
            "/output",
            json!({"width":8192,"height":8192,"pass":"clay"}),
            "output",
            "PIXEL_LIMIT",
        ),
    ] {
        let mut data = sample();
        *data.pointer_mut(pointer).unwrap() = value;
        let err = Scene::parse(&serde_json::to_vec(&data).unwrap()).unwrap_err();
        assert_eq!(
            (err.path.as_str(), err.code),
            (path, code),
            "{pointer}: {err}"
        );
    }
}

#[test]
fn malformed_missing_extra_and_trailing_input() {
    let mut data = sample();
    data["objects"][4].as_object_mut().unwrap().remove("feet");
    let error = |value: &Value| Scene::parse(&serde_json::to_vec(value).unwrap()).unwrap_err();
    assert_eq!(error(&data).path, "objects[4].feet");
    data["objects"][0]["height"] = json!(1);
    assert_eq!(error(&data).path, "objects[0].height");
    data["camera"]["extra"] = json!(7);
    assert_eq!(error(&data).path, "camera.extra");
    let mut data = sample();
    data["camera"].as_object_mut().unwrap().remove("eye");
    assert_eq!(error(&data).path, "camera.eye");
    assert_eq!(Scene::parse(b"{").unwrap_err().code, "INVALID_JSON");
    assert_eq!(
        Scene::parse(&[DOOR, b"{}"].concat()).unwrap_err().code,
        "INVALID_JSON"
    );
}

#[test]
fn scene_resource_limits_are_checked_before_rendering() {
    let mut data = sample();
    data["objects"] = Value::Array(vec![data["objects"][0].clone(); MAX_OBJECTS + 1]);
    assert_eq!(
        Scene::parse(&serde_json::to_vec(&data).unwrap())
            .unwrap_err()
            .code,
        "OBJECT_LIMIT"
    );
    assert_eq!(
        Scene::parse(&vec![b' '; MAX_INPUT_BYTES + 1])
            .unwrap_err()
            .code,
        "INPUT_LIMIT"
    );
}

#[test]
fn numerically_singular_cameras_fail_before_gpu_initialization() {
    for (field, value, code) in [
        ("near", 1e-30, "INVALID_CLIP"),
        ("fov_y_deg", 1e-35, "INVALID_FOV"),
    ] {
        let mut data = sample();
        data["camera"][field] = json!(value);
        let error = Scene::parse(&serde_json::to_vec(&data).unwrap()).unwrap_err();
        assert_eq!(error.code, code);
        assert_eq!(error.path, format!("camera.{field}"));
    }
    let mut data = sample();
    data["camera"]["fov_y_deg"] = json!(179.0);
    assert!(parse(&data).view_projection().is_finite());
}
