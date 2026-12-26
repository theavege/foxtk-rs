use std::error::Error;

#[path = "native_build.rs"]
mod native_build;

fn main() -> Result<(), Box<dyn Error>> {
    bindgen::Builder::default()
        .header("src/foxtk.h")
        .clang_args(native_build::compile()?)
        .generate()?
        .write_to_file(
            std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("bindings.rs"),
        )?;
    Ok(())
}
