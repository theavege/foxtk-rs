use std::error::Error;
use std::path::Path;

const COMPILE: &str = "cfoxtk";

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
#[path = "build_support.rs"]
mod build_support;

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]

const CAPI: &str = "src/foxtk.cpp";
#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
const DIST: &str = "fox-1.6.59";
#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
const SHA256: &str = "48f33d2dd5371c2d48f6518297f0ef5bbf3fcd37719e99f815dc6fc6e0f928ae";

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
fn fox_source_dir(out: &Path) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let extract_dir = out.join(DIST);
    if extract_dir.exists() {
        return build_support::fox_source_dir(&extract_dir, DIST);
    }

    let archive_path = out.join(format!("{DIST}.tar.gz"));
    let response =
        reqwest::blocking::get(format!("https://distfiles.macports.org/fox/{DIST}.tar.gz"))?
            .error_for_status()?;
    let archive = response.bytes()?;
    std::fs::write(&archive_path, &archive)?;
    build_support::extract_fox_archive(&archive, out, DIST, SHA256)
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    not(feature = "nobuild")
))]
fn build_from_source(
    out: &Path,
    include_paths: &[std::path::PathBuf],
) -> Result<(), Box<dyn Error>> {
    let fox_path = fox_source_dir(out)?;
    let include_paths = include_paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(";");
    cmake::Config::new("src")
        .define("FOX_PATH", fox_path)
        .define("FOX_INCLUDE_DIRS", include_paths)
        .generator("Ninja")
        .build_target("all")
        .always_configure(false)
        .build();
    println!("cargo:rustc-link-search=native={}/build", out.display());
    println!("cargo:rustc-link-lib=static={COMPILE}");
    #[cfg(target_os = "linux")]
    println!("cargo:rustc-link-lib=dylib=stdc++");
    #[cfg(target_os = "macos")]
    println!("cargo:rustc-link-lib=dylib=c++");
    println!("cargo:rerun-if-changed={CAPI}");
    println!("cargo:rerun-if-changed=src/foxtk.h");
    println!("cargo:rerun-if-changed=src/CMakeLists.txt");
    println!("cargo:rerun-if-changed=build.rs");
    Ok(())
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos"),
    not(feature = "nobuild")
))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    let out = std::env::var("OUT_DIR")?;
    let dependencies = pkg_config::Config::new()
        .statik(true)
        .cargo_metadata(false)
        .probe("fox")?;
    build_from_source(Path::new(&out), &dependencies.include_paths)?;
    for path in dependencies.link_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    for library in dependencies
        .libs
        .iter()
        .filter(|library| *library != "FOX-1.6")
    {
        println!("cargo:rustc-link-lib=dylib={library}");
    }
    Ok(Vec::new())
}

#[cfg(all(target_os = "linux", feature = "nobuild"))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    let mut includes = Vec::new();
    for dir in pkg_config::probe_library("fox")?.include_paths {
        includes.push(format!("-I{}", dir.display()));
    }
    cc::Build::new()
        .cpp(true)
        .file(CAPI)
        .flags(&includes)
        .compile(COMPILE);
    println!("cargo:rerun-if-changed={CAPI}");
    println!("cargo:rerun-if-changed=src/foxtk.h");
    println!("cargo:rerun-if-changed=build.rs");
    Ok(includes)
}

#[cfg(all(target_os = "windows", not(feature = "nobuild")))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    let out = std::env::var("OUT_DIR")?;
    let fox_path = fox_source_dir(Path::new(&out))?;
    let build_dir = Path::new(&out).join("build");
    let cmake_cache = build_dir.join("CMakeCache.txt");
    if cmake_cache.exists()
        && !build_support::cmake_cache_is_reusable(
            &std::fs::read_to_string(&cmake_cache)?,
            &fox_path,
            "Ninja",
        )
    {
        // A cache from another source tree is not safely reusable. Remove the
        // complete generated directory so Ninja cannot retain stale rules.
        std::fs::remove_dir_all(&build_dir)?;
    }

    cmake::Config::new("src")
        .define("FOX_PATH", fox_path)
        .generator("Ninja")
        .build_target("all")
        .always_configure(false)
        .build();
    println!(
        "cargo:warning=foxtk-sys-cmake-build-dir={}",
        build_dir.display()
    );
    for variable in [
        "FOXTK_CMAKE_CACHE_CHECK",
        "CMAKE_TOOLCHAIN_FILE",
        "CMAKE_PREFIX_PATH",
        "CC",
        "CXX",
        "CFLAGS",
        "CXXFLAGS",
        "LIBCLANG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
    }

    println!("cargo:rustc-link-search=native={}/build", out);
    println!("cargo:rustc-link-lib=static={COMPILE}");
    for library in [
        "AdvAPI32", "ComCtl32", "Gdi32", "Imm32", "Mpr", "MSImg32", "User32", "WinSpool", "WSock32",
    ] {
        println!("cargo:rustc-link-lib=dylib={library}");
    }
    println!("cargo:rerun-if-changed={CAPI}");
    println!("cargo:rerun-if-changed=src/foxtk.h");
    println!("cargo:rerun-if-changed=src/CMakeLists.txt");
    println!("cargo:rerun-if-changed=build.rs");

    Ok(Vec::new())
}

#[cfg(all(target_os = "windows", feature = "nobuild"))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    Err("the `nobuild` feature is currently supported only on Linux".into())
}

#[cfg(all(target_os = "macos", feature = "nobuild"))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    Err("the `nobuild` feature is currently supported only on Linux".into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    Err(format!(
        "foxtk-sys currently supports Linux, macOS, and Windows; target OS is {}",
        std::env::var("CARGO_CFG_TARGET_OS")?
    )
    .into())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=src/registry.h");
    println!("cargo:rerun-if-env-changed=LIBCLANG_PATH");
    let out = std::env::var("OUT_DIR")?;
    bindgen::Builder::default()
        .header("src/foxtk.h")
        .clang_args(compile()?)
        .generate()?
        .write_to_file(Path::new(&out).join("bindings.rs"))?;
    Ok(())
}
