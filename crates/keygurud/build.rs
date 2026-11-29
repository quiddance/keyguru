fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    // Cargo runs this build script before starting any application threads.
    unsafe {
        std::env::set_var("PROTOC", protoc);
    }
    tonic_build::configure().compile_protos(&["../../proto/keymapp.proto"], &["../../proto"])?;
    println!("cargo:rerun-if-changed=../../proto/keymapp.proto");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let path = std::path::PathBuf::from(std::env::var("OUT_DIR")?).join("BluetoothInfo.plist");
        std::fs::write(
            &path,
            r#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>io.keyguru.service</string><key>CFBundleName</key><string>KeyGuru Service</string><key>NSBluetoothAlwaysUsageDescription</key><string>KeyGuru connects to your Wireless Voyager in the background to control layers and lighting, show battery levels, and update firmware.</string></dict></plist>"#,
        )?;
        println!(
            "cargo:rustc-link-arg-bin=keygurud=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            path.display()
        );
    }
    Ok(())
}
