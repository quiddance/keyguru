use keygurud::api::{self, keyboard_service_client::KeyboardServiceClient};
use tonic::transport::{Endpoint, Uri};
use tower::service_fn;

#[tokio::test]
#[ignore = "requires a paired physical keyboard and KEYGURU_HARDWARE_SOCKET; reads state only"]
async fn paired_keyboard_is_visible_through_published_api() {
    let path = std::path::PathBuf::from(
        std::env::var_os("KEYGURU_HARDWARE_SOCKET").expect("Set KEYGURU_HARDWARE_SOCKET"),
    );
    let channel = Endpoint::from_static("http://localhost")
        .connect_with_connector(service_fn(move |_: Uri| {
            let path = path.clone();
            async move {
                tokio::net::UnixStream::connect(path)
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
    let keyboard = status
        .connected_keyboard
        .expect("Pair a keyboard before running this check");
    assert!(!keyboard.friendly_name.is_empty());
    assert!(!keyboard.firmware_version.is_empty());
    assert!((0..32).contains(&keyboard.current_layer));
    let keyboards = client
        .get_keyboards(api::GetKeyboardsRequest {})
        .await
        .unwrap()
        .into_inner();
    assert!(!keyboards.keyboards.is_empty());
}
