fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    // Cargo runs this build script before starting any application threads.
    unsafe {
        std::env::set_var("PROTOC", protoc);
    }
    tonic_build::configure().compile_protos(&["../../proto/keymapp.proto"], &["../../proto"])?;
    println!("cargo:rerun-if-changed=../../proto/keymapp.proto");
    Ok(())
}
