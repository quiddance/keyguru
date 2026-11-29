use anyhow::{Context, Result, bail};
use fs2::FileExt;
use keyguru_core::{Command, Controller, config::Config};
use keygurud::{
    api::keyboard_service_server::KeyboardServiceServer,
    grpc::KeyboardApi,
    sockets::{SocketFile, private_directory},
    wire::{self, ApiState},
};
use std::{
    fs::OpenOptions, os::unix::fs::OpenOptionsExt, path::PathBuf, sync::Arc, time::Duration,
};
use tokio::sync::{RwLock, Semaphore, watch};
use tokio_stream::wrappers::UnixListenerStream;

#[tokio::main]
async fn main() -> Result<()> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    let base = if cfg!(target_os = "macos") {
        PathBuf::from(home).join("Library/Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".config"))
    };
    let mut directory = base.join("KeyGuru");
    let mut socket = base.join(".keymapp/keymapp.sock");
    let mut enable_api = false;
    let mut request = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => {
                directory = PathBuf::from(args.next().context("--data-dir needs a path")?)
            }
            "--api-socket" => {
                socket = PathBuf::from(args.next().context("--api-socket needs a path")?)
            }
            "--enable-api" => enable_api = true,
            "request" => request = Some(args.next().context("request needs a JSON command")?),
            "--help" | "-h" => {
                println!(
                    "keygurud [--data-dir PATH] [--api-socket PATH] [--enable-api]\nkeygurud [--data-dir PATH] request '{{\"op\":\"snapshot\"}}'\n\nRuns independently of the SwiftUI app. API is a private Unix socket, compatible with Kontroll."
                );
                return Ok(());
            }
            _ => bail!("Unknown argument: {arg}"),
        }
    }
    if let Some(request) = request {
        print!(
            "{}",
            wire::request(&directory.join("control.sock"), &request).await?
        );
        return Ok(());
    }
    private_directory(&directory)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(directory.join("service.lock"))?;
    lock.try_lock_exclusive()
        .context("Another KeyGuru service is already running")?;
    if enable_api {
        let mut config = Config::load(&directory.join("config.json"))?;
        config.api_enabled = true;
        config.save(&directory.join("config.json"))?;
    }
    let core = Controller::start(directory.clone())?;
    let (listener, _socket_file) = SocketFile::bind(&directory.join("control.sock"))?;
    let api = Arc::new(RwLock::new(ApiState {
        socket: socket.clone(),
        ..Default::default()
    }));
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let api_task = tokio::spawn(api_supervisor(
        core.clone(),
        socket,
        api.clone(),
        shutdown_rx.clone(),
    ));
    let layout_task = tokio::spawn(load_layouts(core.clone(), shutdown_rx.clone()));
    let clients = Arc::new(Semaphore::new(32));
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    eprintln!(
        "KeyGuru service ready at {}",
        directory.join("control.sock").display()
    );
    loop {
        tokio::select! {
            connection=listener.accept()=>{
                let (stream,_)=connection?;
                if let Ok(permit)=clients.clone().try_acquire_owned(){let core=core.clone();let api=api.clone();let shutdown=shutdown_tx.clone();tokio::spawn(async move{let _permit=permit;if let Err(e)=wire::handle(stream,core,api,shutdown).await{eprintln!("Control request rejected: {e}");}});}
            },
            _=shutdown_rx.changed()=>break,
            _=tokio::signal::ctrl_c()=>break,
            _=sigterm.recv()=>break,
        }
    }
    core.workbench.stop_accepting_jobs();
    core.workbench.cancel_waiting();
    while core.workbench.is_active() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = wire::command(&core, Command::Disconnect).await;
    let _ = shutdown_tx.send(true);
    layout_task.abort();
    let _ = api_task.await;
    Ok(())
}

async fn load_layouts(core: Controller, mut shutdown: watch::Receiver<bool>) {
    let mut attempted = String::new();
    let mut attempted_pid = None;
    let mut retry = std::time::Instant::now();
    loop {
        if *shutdown.borrow() {
            break;
        }
        if let Ok(state) = wire::command(&core, Command::Snapshot).await
            && state.paired
            && state.layout.is_none()
            && keyguru_core::layout::identity(&state.firmware).is_some()
            && (state.firmware != attempted
                || state.connected.as_ref().map(|d| d.pid) != attempted_pid
                || retry.elapsed() > Duration::from_secs(60))
            && let Some(device) = state.connected
        {
            attempted = state.firmware.clone();
            attempted_pid = Some(device.pid);
            let (model, pid) = (device.model, device.pid);
            retry = std::time::Instant::now();
            let workbench = core.workbench.clone();
            let result = tokio::task::spawn_blocking(move || {
                workbench.load_layout(device.model, device.pid, &state.firmware)
            })
            .await;
            match result {
                Ok(Ok(layout)) => {
                    let _ = wire::command(&core, Command::ApplyLayout { layout, model, pid }).await;
                }
                Ok(Err(e)) => {
                    eprintln!("Oryx layout unavailable; matrix view remains available: {e}")
                }
                Err(e) => eprintln!("Layout task failed: {e}"),
            }
        }
        tokio::select! {_=shutdown.changed()=>break,_=tokio::time::sleep(Duration::from_secs(1))=>{}}
    }
}

async fn api_supervisor(
    core: Controller,
    path: PathBuf,
    state: Arc<RwLock<ApiState>>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        if *shutdown.borrow() {
            break;
        }
        let enabled = wire::command(&core, Command::Snapshot)
            .await
            .is_ok_and(|s| s.config.api_enabled);
        if enabled {
            let bind = path
                .parent()
                .context("API socket has no parent")
                .and_then(private_directory)
                .and_then(|_| SocketFile::bind(&path));
            match bind {
                Ok((listener, _guard)) => {
                    {
                        let mut state = state.write().await;
                        state.running = true;
                        state.error = None;
                    }
                    let stop_core = core.clone();
                    let mut stop = shutdown.clone();
                    let result=tonic::transport::Server::builder().add_service(KeyboardServiceServer::new(KeyboardApi(core.clone())))
                        .serve_with_incoming_shutdown(UnixListenerStream::new(listener),async move{
                            loop{tokio::select!{_=stop.changed()=>break,_=tokio::time::sleep(Duration::from_millis(250))=>{if !wire::command(&stop_core,Command::Snapshot).await.is_ok_and(|s|s.config.api_enabled){break;}}}}
                        }).await;
                    let mut state = state.write().await;
                    state.running = false;
                    state.error = result.err().map(|e| e.to_string());
                }
                Err(e) => {
                    let mut state = state.write().await;
                    state.running = false;
                    state.error = Some(e.to_string());
                }
            }
        } else {
            let mut state = state.write().await;
            state.running = false;
            state.error = None;
        }
        tokio::select! {_=shutdown.changed()=>break,_=tokio::time::sleep(Duration::from_secs(1))=>{}}
    }
    state.write().await.running = false;
}
