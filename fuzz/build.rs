use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(instrumented)");

    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap();
    if flags
        .split('\x1f')
        .any(|flag| flag.contains("instrument-coverage"))
    {
        println!("cargo::rustc-cfg=instrumented");
    }
}
