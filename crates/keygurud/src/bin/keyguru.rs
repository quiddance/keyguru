use anyhow::{Context, Result, bail, ensure};
use keyguru_core::protocol;
use keygurud::wire;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, process::ExitCode, time::Duration};

const HELP: &str = "KeyGuru keyboard control

Usage: keyguru [--socket PATH | --data-dir PATH] [--json] <COMMAND> [OPTIONS]

Commands:
  status [-j, --json]                     Connected keyboard and current layer
  list                                   Detected keyboards and their IDs
  connect -i, --index ID                  Connect to a keyboard
  connect-any                            Connect to the first detected keyboard
  disconnect                             Disconnect the keyboard
  set-layer -i, --index LAYER             Activate a layer (0–31)
  unset-layer -i, --index LAYER           Deactivate a layer
  set-rgb -l, --led LED -c, --color HEX   Set one RGB LED
  set-rgb-all -c, --color HEX             Set all RGB LEDs
  restore-rgb-leds                        Return RGB control to firmware
  set-status-led -l, --led LED [--off]    Set a status LED (0–5)
  restore-status-leds                     Return status LEDs to firmware
  increase-brightness [-s, --steps N]     Increase brightness (1–255 steps)
  decrease-brightness [-s, --steps N]     Decrease brightness (1–255 steps)

Lighting: -s, --sustain N is 0 to hold, 1 to restore, or 2–86400000 ms.
Colors: six hexadecimal digits, with an optional # prefix.
Options: -j, --json; -h, --help; -V, --version.
Socket: --socket > --data-dir/control.sock > KEYGURU_SOCKET >
        KEYGURU_DATA_DIR/control.sock > the standard KeyGuru control socket.
The KeyGuru service must be running. The optional gRPC API is not required.";

#[derive(Debug, PartialEq)]
enum View {
    Status,
    List,
    Action,
}
#[derive(Debug)]
struct Invocation {
    socket: Option<PathBuf>,
    directory: Option<PathBuf>,
    json: bool,
    request: Value,
    view: View,
    message: String,
    steps: u16,
    connect: bool,
}
enum Parsed {
    Help,
    Version,
    Run(Invocation),
}

