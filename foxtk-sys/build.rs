use std::error::Error;
use std::path::Path;

const COMPILE: &str = "cfoxtk";
const CAPI: &str = "src/foxtk.cpp";
const BUILD_ENV_VARS: &[&str] = &[
    "CMAKE",
    "CMAKE_TOOLCHAIN_FILE",
    "CMAKE_PREFIX_PATH",
    "CC",
    "CXX",
    "AR",
    "CFLAGS",
    "CXXFLAGS",
    "PKG_CONFIG",
    "PKG_CONFIG_PATH",
    "PKG_CONFIG_LIBDIR",
    "PKG_CONFIG_SYSROOT_DIR",
    "PKG_CONFIG_ALLOW_CROSS",
];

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
        match build_support::fox_source_dir(&extract_dir, DIST) {
            Ok(source_dir) => return Ok(source_dir),
            Err(_) => std::fs::remove_dir_all(&extract_dir)?,
        }
    }

    let archive_path = out.join(format!("{DIST}.tar.gz"));
    let archive = match std::fs::read(&archive_path) {
        Ok(archive) if build_support::sha256_hex(&archive) == SHA256 => archive,
        Ok(_) => {
            std::fs::remove_file(&archive_path)?;
            download_fox_archive(&archive_path)?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            download_fox_archive(&archive_path)?
        }
        Err(error) => return Err(error.into()),
    };
    build_support::extract_fox_archive(&archive, out, DIST, SHA256)
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
fn download_fox_archive(archive_path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    use std::time::Duration;

    let response = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()?
        .get(format!("https://distfiles.macports.org/fox/{DIST}.tar.gz"))
        .send()?
        .error_for_status()?;
    let archive = response.bytes()?.to_vec();
    let actual_sha256 = build_support::sha256_hex(&archive);
    if actual_sha256 != SHA256 {
        return Err(
            format!("SHA-256 mismatch for {DIST}: expected {SHA256}, got {actual_sha256}").into(),
        );
    }

    let temporary_path = archive_path.with_extension("tar.gz.part");
    std::fs::write(&temporary_path, &archive)?;
    std::fs::rename(temporary_path, archive_path)?;
    Ok(archive)
}

fn track_build_environment() {
    for variable in BUILD_ENV_VARS {
        println!("cargo:rerun-if-env-changed={variable}");
    }
}

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    not(feature = "nobuild")
))]
fn prepare_cmake_build_dir(
    out: &Path,
    fox_path: &Path,
    include_paths: &[std::path::PathBuf],
) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let build_dir = out.join("build");
    let cmake_cache = build_dir.join("CMakeCache.txt");
    let fingerprint_path = out.join("cmake-inputs.txt");
    let mut fingerprint = String::new();
    for variable in BUILD_ENV_VARS {
        fingerprint.push_str(variable);
        fingerprint.push('=');
        if let Some(value) = std::env::var_os(variable) {
            fingerprint.push_str(&value.to_string_lossy());
        }
        fingerprint.push('\n');
    }
    for path in include_paths {
        fingerprint.push_str("FOX_INCLUDE_DIR=");
        fingerprint.push_str(&path.to_string_lossy());
        fingerprint.push('\n');
    }

    let cache_is_reusable = cmake_cache.is_file()
        && build_support::cmake_cache_is_reusable(
            &std::fs::read_to_string(&cmake_cache)?,
            fox_path,
            "Ninja",
        )
        && std::fs::read_to_string(&fingerprint_path)
            .map(|previous| previous == fingerprint)
            .unwrap_or(false);
    if build_dir.exists() && !cache_is_reusable {
        std::fs::remove_dir_all(&build_dir)?;
    }
    std::fs::write(fingerprint_path, fingerprint)?;
    Ok(build_dir)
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
    prepare_cmake_build_dir(out, &fox_path, include_paths)?;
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
    let build_dir = prepare_cmake_build_dir(Path::new(&out), &fox_path, &[])?;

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
    track_build_environment();
    println!("cargo:rerun-if-env-changed=FOXTK_CMAKE_CACHE_CHECK");
    println!("cargo:rerun-if-env-changed=LIBCLANG_PATH");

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
    track_build_environment();
    let out = std::env::var("OUT_DIR")?;
    bindgen::Builder::default()
        .header("src/foxtk.h")
        .clang_args(native_build::compile()?)
        .generate()?
        .write_to_file(Path::new(&out).join("bindings.rs"))?;
    Ok(())
}
