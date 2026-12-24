//! Subject framing is a projection of visible geometry, independent of GPU readback.
use eirru_core::{Animation, Appearance, Document, FramingWarning};
use serde_json::{Value, json};

fn shot() -> Value {
    json!({
        "schema":"director.animation/0.3","id":"flight","revision":1,"seed":1,
        "camera":{"eye":[0,0,5],"target":[0,0,0],"up":[0,1,0],"fov_y_deg":90,"near":0.1,"far":100},
        "output":{"width":200,"height":200,"pass":"clay"},
        "objects":[{"kind":"box","id":"set","center":[0,0,-5],"size":[60,24,1]}],
        "instances":[{"id":"jet","at":[0,0,0],"asset":{
            "schema":"eirru.asset/1","id":"plane","version":1,"label":"airframe",
            "parts":[{"id":"body","center":[0,0,0],"size":[1,1,2]},
                     {"id":"wing","center":[3.5,0,0],"size":[2,0.1,1]}]
        }}],
        "timeline":{"duration_s":1,"fps":8,"shots":[{"start_frame":0,"intent":"fly","subjects":["jet"]}],
            "transforms":[{"target":"jet","keys":[{"time_s":0}]}]}
    })
}

fn parse(d: &Value) -> Box<Animation> {
    let Document::Animated(a) = Document::parse(&serde_json::to_vec(d).unwrap()).unwrap() else {
        panic!("animation expected")
    };
    a
}

fn check(d: &Value) -> Vec<FramingWarning> {
    parse(d).review().unwrap().framing_warnings
}

#[test]
fn a_tip_can_leave_the_frame_with_both_the_pivot_and_part_center_inside() {
    let mut d = shot();
    assert!(check(&d).is_empty(), "touching the edge is valid");
    d["timeline"]["transforms"][0]["keys"] = json!([
        {"time_s":0},{"time_s":0.25,"at":[0.45,0,0]},{"time_s":0.5},
        {"time_s":0.625,"at":[0.1,0,0],"interpolation":"step"},{"time_s":0.75}
    ]);
    let a = parse(&d);
    let pose = a.sample_frame(2).unwrap().scene;
    assert!(pose.project(pose.instances()[0].at).unwrap()[0] < 200.);
    assert!(pose.project(pose.objects()[2].origin().into()).unwrap()[0] < 200.);
    let result = a.review().unwrap();
    let [w] = result.framing_warnings.as_slice() else {
        panic!("{result:?}")
    };
    assert_eq!(w.code, "PARTIAL_OUT_OF_FRAME");
    assert_eq!(
        (w.shot, w.target.as_str(), w.part.as_str()),
        (1, "jet", "jet.wing")
    );
    assert_eq!(w.edges, ["right"]);
    assert_eq!(
        (
            w.first_frame,
            w.last_frame,
            w.affected_frames,
            w.worst_frame
        ),
        (1, 5, 4, 2)
    );
    assert!((w.overflow_px.unwrap() - 10.).abs() < 0.001);
}

#[test]
fn rotation_scale_and_appearance_use_only_visible_parts() {
    let mut d = shot();
    d["instances"][0]["asset"]["parts"][1]["detail"] = json!("decor");
    d["timeline"]["transforms"][0]["keys"] = json!([
        {"time_s":0,"rotation_deg":[0,0,90],"scale":1.2,"interpolation":"step"},
        {"time_s":0.5,"visible":false,"scale":2}
    ]);
    let a = parse(&d);
    assert!(
        a.review_with(Appearance::Director)
            .unwrap()
            .framing_warnings
            .is_empty()
    );
    let w = a.review_with(Appearance::Clay).unwrap().framing_warnings;
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].edges, ["top"]);
    assert_eq!(w[0].affected_frames, 4);
    d["instances"][0]["detail"] = json!("decor");
    d["instances"][0]["asset"]["parts"][1]["detail"] = json!("core");
    assert!(check(&d).is_empty());
}