fn take(options: &mut BTreeMap<String, String>, key: &str) -> Result<String> {
    options
        .remove(key)
        .with_context(|| format!("Missing --{key}; see keyguru --help"))
}
fn integer(
    options: &mut BTreeMap<String, String>,
    key: &str,
    range: std::ops::RangeInclusive<i32>,
) -> Result<i32> {
    let n = take(options, key)?
        .parse::<i32>()
        .with_context(|| format!("--{key} needs a whole number"))?;
    ensure!(
        range.contains(&n),
        "--{key} must be between {} and {}",
        range.start(),
        range.end()
    );
    Ok(n)
}
fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Parsed> {
    let mut arguments = arguments.into_iter();
    let mut command = None;
    let mut options = BTreeMap::new();
    let mut help = false;
    let mut version = false;
    while let Some(argument) = arguments.next() {
        let (name, inline) = argument
            .split_once('=')
            .map_or((argument.as_str(), None), |(k, v)| (k, Some(v)));
        let key = match name {
            "-h" | "--help" => {
                help = true;
                continue;
            }
            "-V" | "--version" => {
                version = true;
                continue;
            }
            "-j" | "--json" => "json",
            "-o" | "--off" => "off",
            "-i" | "--index" => "index",
            "-l" | "--led" => "led",
            "-c" | "--color" => "color",
            "-s" => "s",
            "--sustain" => "sustain",
            "--steps" => "steps",
            "--socket" => "socket",
            "--data-dir" => "data-dir",
            _ if name.starts_with('-') => bail!("Unknown option {name}; see keyguru --help"),
            _ => {
                if command.as_deref() == Some("help") {
                    help = true;
                    continue;
                }
                ensure!(
                    command.is_none(),
                    "Unexpected argument {argument}; see keyguru --help"
                );
                command = Some(argument);
                continue;
            }
        };
        let value = if ["json", "off"].contains(&key) {
            ensure!(inline.is_none(), "--{key} does not take a value");
            String::new()
        } else {
            inline
                .map(str::to_owned)
                .or_else(|| arguments.next())
                .with_context(|| format!("--{key} needs a value"))?
        };
        ensure!(
            options.insert(key.into(), value).is_none(),
            "Duplicate --{key}"
        );
    }
    if help || command.as_deref() == Some("help") || command.is_none() && !version {
        return Ok(Parsed::Help);
    }
    if version {
        return Ok(Parsed::Version);
    }
    let command = command.unwrap();
    if let Some(value) = options.remove("s") {
        let key = if command.ends_with("brightness") {
            "steps"
        } else {
            "sustain"
        };
        ensure!(
            options.insert(key.into(), value).is_none(),
            "Duplicate --{key}"
        );
    }
    let socket = options.remove("socket").map(PathBuf::from);
    let directory = options.remove("data-dir").map(PathBuf::from);
    ensure!(
        socket.is_none() || directory.is_none(),
        "Choose either --socket or --data-dir"
    );
    let json = options.remove("json").is_some();
    let mut steps = 1;
    let mut connect = false;
    let mut view = View::Action;
    let (request, message) = match command.as_str() {
        "status" => {
            view = View::Status;
            (json!({"op":"snapshot"}), String::new())
        }
        "list" => {
            view = View::List;
            (json!({"op":"refresh"}), String::new())
        }
        "connect" => {
            let index = integer(&mut options, "index", 0..=i32::MAX)?;
            connect = true;
            (
                json!({"op":"connect","id":index}),
                format!("Connected to keyboard {index}"),
            )
        }
        "connect-any" => {
            connect = true;
            (
                json!({"op":"connect","id":null}),
                "Connected to the first available keyboard".into(),
            )
        }
        "disconnect" => (json!({"op":"disconnect"}), "Disconnected".into()),
        "set-layer" | "unset-layer" => {
            let index = integer(&mut options, "index", 0..=31)?;
            (
                json!({"op":"set_layer","layer":index,"enabled":command=="set-layer"}),
                format!(
                    "Layer {index} {}",
                    if command == "set-layer" {
                        "activated"
                    } else {
                        "deactivated"
                    }
                ),
            )
        }
        "set-rgb" | "set-rgb-all" => {
            let color = keyguru_core::compiler::parse_color(&take(&mut options, "color")?)?;
            let led = if command == "set-rgb" {
                Some(integer(&mut options, "led", 0..=75)?)
            } else {
                None
            };
            let sustain = options
                .remove("sustain")
                .unwrap_or_else(|| "0".into())
                .parse::<i32>()
                .context("--sustain needs a whole number")?;
            protocol::sustain(sustain)?;
            (
                json!({"op":"set_rgb","led":led,"red":(color>>16)&255,"green":(color>>8)&255,"blue":color&255,"sustain":sustain}),
                format!("RGB color set to #{color:06X}"),
            )
        }
        "restore-rgb-leds" => (
            json!({"op":"restore_rgb"}),
            "RGB control restored to firmware".into(),
        ),
        "set-status-led" => {
            let led = integer(&mut options, "led", 0..=5)?;
            let on = options.remove("off").is_none();
            let sustain = options
                .remove("sustain")
                .unwrap_or_else(|| "0".into())
                .parse::<i32>()
                .context("--sustain needs a whole number")?;
            protocol::sustain(sustain)?;
            (
                json!({"op":"set_status_led","led":led,"on":on,"sustain":sustain}),
                format!("Status LED {led} {}", if on { "on" } else { "off" }),
            )
        }
        "restore-status-leds" => (
            json!({"op":"restore_status"}),
            "Status LED control restored to firmware".into(),
        ),
        "increase-brightness" | "decrease-brightness" => {
            if options.contains_key("steps") {
                steps = integer(&mut options, "steps", 1..=255)? as u16;
            }
            (
                json!({"op":"brightness","increase":command=="increase-brightness"}),
                format!(
                    "Brightness {} ({steps} steps)",
                    if command == "increase-brightness" {
                        "increased"
                    } else {
                        "decreased"
                    }
                ),
            )
        }
        _ => bail!("Unknown command {command}; see keyguru --help"),
    };
    ensure!(
        options.is_empty(),
        "Unexpected option --{} for {command}",
        options.keys().next().unwrap_or(&String::new())
    );
    Ok(Parsed::Run(Invocation {
        socket,
        directory,
        json,
        request,
        view,
        message,
        steps,
        connect,
    }))
}

