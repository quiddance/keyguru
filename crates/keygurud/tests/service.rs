use keygurud::{
    api::{self, keyboard_service_client::KeyboardServiceClient},
    wire,
};
use std::{
    process::{Child, Command, Stdio},
    time::Duration,
};
use tokio::net::UnixStream;
use tonic::transport::{Endpoint, Uri};
use tower::service_fn;

struct ProcessGuard(Child);
impl Drop for ProcessGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn independent_daemon_api_validation_configuration_and_shutdown() {
    let temp = tempfile::Builder::new()
        .prefix("kg-")
        .tempdir_in("/tmp")
        .unwrap();
    let control = temp.path().join("control.sock");
    let api_socket = temp.path().join("api.sock");
    let child = Command::new(env!("CARGO_BIN_EXE_keygurud"))
        .args([
            "--data-dir",
            temp.path().to_str().unwrap(),
            "--api-socket",
            api_socket.to_str().unwrap(),
            "--enable-api",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut process = ProcessGuard(child);
    let mut ready = false;
    for _ in 0..100 {
        if api_socket.exists() && control.exists() {
            ready = true;
            break;
        }
        assert!(
            process.0.try_wait().unwrap().is_none(),
            "daemon exited during startup"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(ready, "service startup timed out");
    let path = api_socket.clone();
    let channel = Endpoint::from_static("http://localhost")
        .connect_with_connector(service_fn(move |_: Uri| {
            let path = path.clone();
            async move {
                UnixStream::connect(path)
                    .await
                    .map(hyper_util::rt::TokioIo::new)
            }
        }))
        .await
        .unwrap();
    let mut client = KeyboardServiceClient::new(channel);
    let status = client
        .get_status(api::GetStatusRequest {})
        .await
        .unwrap()
        .into_inner();
    assert!(status.keymapp_version.starts_with("KeyGuru/"));
    assert!(status.connected_keyboard.is_none());
    client
        .get_keyboards(api::GetKeyboardsRequest {})
        .await
        .unwrap();
    assert_eq!(
        client
            .set_layer(api::SetLayerRequest { layer: 32 })
            .await
            .unwrap_err()
            .code(),
        tonic::Code::InvalidArgument
    );
    assert_eq!(
        client
            .set_rgb_all(api::SetRgbAllRequest {
                red: 256,
                green: 0,
                blue: 0,
                sustain: -1
            })
            .await
            .unwrap_err()
            .code(),
        tonic::Code::InvalidArgument
    );
    assert_eq!(
        client
            .set_rgb_all(api::SetRgbAllRequest {
                red: 0,
                green: 0,
                blue: 0,
                sustain: -2
            })
            .await
            .unwrap_err()
            .code(),
        tonic::Code::InvalidArgument
    );
    assert_eq!(
        client
            .connect_keyboard(api::ConnectKeyboardRequest { id: -1 })
            .await
            .unwrap_err()
            .code(),
        tonic::Code::InvalidArgument
    );
    assert_eq!(
        client
            .set_layer(api::SetLayerRequest { layer: 1 })
            .await
            .unwrap_err()
            .code(),
        tonic::Code::FailedPrecondition
    );
    drop(client);
    let reply = wire::request(&control, r#"{"op":"snapshot"}"#)
        .await
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(value["api"]["running"], true);
    assert_eq!(value["state"]["config"]["bluetooth_enabled"], false);
    assert_eq!(value["state"]["connecting"], false);
    assert!(value["state"]["batteries"].is_null());
    assert_eq!(value["workbench"]["wireless"], true);
    let mut config = value["state"]["config"].clone();
    config["api_enabled"] = false.into();
    let reply = wire::request(
        &control,
        &serde_json::json!({"op":"set_config","config":config}).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&reply).unwrap()["ok"],
        true
    );
    for _ in 0..100 {
        if !api_socket.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        !api_socket.exists(),
        "disabling the API did not close its socket"
    );
    let cli_directory = temp.path().to_owned();
    let cli = tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_keyguru"))
            .arg("--data-dir")
            .arg(cli_directory)
            .args(["status", "--json"])
            .output()
            .unwrap()
    })
    .await
    .unwrap();
    assert!(
        cli.status.success(),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli_status: serde_json::Value = serde_json::from_slice(&cli.stdout).unwrap();
    assert_eq!(cli_status["ok"], true);
    assert!(cli_status["keyboard"].is_null());
    let persisted: serde_json::Value =
        serde_json::from_slice(&std::fs::read(temp.path().join("config.json")).unwrap()).unwrap();
    assert_eq!(persisted["api_enabled"], false);
    let create = rpc(
        &control,
        serde_json::json!({"op":"new_draft","model":"voyager","pid":0x1977}),
    )
    .await;
    assert_eq!(
        create["draft"]["document"]["layout"]["layers"][0]["keys"]
            .as_array()
            .unwrap()
            .len(),
        52
    );
    assert!(create["draft"]["build_issue"].is_null());
    assert_eq!(create["workbench"]["oryx_sync"], true);
    let next = rpc(
        &control,
        serde_json::json!({"op":"new_draft","model":"voyager","pid":0x1977}),
    )
    .await;
    assert_ne!(
        create["draft"]["document"]["layout"]["identity"],
        next["draft"]["document"]["layout"]["identity"]
    );
    let cloud = rpc(&control, serde_json::json!({"op":"build_oryx","token":""})).await;
    assert_eq!(cloud["ok"], false);
    assert_eq!(cloud["error"], "Connect your Oryx account first");
    let lighting = rpc(
        &control,
        serde_json::json!({"op":"set_setting","key":"disabledAnimations","value":["breathing"]}),
    )
    .await;
    assert_eq!(lighting["ok"], true);
    assert_eq!(
        lighting["draft"]["document"]["layout"]["identity"],
        next["draft"]["document"]["layout"]["identity"]
    );
    assert_eq!(
        lighting["draft"]["document"]["layout"]["config"]["disabledAnimations"],
        serde_json::json!(["breathing"])
    );
    assert!(lighting["draft"]["build_issue"].is_null());
    assert_eq!(rpc(&control,serde_json::json!({"op":"set_setting","key":"disabledAnimations","value":["bad-effect"]})).await["ok"],false);
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"set_setting","key":"disabledAnimations","value":null})
        )
        .await["ok"],
        true
    );
    let add = rpc(
        &control,
        serde_json::json!({"op":"add_layer","duplicate":0}),
    )
    .await;
    assert_eq!(
        add["draft"]["document"]["layout"]["layers"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let binding = serde_json::json!({"tap":"MO(1)","hold":"","double_tap":"","tap_hold":""});
    assert_eq!(rpc(&control,serde_json::json!({"op":"set_key","layer":0,"index":0,"binding":binding,"label":"Layer"})).await["ok"],true);
    let saved = std::fs::read(temp.path().join("draft.json")).unwrap();
    let invalid=rpc(&control,serde_json::json!({"op":"set_key","layer":0,"index":0,"binding":{"tap":"KC_A;evil()","hold":"","double_tap":"","tap_hold":""},"label":""})).await;
    assert_eq!(invalid["ok"], false);
    assert_eq!(
        rpc(&control, serde_json::json!({"op":"remove_last_layer"})).await["ok"],
        false
    );
    assert_eq!(
        std::fs::read(temp.path().join("draft.json")).unwrap(),
        saved,
        "failed edits damaged the saved layout"
    );
    let exported = temp.path().join("export.json");
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"export_draft","path":exported})
        )
        .await["ok"],
        true
    );
    assert_eq!(std::fs::read(exported).unwrap(), saved);
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"add_layer","duplicate":null})
        )
        .await["ok"],
        true
    );
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"rename_layer","layer":2,"title":"Utility"})
        )
        .await["ok"],
        true
    );
    let moved = rpc(
        &control,
        serde_json::json!({"op":"move_layer","from":2,"to":1}),
    )
    .await;
    assert_eq!(moved["ok"], true);
    assert_eq!(
        moved["draft"]["document"]["layout"]["layers"][1]["title"],
        "Utility"
    );
    assert_eq!(moved["draft"]["bindings"][0][0]["binding"]["tap"], "MO(2)");
    assert_eq!(
        rpc(&control, serde_json::json!({"op":"remove_layer","layer":1})).await["ok"],
        true
    );
    let undone = rpc(&control, serde_json::json!({"op":"undo_edit"})).await;
    assert_eq!(
        undone["draft"]["document"]["layout"]["layers"][1]["title"],
        "Utility"
    );
    assert_eq!(
        rpc(&control, serde_json::json!({"op":"remove_layer","layer":1})).await["ok"],
        true
    );
    let six_stages = serde_json::json!({"tap":"KC_A","hold":"KC_LEFT_CTRL","double_tap":"LGUI(KC_C)","tap_hold":"MO(1)","triple_tap":"KG_RGB_FFAE64","triple_hold":"KC_MS_DBL_CLICK","tapping_term":180,"behavior":"tap_dance","macros":{}});
    assert_eq!(rpc(&control,serde_json::json!({"op":"set_key","layer":0,"index":1,"binding":six_stages,"label":"Six stages"})).await["ok"],true);
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"set_setting","key":"tappingTerm","value":280})
        )
        .await["ok"],
        true
    );
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"set_lighting","layer":0,"index":1,"color":"#FFAE64"})
        )
        .await["ok"],
        true
    );
    let editor = rpc(&control, serde_json::json!({"op":"editor_snapshot"})).await;
    assert_eq!(
        editor["draft"]["bindings"][0][1]["binding"]["triple_tap"],
        "KG_RGB_FFAE64"
    );
    assert_eq!(
        editor["draft"]["document"]["layout"]["config"]["tappingTerm"],
        280
    );
    assert!(editor["draft"]["build_issue"].is_null());
    let saved = std::fs::read(temp.path().join("draft.json")).unwrap();
    for invalid in [
        serde_json::json!({"op":"set_setting","key":"tappingTerm","value":-1}),
        serde_json::json!({"op":"set_lighting","layer":0,"index":1,"color":"#FFF;BAD"}),
    ] {
        assert_eq!(rpc(&control, invalid).await["ok"], false);
    }
    assert_eq!(
        std::fs::read(temp.path().join("draft.json")).unwrap(),
        saved
    );
    let rich = serde_json::json!({"tap":"KC_A","hold":"MO(1)","macros":{"double_tap":[{"code":"LGUI(KC_C)","delay":120}]},"macro_labels":{"double_tap":"Copy 📋"},"tapping_term":250});
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"set_key","layer":0,"index":2,"binding":rich,"label":"Work 💼"})
        )
        .await["ok"],
        true
    );
    let appearance=rpc(&control,serde_json::json!({"op":"set_key_appearance","layer":0,"index":2,"label":"Work 💼","color":"#12AB34"})).await;
    let original = appearance["draft"]["document"]["layout"]["layers"][0]["keys"][2].clone();
    assert_eq!(original["keyguru"]["macro_labels"]["double_tap"], "Copy 📋");
    let before = appearance["draft"]["document"]["layout"]["layers"][0]["keys"][3].clone();
    let swapped=rpc(&control,serde_json::json!({"op":"transfer_key","source_layer":0,"source_index":2,"target_layer":0,"target_index":3,"swap":true})).await;
    assert_eq!(
        swapped["draft"]["document"]["layout"]["layers"][0]["keys"][3],
        original
    );
    assert_eq!(
        swapped["draft"]["document"]["layout"]["layers"][0]["keys"][2],
        before
    );
    let undone = rpc(&control, serde_json::json!({"op":"undo_edit"})).await;
    assert_eq!(
        undone["draft"]["document"]["layout"]["layers"][0]["keys"][2],
        original
    );
    assert_eq!(undone["draft"]["can_undo"], false);
    assert_eq!(
        rpc(&control, serde_json::json!({"op":"undo_edit"})).await["ok"],
        false
    );
    let copied=rpc(&control,serde_json::json!({"op":"transfer_key","source_layer":0,"source_index":2,"target_layer":1,"target_index":3,"swap":false})).await;
    assert_eq!(
        copied["draft"]["document"]["layout"]["layers"][1]["keys"][3],
        original
    );
    assert_eq!(
        copied["draft"]["document"]["layout"]["layers"][0]["keys"][2],
        original
    );
    let combo = serde_json::json!({"name":"Escape hatch 🚪","layerIdx":0,"keyIndices":[0,1],"allowedLayerIndices":[0,1],"trigger":{"tap":{"code":"KC_ESCAPE"}}});
    let added = rpc(
        &control,
        serde_json::json!({"op":"set_combo","index":null,"combo":combo}),
    )
    .await;
    assert_eq!(added["ok"], true);
    assert!(added["draft"]["build_issue"].is_null());
    assert_eq!(added["draft"]["combo_outputs"][0], "KC_ESCAPE");
    let saved = std::fs::read(temp.path().join("draft.json")).unwrap();
    for invalid in [
        serde_json::json!({"op":"transfer_key","source_layer":0,"source_index":2,"target_layer":99,"target_index":3,"swap":true}),
        serde_json::json!({"op":"set_key_appearance","layer":0,"index":2,"label":"Bad color","color":"#123;BAD"}),
        serde_json::json!({"op":"set_combo","index":null,"combo":{"name":"Duplicate","layerIdx":0,"keyIndices":[1,1],"allowedLayerIndices":[0],"trigger":{"tap":{"code":"KC_A"}}}}),
        serde_json::json!({"op":"set_key","layer":0,"index":2,"label":"","binding":{"tap":"KC_A","macro_labels":{"hold":"No macro"}}}),
    ] {
        assert_eq!(rpc(&control, invalid).await["ok"], false);
    }
    assert_eq!(
        std::fs::read(temp.path().join("draft.json")).unwrap(),
        saved
    );
    assert_eq!(
        rpc(&control, serde_json::json!({"op":"remove_combo","index":0})).await["ok"],
        true
    );
    let restored = rpc(&control, serde_json::json!({"op":"undo_edit"})).await;
    assert_eq!(restored["draft"]["document"]["layout"]["combos"][0], combo);
    assert!((restored["draft"]["geometry"][24]["r"].as_f64().unwrap() - 28.56856).abs() < 0.00001);
    assert!(
        (restored["draft"]["geometry"][25]["h"].as_f64().unwrap() - 1.45253478).abs() < 0.00000001
    );
    assert!((restored["draft"]["geometry"][50]["r"].as_f64().unwrap() + 28.56823).abs() < 0.00001);
    assert_eq!(restored["draft"]["geometry"][50]["qmk_index"], 50);
    let previous_navigators = restored["draft"]["document"]["layout"]["navigators"].clone();
    for (side, kind) in [("right", "trackball"), ("left", "trackpad")] {
        let value = serde_json::json!({"kind":kind,"sensitivity":37,"scrollSensitivity":null,"futureSetting":{"enabled":true}});
        let configured = rpc(
            &control,
            serde_json::json!({"op":"set_navigator","side":side,"value":value}),
        )
        .await;
        assert_eq!(configured["ok"], true);
        assert_eq!(
            configured["draft"]["document"]["layout"]["navigators"][side],
            value
        );
        let undone = rpc(&control, serde_json::json!({"op":"undo_edit"})).await;
        assert_eq!(undone["ok"], true);
        assert_eq!(
            undone["draft"]["document"]["layout"]["navigators"],
            previous_navigators
        );
    }
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"track_navigator","enabled":false})
        )
        .await["ok"],
        true
    );
    assert_eq!(
        rpc(
            &control,
            serde_json::json!({"op":"track_navigator","enabled":true})
        )
        .await["ok"],
        false
    );
    let malformed = wire::request(&control, r#"{"op":"flash","path":"ignored"}"#)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&malformed).unwrap()["ok"],
        false
    );
    let reply = wire::request(&control, r#"{"op":"shutdown"}"#)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&reply).unwrap()["ok"],
        true
    );
    for _ in 0..100 {
        if process.0.try_wait().unwrap().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(process.0.try_wait().unwrap().unwrap().success());
    assert!(!control.exists(), "service did not clean up its socket");
}

async fn rpc(socket: &std::path::Path, value: serde_json::Value) -> serde_json::Value {
    serde_json::from_str(&wire::request(socket, &value.to_string()).await.unwrap()).unwrap()
}