#[test]
fn a_camera_cut_changes_subjects_without_warning_on_unrelated_scenery() {
    let mut d = shot();
    d["objects"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"box","id":"ball","center":[0,-5,0],"size":[1,1,1]}));
    d["timeline"]["camera"] = json!({"mode":"keyframes","keys":[
        {"time_s":0,"eye":[0,0,5],"target":[0,0,0]},
        {"time_s":0.5,"eye":[0,0,5],"target":[0,0,0],"cut":true}
    ]});
    d["timeline"]["shots"] = json!([
        {"start_frame":0,"intent":"first","subjects":["jet"]},
        {"start_frame":4,"intent":"second","subjects":["ball"]}]);
    d["instances"][0]["at"] = json!([-5, 0, 0]);
    let w = check(&d);
    assert_eq!(w.len(), 2);
    assert_eq!(
        (
            w[0].target.as_str(),
            w[0].shot,
            w[0].first_frame,
            w[0].last_frame
        ),
        ("jet", 1, 0, 3)
    );
    assert_eq!(w[0].edges, ["left"]);
    assert_eq!(
        (
            w[1].target.as_str(),
            w[1].shot,
            w[1].first_frame,
            w[1].last_frame
        ),
        ("ball", 2, 4, 7)
    );
    assert_eq!(w[1].edges, ["bottom"]);
    d["timeline"]["shots"] = json!([]);
    assert!(check(&d).iter().all(|w| w.target == "jet"));
    d["timeline"]["transforms"] = json!([]);
    assert!(check(&d).is_empty());
    d["timeline"]["camera"] = json!({"mode":"follow","subject":"ball"});
    d["timeline"]["transforms"] = json!([{"target":"jet","keys":[{"time_s":0}]}]);
    assert_eq!(check(&d)[0].target, "ball");
}

#[test]
fn a_wide_part_spans_both_edges_even_if_no_corner_is_inside() {
    let mut d = shot();
    d["instances"][0]["asset"]["parts"] = json!([
        {"id":"spar","center":[0,0,0],"size":[12,0.1,1]}
    ]);
    let w = check(&d);
    assert_eq!(w[0].code, "PARTIAL_OUT_OF_FRAME");
    assert_eq!(w[0].edges, ["left", "right"]);
    d["instances"][0]["at"] = json!([14, 0, 0]);
    let w = check(&d);
    assert_eq!(w[0].code, "OUT_OF_FRAME");
    assert_eq!(w[0].edges, ["right"]);
    d["instances"][0]["asset"]["parts"] = json!([
        {"id":"port","center":[-6,0,0],"size":[0.1,0.1,1]},
        {"id":"starboard","center":[6,0,0],"size":[0.1,0.1,1]}
    ]);
    d["instances"][0]["at"] = json!([0, 0, 0]);
    assert_eq!(check(&d)[0].code, "OUT_OF_FRAME");
}

#[test]
fn clipping_depth_never_divides_by_zero_or_reports_negative_pixels() {
    let mut d = shot();
    d["instances"][0]["asset"]["parts"] = json!([
        {"id":"pin","center":[0,0,0],"size":[0.02,0.02,0.2]}
    ]);
    for (z, edge, code) in [
        (4.9, "near", "PARTIAL_OUT_OF_FRAME"),
        (6., "near", "OUT_OF_FRAME"),
        (-95., "far", "PARTIAL_OUT_OF_FRAME"),
        (-96., "far", "OUT_OF_FRAME"),
    ] {
        d["instances"][0]["at"] = json!([0, 0, z]);
        let w = check(&d);
        assert_eq!(w[0].edges, [edge]);
        assert_eq!(w[0].code, code);
        assert_eq!(w[0].overflow_px, None);
    }
}

