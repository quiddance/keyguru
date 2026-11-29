use serde_json::{Value, json};
use std::{
    path::Path,
    process::{Command, Output},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixListener,
};

async fn cli(socket: &Path, arguments: &[&str]) -> Output {
    let socket = socket.to_owned();
    let arguments = arguments.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_keyguru"))
            .arg("--socket")
            .arg(socket)
            .args(arguments)
            .output()
            .unwrap()
    })
    .await
    .unwrap()
}
async fn exchange(arguments: &[&str], expected: &[Value], response: &str) -> Output {
    let directory = tempfile::Builder::new()
        .prefix("kg-cli-")
        .tempdir_in("/tmp")
        .unwrap();
    let socket = directory.path().join("control.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = async {
        for expected in expected {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut line = String::new();
            BufReader::new(&mut stream)
                .read_line(&mut line)
                .await
                .unwrap();
            assert_eq!(&serde_json::from_str::<Value>(&line).unwrap(), expected);
            let _ = stream.write_all(response.as_bytes()).await;
        }
    };
    let (_, output) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(server, cli(&socket, arguments))
    })
    .await
    .unwrap();
    output
}
#[tokio::test]
async fn cli_sends_validated_commands_and_handles_service_errors() {
    let snapshot=json!({"ok":true,"version":"test","state":{"paired":true,"connected":{"name":"Voyager"},"firmware":"layout/revision","layer":1,"layer_known":true}}).to_string()+"\n";
    let output = exchange(
        &[
            "set-rgb",
            "--led",
            "2",
            "--color",
            "#12AB34",
            "--sustain",
            "200",
            "--json",
        ],
        &[json!({"op":"set_rgb","led":2,"red":18,"green":171,"blue":52,"sustain":200})],
        &snapshot,
    )
    .await;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["keyboard"]["current_layer"],
        1
    );
    let brightness = vec![json!({"op":"brightness","increase":true}); 3];
    assert!(
        exchange(
            &["increase-brightness", "--steps", "3"],
            &brightness,
            &snapshot
        )
        .await
        .status
        .success()
    );
    let error = exchange(
        &["set-layer", "-i", "2"],
        &[json!({"op":"set_layer","layer":2,"enabled":true})],
        "{\"ok\":false,\"error\":\"Connect a keyboard first\"}\n",
    )
    .await;
    assert_eq!(error.status.code(), Some(1));
    assert!(error.stdout.is_empty());
    assert!(String::from_utf8_lossy(&error.stderr).contains("Connect a keyboard first"));
    for reply in ["{\"ok\":true}\n", "{\"ok\":true}"] {
        let output = exchange(&["status", "--json"], &[json!({"op":"snapshot"})], reply).await;
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
    }
    let output = exchange(
        &["status"],
        &[json!({"op":"snapshot"})],
        &"x".repeat(4_000_002),
    )
    .await;
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("exceeded 4 MB"));
}
#[test]
fn invalid_arguments_and_help_do_not_need_a_service() {
    let output = Command::new(env!("CARGO_BIN_EXE_keyguru"))
        .args(["--socket", "/does/not/exist", "set-layer", "--index", "32"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let output = Command::new(env!("CARGO_BIN_EXE_keyguru"))
        .arg("--help")
        .env_remove("HOME")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("set-layer"));
}
