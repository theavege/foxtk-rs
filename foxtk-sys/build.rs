mod native_build;

use std::{error::Error, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=src/registry.h");
    println!("cargo:rerun-if-changed=native_build.rs");
    println!("cargo:rerun-if-changed=build_support.rs");
    println!("cargo:rerun-if-env-changed=LIBCLANG_PATH");

    let out = std::env::var("OUT_DIR")?;
    bindgen::Builder::default()
        .header("src/foxtk.h")
        .clang_args(native_build::compile()?)
        .generate()?
        .write_to_file(Path::new(&out).join("bindings.rs"))?;
    Ok(())
}
