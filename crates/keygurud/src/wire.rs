use anyhow::{Context, Result, ensure};
use keyguru_core::{Command, Controller};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::{RwLock, watch},
};

#[derive(Debug, Clone, Serialize, Default)]
pub struct ApiState {
    pub running: bool,
    pub socket: PathBuf,
    pub error: Option<String>,
}

pub async fn command(controller: &Controller, command: Command) -> Result<keyguru_core::Snapshot> {
    let c = controller.clone();
    tokio::task::spawn_blocking(move || c.request(command)).await?
}
pub async fn handle(
    stream: UnixStream,
    controller: Controller,
    api: Arc<RwLock<ApiState>>,
    shutdown: watch::Sender<bool>,
) -> Result<()> {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut line = Vec::new();
    // One bounded request per connection limits the cost of idle or malformed clients.
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let buffer = read.fill_buf().await?;
            ensure!(!buffer.is_empty(), "Missing request");
            let length = buffer
                .iter()
                .position(|b| *b == b'\n')
                .map(|p| p + 1)
                .unwrap_or(buffer.len());
            ensure!(line.len() + length <= 65536, "Request exceeded 64 KiB");
            let complete = buffer[length - 1] == b'\n';
            line.extend_from_slice(&buffer[..length]);
            read.consume(length);
            if complete {
                break;
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    let mut shutdown_requested = false;
    let result=async {
        let request:Value=serde_json::from_slice(&line)?;
        let mut draft = None;
        let state=match request["op"].as_str() {
            Some("load_layout")=>{
                let state=command(&controller,Command::Snapshot).await?;
                let device=state.connected.context("Connect a keyboard first")?;
                let firmware=state.firmware;
                let (model,pid)=(device.model,device.pid);
                let workbench=controller.workbench.clone();
                let layout=tokio::task::spawn_blocking(move||workbench.load_layout(device.model,device.pid,&firmware)).await??;
                command(&controller,Command::ApplyLayout{layout,model,pid}).await?
            },
            Some("shutdown")=>{controller.workbench.begin_shutdown()?;let state=command(&controller,Command::Snapshot).await?;shutdown_requested=true;state},
            _=>if let Ok(edit)=serde_json::from_value::<keyguru_core::workbench::Edit>(request.clone()) {
                let c=controller.clone();let workbench=c.workbench.clone();
                draft=Some(tokio::task::spawn_blocking(move||workbench.edit(edit,c)).await??);
                command(&controller,Command::Snapshot).await?
            }else{command(&controller,serde_json::from_value(request)?).await?},
        };
        let mut reply=json!({"ok":true,"state":state,"api":api.read().await.clone(),"workbench":controller.workbench.status(),"version":env!("CARGO_PKG_VERSION")});
        if let Some(draft)=draft {reply["draft"]=draft;}
        Ok::<_,anyhow::Error>(reply)
    }.await;
    let reply = match result {
        Ok(v) => v,
        Err(e) => json!({"ok":false,"error":e.to_string()}),
    };
    let mut bytes = serde_json::to_vec(&reply)?;
    bytes.push(b'\n');
    tokio::time::timeout(Duration::from_secs(3), write.write_all(&bytes)).await??;
    if shutdown_requested {
        let _ = shutdown.send(true);
    }
    Ok(())
}

pub async fn request(socket: &Path, json: &str) -> Result<String> {
    ensure!(json.len() < 65536, "Request exceeded 64 KiB");
    let mut stream = UnixStream::connect(socket).await?;
    stream.write_all(json.as_bytes()).await?;
    stream.write_all(b"\n").await?;
    let mut line = String::new();
    tokio::time::timeout(
        Duration::from_secs(20),
        BufReader::new(stream.take(4_000_001)).read_line(&mut line),
    )
    .await??;
    ensure!(line.len() <= 4_000_000, "Service response exceeded 4 MB");
    ensure!(line.ends_with('\n'), "Incomplete service response");
    Ok(line)
}
