#[path = "support/protocol.rs"]
mod protocol;
use protocol::Client;
use serde_json::json;
use std::fs;
const CREATE: &str =
    "房间中央放一张桌子，桌上有一盏台灯，桌子左边放一张木椅，椅子朝向桌子，右侧放一个柜子";

#[test]
fn discover_solve_and_inspect_without_publishing() {
    let root = tempfile::tempdir().unwrap();
    let mut c = Client::start(root.path(), false);
    let list = c.request("tools/list", json!({}));
    let offered = list["result"]["tools"].as_array().unwrap();
    assert_eq!(offered.len(), 10);
    assert!(offered.iter().all(|t| t["inputSchema"]["type"] == "object"));
    let caps = c.call("capabilities", json!({}));
    assert_eq!(caps["assets"].as_array().unwrap().len(), 12);
    assert_eq!(caps["keyframes"]["schema"], "director.animation/0.3");
    assert_eq!(caps["keyframes"]["camera"]["mode"], "keyframes");
    assert_eq!(caps["autorig"]["field"], "timeline.rigs");
    assert_eq!(caps["autorig"]["rider_bones"], 15);
    assert!(
        caps["autorig"]["drive_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field == "bank_deg")
    );
    assert_eq!(
        caps["autorig"]["vehicle_kinds"],
        json!(["motorcycle", "car"])
    );
    let table = c.call("asset_search", json!({"query":"桌"}));
    assert_eq!(table["assets"][0]["kind"], "table");
    let solved = c.call("layout_solve", json!({"text":CREATE}));
    assert_eq!(solved["layout"]["entities"].as_array().unwrap().len(), 4);
    assert_eq!(solved["layout"]["entities"][3]["place"]["anchor"], "table");
    let other = c.call("layout_solve", json!({"intent":caps["intent_example"]}));
    assert_eq!(other["layout"]["entities"][1]["place"]["side"], "on");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    c.finish();
}

#[test]
fn agent_can_edit_and_restore_with_request_ids_and_locks() {
    let root = tempfile::tempdir().unwrap();
    let mut c = Client::start(root.path(), false);
    let project = "study";
    let first = c.call(
        "scene_create",
        json!({"project":project,"request_id":"start","text":CREATE,"no_preview":true}),
    );
    assert_eq!(first["revision"], 1);
    let patch = json!({"project":project,"request_id":"move","text":"把柜子往右挪四十厘米","locked":["camera","lamp","table","chair"],"no_preview":true,"base_revision":1});
    let updated = c.call("scene_patch", patch.clone());
    assert_eq!(updated["diff"]["changed_ids"], json!(["cabinet"]));
    assert_eq!(c.call("scene_patch", patch), updated);
    let check = c.call("scene_validate", json!({"project":project}));
    assert_eq!(check["revision"], 2);
    assert_eq!(check["validation"]["warnings"], json!([]));
    let query = c.call(
        "scene_query",
        json!({"project":project,"full":true,"id":"cabinet"}),
    );
    assert!((query["object"]["place"]["offset_m"][0].as_f64().unwrap() - 0.40).abs() < 1e-5);
    let op = json!({"project":project,"base_revision":2,"request_id":"small","no_preview":true,"changes":[{"op":"move","id":"cabinet","offset_m":[-0.1,0.]}]});
    let next = c.call("scene_patch", op);
    assert_eq!(next["diff"]["changed_ids"], json!(["cabinet"]));
    let restored=c.call("scene_restore",json!({"project":project,"request_id":"back","revision":1,"base_revision":3,"no_preview":true}));
    assert_eq!(restored["revision"], 4);
    let failed=c.invoke("scene_patch",json!({"project":project,"base_revision":2,"request_id":"stale","text":"把柜子前移三十厘米","no_preview":true}));
    assert_eq!(failed["isError"], true);
    assert_eq!(
        failed["structuredContent"]["error"]["code"],
        "REVISION_CONFLICT"
    );
    assert_eq!(failed["structuredContent"]["error"]["current_revision"], 4);
    assert_eq!(
        failed["structuredContent"]["error"]["last_diff"]["changed_ids"],
        json!(["cabinet"])
    );
    let history = c.call("scene_query", json!({"project":project,"history":true}));
    assert_eq!(history["history"].as_array().unwrap().len(), 4);
    c.finish();
}

#[test]
fn invalid_messages_cannot_write_projects_and_do_not_break_the_next_request() {
    let root = tempfile::tempdir().unwrap();
    let mut c = Client::start(root.path(), false);
    c.send("{");
    assert_eq!(c.recv()["error"]["code"], -32700);
    c.send(&" ".repeat(eirru_core::MAX_INPUT_BYTES + 64));
    assert_eq!(c.recv()["error"]["code"], -32600);
    c.send(&json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"scene_create","arguments":{"project":"silent","request_id":"n","text":CREATE,"no_preview":true}}}).to_string());
    for param in [
        json!({"name":"unknown"}),
        json!({"name":"scene_create","arguments":{"project":"a","text":CREATE}}),
        json!({"name":"scene_create","arguments":{"project":"a","text":CREATE,"request_id":"1","intent":{}}}),
        json!({"name":"scene_query","arguments":{"project":"a","path":"private"}}),
        json!({"name":"scene_patch","arguments":{"project":"a","text":"右移","request_id":"x"}}),
        json!({"name":"scene_validate","arguments":{"project":"a","frame":1e16}}),
    ] {
        assert_eq!(c.request("tools/call", param)["error"]["code"], -32602);
    }
    for name in [
        "../outside",
        "/tmp/other",
        "sub/name",
        ".",
        "",
        "name\\\\child",
    ] {
        let r = c.invoke(
            "scene_create",
            json!({"project":name,"request_id":"bad","text":CREATE,"no_preview":true}),
        );
        assert_eq!(r["structuredContent"]["error"]["code"], "INVALID_PROJECT");
    }
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    assert_eq!(c.request("ping", json!({}))["result"], json!({}));
    c.finish();
}

#[test]
fn structured_agent_and_chinese_retime_produce_identical_scenes() {
    let root = tempfile::tempdir().unwrap();
    let mut c = Client::start(root.path(), false);
    let plan = c.call(
        "layout_solve",
        json!({"text":"行人从酒吧里走出，让一辆从左到右的车先行，再过街，跟拍八秒"}),
    );
    for name in ["agent", "chinese"] {
        c.call(
            "scene_create",
            json!({"project":name,"intent":plan["intent"],"request_id":"1","no_preview":true}),
        );
        let mut request = json!({"project":name,"base_revision":1,"request_id":"2","locked":["actor","camera"],"no_preview":true});
        if name == "agent" {
            request["changes"] = json!([{"op":"retime","id":"car_pass","speed_factor":1.2,"keep_event":"cross_center"}]);
        } else {
            request["text"] = json!("车开快一点，其他都不变");
        }
        assert_eq!(
            c.call("scene_patch", request)["diff"]["changed_ids"],
            json!(["car"])
        );
    }
    let saved =
        |name: &str| fs::read(root.path().join(name).join("rev-000002/scene.json")).unwrap();
    assert_eq!(saved("agent"), saved("chinese"));
    let check = c.call("scene_validate", json!({"project":"agent","time_s":2.8}));
    assert_eq!(check["sample"]["time_s"], 2.8);
    assert_eq!(check["timeline"]["frame_count"], 192);
    c.finish();
}