impl Invocation {
    fn socket(&self) -> Result<PathBuf> {
        if let Some(socket) = &self.socket {
            return Ok(socket.clone());
        }
        if let Some(directory) = &self.directory {
            return Ok(directory.join("control.sock"));
        }
        if let Some(socket) = std::env::var_os("KEYGURU_SOCKET") {
            return Ok(socket.into());
        }
        if let Some(directory) = std::env::var_os("KEYGURU_DATA_DIR") {
            return Ok(PathBuf::from(directory).join("control.sock"));
        }
        let home =
            PathBuf::from(std::env::var_os("HOME").context("HOME is not set; supply --socket")?);
        let base = if cfg!(target_os = "macos") {
            home.join("Library/Application Support")
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"))
        };
        Ok(base.join("KeyGuru/control.sock"))
    }
}
async fn send(socket: &std::path::Path, request: &Value) -> Result<Value> {
    let response = wire::request(socket, &request.to_string())
        .await
        .with_context(|| {
            format!(
                "Cannot reach the KeyGuru service at {}. Start KeyGuru or keygurud",
                socket.display()
            )
        })?;
    let reply: Value =
        serde_json::from_str(&response).context("The service returned an invalid response")?;
    ensure!(
        reply["ok"] == true,
        "{}",
        reply["error"].as_str().unwrap_or("Service request failed")
    );
    ensure!(
        reply["state"].is_object(),
        "The service response is missing keyboard state"
    );
    Ok(reply)
}
fn status(reply: &Value) -> Value {
    let state = &reply["state"];
    let keyboard = if state["paired"] == true && state["connected"].is_object() {
        json!({"friendly_name":state["connected"]["name"],"firmware_version":state["firmware"],"current_layer":if state["layer_known"]==true {state["layer"].clone()}else{json!(-1)},"transport":state["connected"]["transport"].as_str().unwrap_or("usb"),"batteries":state["batteries"]})
    } else {
        Value::Null
    };
    json!({"ok":true,"keyguru_version":env!("CARGO_PKG_VERSION"),"service_version":reply["version"],"keyboard":keyboard})
}
async fn run(invocation: Invocation) -> Result<()> {
    let socket = invocation.socket()?;
    let mut reply = Value::Null;
    for _ in 0..invocation.steps {
        reply = send(&socket, &invocation.request).await?;
    }
    if invocation.connect {
        let deadline = tokio::time::Instant::now()
            + Duration::from_secs(if reply["state"]["connected"]["transport"] == "bluetooth" {
                45
            } else {
                2
            });
        while reply["state"]["paired"] != true {
            ensure!(
                reply["state"]["connected"].is_object(),
                "{}",
                reply["state"]["error"]
                    .as_str()
                    .unwrap_or("Keyboard disconnected while pairing")
            );
            ensure!(
                reply["state"]["pairing"]
                    .as_array()
                    .is_none_or(Vec::is_empty),
                "This keyboard needs an unsupported older pairing sequence"
            );
            ensure!(
                tokio::time::Instant::now() < deadline,
                "Keyboard did not finish pairing; check its state in KeyGuru"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
            reply = send(&socket, &json!({"op":"snapshot"})).await?;
        }
    }
    let output = if invocation.view == View::List {
        let keyboards = reply["state"]["devices"]
            .as_array()
            .context("Missing keyboard list")?
            .iter()
            .map(|k| json!({"id":k["id"],"friendly_name":k["name"],"is_connected":k["connected"],"transport":k["transport"].as_str().unwrap_or("usb"),"presence":k["presence"],"bluetooth_id":k["bluetooth_id"]}))
            .collect::<Vec<_>>();
        json!({"ok":true,"keyboards":keyboards})
    } else {
        status(&reply)
    };
    if invocation.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        match invocation.view {
            View::Status => {
                println!(
                    "KeyGuru service: {}",
                    reply["version"].as_str().unwrap_or("unknown")
                );
                if output["keyboard"].is_object() {
                    let k = &output["keyboard"];
                    println!(
                        "Keyboard: {} ({})\nFirmware: {}\nCurrent layer: {}",
                        k["friendly_name"].as_str().unwrap_or("unknown"),
                        k["transport"].as_str().unwrap_or("usb"),
                        k["firmware_version"].as_str().unwrap_or("unknown"),
                        k["current_layer"]
                    );
                } else {
                    println!("No keyboard connected");
                }
            }
            View::List => {
                for k in output["keyboards"].as_array().unwrap() {
                    println!(
                        "{}: {} · {}{}",
                        k["id"],
                        k["friendly_name"].as_str().unwrap_or("unknown"),
                        k["transport"].as_str().unwrap_or("usb"),
                        if k["is_connected"] == true {
                            " (connected)"
                        } else {
                            ""
                        }
                    );
                }
            }
            View::Action => println!("{}", invocation.message),
        }
    }
    Ok(())
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let invocation = match parse(std::env::args().skip(1)) {
        Ok(Parsed::Help) => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Version) => {
            println!("keyguru {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Run(invocation)) => invocation,
        Err(error) => {
            eprintln!("keyguru: {error:#}");
            return ExitCode::from(2);
        }
    };
    let timeout = Duration::from_secs(if invocation.connect { 55 } else { 5 });
    match tokio::time::timeout(timeout, run(invocation)).await {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(error)) => {
            eprintln!("keyguru: {error:#}");
            ExitCode::FAILURE
        }
        Err(_) => {
            eprintln!("keyguru: service request timed out after 5 seconds");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn invocation(args: &[&str]) -> Invocation {
        let Parsed::Run(v) = parse(args.iter().map(|s| s.to_string())).unwrap() else {
            panic!("Expected a command")
        };
        v
    }
    #[test]
    fn kontroll_commands_and_flags_map_to_existing_service_commands() {
        let layer = invocation(&["--json", "set-layer", "-i", "4"]);
        assert!(layer.json);
        assert_eq!(
            layer.request,
            json!({"op":"set_layer","layer":4,"enabled":true})
        );
        assert_eq!(
            invocation(&["unset-layer", "--index=4"]).request["enabled"],
            false
        );
        let rgb = invocation(&["set-rgb", "-l", "12", "-c", "#12ab34", "-s", "250"]);
        assert_eq!(
            rgb.request,
            json!({"op":"set_rgb","led":12,"red":18,"green":171,"blue":52,"sustain":250})
        );
        assert_eq!(
            invocation(&["set-status-led", "--led", "2", "--off"]).request["on"],
            false
        );
        assert_eq!(invocation(&["increase-brightness", "-s", "3"]).steps, 3);
        assert_eq!(invocation(&["status", "-j"]).view, View::Status);
        assert!(invocation(&["connect-any"]).connect);
        assert_eq!(
            invocation(&["--data-dir", "/tmp/a directory", "list"])
                .socket()
                .unwrap(),
            PathBuf::from("/tmp/a directory/control.sock")
        );
    }
    #[test]
    fn reject_bad_input_before_contacting_the_service() {
        for args in [
            vec!["set-layer", "-i", "32"],
            vec!["set-layer", "-i", "-1"],
            vec!["set-layer", "-i", "2", "--off"],
            vec!["set-rgb-all", "-c", "12345Z"],
            vec!["set-rgb-all", "-c", "ééé"],
            vec!["set-rgb-all", "-c", "FFFFFF", "-s", "-2"],
            vec!["set-status-led", "-l", "6"],
            vec!["increase-brightness", "-s", "0"],
            vec!["connect", "-i", "-1"],
            vec!["status", "--index", "0"],
            vec!["set-layer", "-i", "1", "--index", "2"],
            vec!["--socket", "/a", "--data-dir", "/b", "status"],
        ] {
            assert!(
                parse(args.iter().map(|s| s.to_string())).is_err(),
                "{args:?}"
            );
        }
    }
    #[test]
    fn status_keeps_the_script_keyboard_shape_and_unknown_layer() {
        let mut reply = json!({"version":"0.1.0","state":{"paired":true,"connected":{"name":"Voyager"},"firmware":"layout/revision","layer":3,"layer_known":false}});
        assert_eq!(status(&reply)["keyboard"]["current_layer"], -1);
        reply["state"]["layer_known"] = json!(true);
        assert_eq!(status(&reply)["keyboard"]["current_layer"], 3);
        reply["state"]["paired"] = json!(false);
        assert!(status(&reply)["keyboard"].is_null());
    }
}