#[test]
fn curved_and_indexed_surfaces_use_vertices_instead_of_their_box_corners() {
    let mut d = shot();
    let part = &mut d["instances"][0]["asset"]["parts"][1];
    part["size"] = json!([2, 1, 2]);
    part["center"] = json!([3.4, 0, 0]);
    assert_eq!(check(&d)[0].edges, ["right"]);
    for geometry in [
        json!({"profile":"sphere"}),
        json!({"profile":"cylinder"}),
        json!({"surface":{"rings":[
            [[-0.4,-0.2,-0.4],[0.4,-0.2,-0.4],[0,0.2,-0.4]],
            [[-0.4,-0.2,0.4],[0.2,-0.2,0.4],[0,0.2,0.4]]
        ]}}),
        json!({"mesh":{"vertices":[[-0.4,-0.2,-0.4],[0.4,-0.2,-0.4],[0,0.2,-0.4],[0,0,0.4]],
           "triangles":[[0,2,1],[0,1,3],[1,2,3],[2,0,3]]}}),
    ] {
        let mut doc = d.clone();
        doc["instances"][0]["asset"]["parts"][1]
            .as_object_mut()
            .unwrap()
            .extend(geometry.as_object().unwrap().clone());
        assert!(check(&doc).is_empty(), "{geometry}");
        doc["instances"][0]["at"] = json!([1, 0, 0]);
        let w = check(&doc);
        assert_eq!(w[0].part, "jet.wing");
        assert_eq!(w[0].edges, ["right"]);
    }
}

#[test]
fn attached_subassemblies_follow_parent_visibility_and_report_the_actual_part() {
    let mut d = shot();
    d["objects"].as_array_mut().unwrap().push(json!({
        "kind":"box","id":"tip","center":[4.5,0,0],"size":[1,0.1,0.1]
    }));
    d["timeline"]["transforms"] = json!([
        {"target":"tip","parent":"jet","keys":[{"time_s":0},{"time_s":0.25,"visible":false}]},
        {"target":"jet","keys":[{"time_s":0},{"time_s":0.5,"visible":false}]}
    ]);
    let w = check(&d);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].target, "jet");
    assert_eq!(w[0].part, "tip");
    assert_eq!(w[0].affected_frames, 2);
    d["timeline"]["transforms"][0]["keys"] = json!([{"time_s":0}]);
    assert_eq!(check(&d)[0].affected_frames, 4);
}

#[test]
fn the_silhouette_of_a_director_figure_can_be_cropped_while_both_landmarks_fit() {
    let mut d = shot();
    d["objects"][0] = json!({
        "kind":"mannequin","id":"actor","height":1.8,"feet":[4.9,-0.9,0],"forward":[0,0,1]
    });
    d["timeline"]["shots"][0]["subjects"] = json!(["actor"]);
    let a = parse(&d);
    let v = a.review_with(Appearance::Director).unwrap();
    assert!(v.all_landmarks_in_frame);
    assert_eq!(v.framing_warnings.len(), 1);
    assert_eq!(v.framing_warnings[0].part, "actor");
    assert_eq!(v.framing_warnings[0].edges, ["right"]);
    let joints = a.review_with(Appearance::Action).unwrap();
    assert_eq!(joints.framing_warnings[0].edges, ["right"]);
    // At 4.64 m the corner of the enclosing box sticks out. The actual
    // cylinder and sphere both fit.
    d["objects"][0]["feet"][0] = json!(4.64);
    assert!(check(&d).is_empty());
}

#[test]
fn a_time_selection_uses_the_rendered_frame_even_when_multiplication_rounds_down() {
    let mut d = shot();
    d["timeline"]["duration_s"] = json!(2);
    d["timeline"]["fps"] = json!(25);
    d["instances"][0]["at"] = json!([0.5, 0, 0]);
    let a = parse(&d);
    for (t, frame) in [(1.16, 29), (1.159, 28), (1.161, 29), (2.0, 49)] {
        let mut check = eirru_core::FramingReview::default();
        check.observe(&a, &a.sample_time(t).unwrap(), Appearance::Director, None);
        assert_eq!(check.finish()[0].worst_frame, frame);
    }
}
