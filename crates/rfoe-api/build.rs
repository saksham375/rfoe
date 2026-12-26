/// Build script for rfoe-api.
///
/// Compiles the `proto/rfoe.proto` file into Rust gRPC client/server stubs
/// using tonic-build. The generated code is placed in OUT_DIR and included
/// via `include!(concat!(env!("OUT_DIR"), "/rfoe.rs"))`.

fn main() {
    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .compile_protos(
            &["proto/rfoe.proto"],
            &["proto"],
        )
        .expect("Failed to compile gRPC protobuf definitions");
}
