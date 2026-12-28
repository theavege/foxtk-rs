use std::error::Error;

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
use std::path::Path;

const COMPILE: &str = "cfoxtk";
const CAPI: &str = "src/foxtk.cpp";
const BUILD_ENV_VARS: &[&str] = &[
    "CMAKE",
    "CMAKE_MAKE_PROGRAM",
    "CMAKE_TOOLCHAIN_FILE",
    "CMAKE_PREFIX_PATH",
    "CC",
    "CXX",
    "AR",
    "CFLAGS",
    "CXXFLAGS",
    "NINJA",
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
    make_program: Option<&Path>,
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
    if let Some(make_program) = make_program {
        fingerprint.push_str("CMAKE_MAKE_PROGRAM=");
        fingerprint.push_str(&make_program.to_string_lossy());
        fingerprint.push('\n');
    }

    let fingerprint_matches = match std::fs::read_to_string(&fingerprint_path) {
        Ok(previous) => previous == fingerprint,
        // Caches made before the fingerprint was introduced remain reusable
        // when their source and generator match.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => return Err(error.into()),
    };
    let cache_is_reusable = cmake_cache.is_file()
        && build_dir.join("build.ninja").is_file()
        && build_support::cmake_cache_is_reusable(
            &std::fs::read_to_string(&cmake_cache)?,
            fox_path,
            "Ninja",
        )
        && fingerprint_matches;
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
    prepare_cmake_build_dir(out, &fox_path, include_paths, None)?;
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
    println!("cargo:rerun-if-changed=native_build.rs");
    Ok(())
}

#[cfg(all(target_os = "macos", not(feature = "nobuild")))]
fn compile_macos_bundled() -> Result<Vec<String>, Box<dyn Error>> {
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

#[cfg(all(target_os = "linux", not(feature = "nobuild")))]
fn compile_linux_bundled() -> Result<Vec<String>, Box<dyn Error>> {
    let out = std::env::var("OUT_DIR")?;
    let fox_path = fox_source_dir(Path::new(&out))?;
    let mut include_paths = vec![fox_path.join("include")];
    let mut link_paths = Vec::new();
    let mut libraries = Vec::new();

    for package in [
        "x11",
        "xext",
        "xft",
        "xrender",
        "fontconfig",
        "freetype2",
        "libjpeg",
        "libpng",
        "libtiff-4",
    ] {
        let dependencies = pkg_config::Config::new()
            .statik(true)
            .cargo_metadata(false)
            .probe(package)?;
        for path in dependencies.include_paths {
            if !include_paths.contains(&path) {
                include_paths.push(path);
            }
        }
        for path in dependencies.link_paths {
            if !link_paths.contains(&path) {
                link_paths.push(path);
            }
        }
        for library in dependencies.libs {
            if !libraries.contains(&library) {
                libraries.push(library);
            }
        }
    }

    build_from_source(Path::new(&out), &include_paths)?;
    for path in link_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    for library in libraries {
        println!("cargo:rustc-link-lib=dylib={library}");
    }

    Ok(include_paths
        .iter()
        .map(|path| format!("-I{}", path.display()))
        .collect())
}

#[cfg(all(target_os = "linux", feature = "nobuild"))]
fn compile_nobuild() -> Result<Vec<String>, Box<dyn Error>> {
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
    println!("cargo:rerun-if-changed=native_build.rs");
    Ok(includes)
}

#[cfg(all(target_os = "windows", not(feature = "nobuild")))]
fn find_ninja() -> Result<std::path::PathBuf, Box<dyn Error>> {
    for variable in ["CMAKE_MAKE_PROGRAM", "NINJA"] {
        if let Some(path) = std::env::var_os(variable).map(std::path::PathBuf::from) {
            if path.is_file() {
                return Ok(path);
            }
        }
    }

    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join("ninja.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    let program_files = std::env::var_os("ProgramFiles(x86)")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Program Files (x86)"));
    let vswhere = program_files.join("Microsoft Visual Studio/Installer/vswhere.exe");
    let output = std::process::Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.CMake.Project",
            "-find",
            r"Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja\ninja.exe",
        ])
        .output()?;
    if output.status.success() {
        if let Some(path) = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .find(|path| !path.is_empty())
        {
            let path = std::path::PathBuf::from(path);
            if path.is_file() {
                return Ok(path);
            }
        }
    }

    Err("Ninja was not found on PATH or in the selected Visual Studio installation".into())
}

#[cfg(all(target_os = "windows", not(feature = "nobuild")))]
fn compile_windows() -> Result<Vec<String>, Box<dyn Error>> {
    let out = std::env::var("OUT_DIR")?;
    let fox_path = fox_source_dir(Path::new(&out))?;
    let ninja = find_ninja()?;
    let build_dir = prepare_cmake_build_dir(Path::new(&out), &fox_path, &[], Some(&ninja))?;

    cmake::Config::new("src")
        .define("FOX_PATH", fox_path)
        .define("CMAKE_MAKE_PROGRAM", ninja)
        .define("CMAKE_CXX_FLAGS_DEBUG", "/Z7 /Ob0 /Od /RTC1")
        .generator("Ninja")
        .build_target("all")
        .always_configure(false)
        .build();
    println!(
        "cargo:warning=foxtk-sys-cmake-build-dir={}",
        build_dir.display()
    );
    println!("cargo:rerun-if-env-changed=FOXTK_CMAKE_CACHE_CHECK");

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
    println!("cargo:rerun-if-changed=native_build.rs");
    Ok(Vec::new())
}

#[cfg(all(target_os = "windows", feature = "nobuild"))]
fn compile_unsupported_nobuild() -> Result<Vec<String>, Box<dyn Error>> {
    Err("the `nobuild` feature is currently supported only on Linux".into())
}

#[cfg(all(target_os = "macos", feature = "nobuild"))]
fn compile_unsupported_nobuild() -> Result<Vec<String>, Box<dyn Error>> {
    Err("the `nobuild` feature is currently supported only on Linux".into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn compile_unsupported_platform() -> Result<Vec<String>, Box<dyn Error>> {
    Err(format!(
        "foxtk-sys currently supports Linux, macOS, and Windows; target OS is {}",
        std::env::var("CARGO_CFG_TARGET_OS")?
    )
    .into())
}

pub fn compile() -> Result<Vec<String>, Box<dyn Error>> {
    track_build_environment();
    let host = std::env::var("HOST")?;
    let target = std::env::var("TARGET")?;
    if host != target {
        return Err(format!(
            "cross-compilation from {host} to {target} is not supported; build the native target or provide a dedicated cross toolchain"
        )
        .into());
    }

    #[cfg(all(target_os = "linux", not(feature = "nobuild")))]
    return compile_linux_bundled();

    #[cfg(all(target_os = "macos", not(feature = "nobuild")))]
    return compile_macos_bundled();

    #[cfg(all(target_os = "linux", feature = "nobuild"))]
    return compile_nobuild();

    #[cfg(all(target_os = "windows", not(feature = "nobuild")))]
    return compile_windows();

    #[cfg(all(any(target_os = "windows", target_os = "macos"), feature = "nobuild"))]
    return compile_unsupported_nobuild();

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    return compile_unsupported_platform();
}
