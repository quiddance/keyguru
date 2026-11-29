use crate::api::{self, keyboard_service_server::KeyboardService};
use keyguru_core::{Command, Controller, Snapshot};
use tonic::{Request, Response, Status};

#[derive(Clone)]
pub struct KeyboardApi(pub Controller);
impl KeyboardApi {
    async fn command(&self, command: Command) -> Result<Snapshot, Status> {
        let controller = self.0.clone();
        tokio::task::spawn_blocking(move || controller.request(command))
            .await
            .map_err(|e| Status::internal(e.to_string()))?
            .map_err(|e| Status::failed_precondition(e.to_string()))
    }
    async fn connect(&self, id: Option<i32>) -> Result<bool, Status> {
        self.command(Command::Connect { id }).await?;
        for _ in 0..100 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let state = self.command(Command::Snapshot).await?;
            if state.paired {
                return Ok(true);
            }
            if !state.pairing.is_empty() {
                return Ok(false);
            }
            if state.connected.is_none() {
                return Err(Status::failed_precondition(
                    state.error.unwrap_or("Keyboard disconnected".into()),
                ));
            }
        }
        Ok(false)
    }
}

#[tonic::async_trait]
impl KeyboardService for KeyboardApi {
    async fn get_status(
        &self,
        _: Request<api::GetStatusRequest>,
    ) -> Result<Response<api::GetStatusReply>, Status> {
        let s = self.command(Command::Snapshot).await?;
        Ok(Response::new(api::GetStatusReply {
            keymapp_version: format!("KeyGuru/{}", env!("CARGO_PKG_VERSION")),
            connected_keyboard: s
                .connected
                .filter(|_| s.paired)
                .map(|k| api::ConnectedKeyboard {
                    friendly_name: k.name,
                    firmware_version: s.firmware,
                    current_layer: if s.layer_known { s.layer as i32 } else { -1 },
                }),
        }))
    }
    async fn get_keyboards(
        &self,
        _: Request<api::GetKeyboardsRequest>,
    ) -> Result<Response<api::GetKeyboardsReply>, Status> {
        let s = self.command(Command::Refresh).await?;
        Ok(Response::new(api::GetKeyboardsReply {
            keyboards: s
                .devices
                .into_iter()
                .map(|d| api::Keyboard {
                    id: d.id,
                    friendly_name: d.name,
                    is_connected: d.connected,
                })
                .collect(),
        }))
    }
    async fn connect_keyboard(
        &self,
        r: Request<api::ConnectKeyboardRequest>,
    ) -> Result<Response<api::ConnectKeyboardReply>, Status> {
        let id = r.into_inner().id;
        if id < 0 {
            return Err(Status::invalid_argument("Keyboard ID cannot be negative"));
        }
        Ok(Response::new(api::ConnectKeyboardReply {
            success: self.connect(Some(id)).await?,
        }))
    }
    async fn connect_any_keyboard(
        &self,
        _: Request<api::ConnectAnyKeyboardRequest>,
    ) -> Result<Response<api::ConnectKeyboardReply>, Status> {
        Ok(Response::new(api::ConnectKeyboardReply {
            success: self.connect(None).await?,
        }))
    }
    async fn disconnect_keyboard(
        &self,
        _: Request<api::DisconnectKeyboardRequest>,
    ) -> Result<Response<api::DisconnectKeyboardReply>, Status> {
        self.command(Command::Disconnect).await?;
        Ok(Response::new(api::DisconnectKeyboardReply {
            success: true,
        }))
    }
    async fn set_layer(
        &self,
        r: Request<api::SetLayerRequest>,
    ) -> Result<Response<api::SetLayerReply>, Status> {
        let layer = r.into_inner().layer;
        validate_layer(layer)?;
        self.command(Command::SetLayer {
            layer,
            enabled: true,
        })
        .await?;
        Ok(Response::new(api::SetLayerReply { success: true }))
    }
    async fn unset_layer(
        &self,
        r: Request<api::SetLayerRequest>,
    ) -> Result<Response<api::SetLayerReply>, Status> {
        let layer = r.into_inner().layer;
        validate_layer(layer)?;
        self.command(Command::SetLayer {
            layer,
            enabled: false,
        })
        .await?;
        Ok(Response::new(api::SetLayerReply { success: true }))
    }
    async fn set_rgb_led(
        &self,
        r: Request<api::SetRgbLedRequest>,
    ) -> Result<Response<api::SetRgbLedReply>, Status> {
        let r = r.into_inner();
        validate_rgb(r.red, r.green, r.blue, r.sustain)?;
        if !(0..76).contains(&r.led) {
            return Err(Status::invalid_argument("LED index out of range"));
        }
        self.command(Command::SetRgb {
            led: Some(r.led),
            red: r.red,
            green: r.green,
            blue: r.blue,
            sustain: r.sustain,
        })
        .await?;
        Ok(Response::new(api::SetRgbLedReply { success: true }))
    }
    async fn set_rgb_all(
        &self,
        r: Request<api::SetRgbAllRequest>,
    ) -> Result<Response<api::SetRgbAllReply>, Status> {
        let r = r.into_inner();
        validate_rgb(r.red, r.green, r.blue, r.sustain)?;
        self.command(Command::SetRgb {
            led: None,
            red: r.red,
            green: r.green,
            blue: r.blue,
            sustain: r.sustain,
        })
        .await?;
        Ok(Response::new(api::SetRgbAllReply { success: true }))
    }
    async fn set_status_led(
        &self,
        r: Request<api::SetStatusLedRequest>,
    ) -> Result<Response<api::SetStatusLedReply>, Status> {
        let r = r.into_inner();
        if !(0..6).contains(&r.led) {
            return Err(Status::invalid_argument(
                "Status LED must be between 0 and 5",
            ));
        }
        keyguru_core::protocol::sustain(r.sustain)
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        self.command(Command::SetStatusLed {
            led: r.led,
            on: r.on,
            sustain: r.sustain,
        })
        .await?;
        Ok(Response::new(api::SetStatusLedReply { success: true }))
    }
    async fn increase_brightness(
        &self,
        _: Request<api::IncreaseBrightnessRequest>,
    ) -> Result<Response<api::BrightnessUpdateReply>, Status> {
        self.command(Command::Brightness { increase: true }).await?;
        Ok(Response::new(api::BrightnessUpdateReply { success: true }))
    }
    async fn decrease_brightness(
        &self,
        _: Request<api::DecreaseBrightnessRequest>,
    ) -> Result<Response<api::BrightnessUpdateReply>, Status> {
        self.command(Command::Brightness { increase: false })
            .await?;
        Ok(Response::new(api::BrightnessUpdateReply { success: true }))
    }
}
#[allow(clippy::result_large_err)] // tonic's service boundary requires Status by value.
fn validate_layer(layer: i32) -> Result<(), Status> {
    keyguru_core::protocol::layer(layer)
        .map(|_| ())
        .map_err(|e| Status::invalid_argument(e.to_string()))
}
#[allow(clippy::result_large_err)] // tonic's service boundary requires Status by value.
fn validate_rgb(r: i32, g: i32, b: i32, s: i32) -> Result<(), Status> {
    for (n, v) in [("Red", r), ("Green", g), ("Blue", b)] {
        keyguru_core::protocol::byte(v, n).map_err(|e| Status::invalid_argument(e.to_string()))?;
    }
    keyguru_core::protocol::sustain(s).map_err(|e| Status::invalid_argument(e.to_string()))?;
    Ok(())
}
