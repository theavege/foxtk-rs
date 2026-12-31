#!/usr/bin/env bash

function _setup
(
    if [[ -f '/etc/os-release' ]]; then
        source '/etc/os-release'
        if ! command -v ninja || ! command -v cmake || ! command -v pkg-config || ! command -v fox-config || ! command -v clang++ || ! command -v shellcheck || ! command -v shfmt; then
            case ${ID:?} in
                debian | ubuntu)
                    sudo apt-get update
                    sudo apt-get install -y shfmt shellcheck ninja-build cmake pkg-config clang libclang-dev build-essential \
                        libx11-dev libxext-dev libxft-dev libxrender-dev libfontconfig1-dev libfreetype-dev \
                        libjpeg-dev libpng-dev libtiff-dev libxi-dev libxcursor-dev libfox-1.6-dev libpipewire-0.3-dev xvfb
                    ;;
                fedora | alma)
                    sudo dnf install -y shfmt ShellCheck ninja-build cmake pkgconf-pkg-config clang llvm-devel gcc-c++ \
                        libX11-devel libXext-devel libXft-devel libXrender-devel fontconfig-devel freetype-devel \
                        libjpeg-turbo-devel libpng-devel libtiff-devel libXi-devel libXcursor-devel fox-devel pipewire-devel xorg-x11-server-Xvfb
                    ;;
            esac 1>/dev/null
        fi
        shellcheck --external-sources "${0}"
        shfmt -ci -fn -i 4 -d "${0}"
    fi
)

function _rust
(
    declare cmd='cargo' features='--features=game'
    if ! command -v cargo; then
        sudo apt install -y {cargo,rustfmt}-1.85 rust-1.85-clippy
        cmd="$(command -v cargo-1.85)"
    fi
    # Release, not dev: dev would compile FOX a second time. These tests do not
    # open a display. The runtime test stays under xvfb in the workflow.
    "${cmd}" test --locked -p foxtk --lib --release
    "${cmd}" fmt --check --all
    "${cmd}" build --locked --examples "${features}" --release
    "${cmd}" clippy --locked --release --examples "${features}" --quiet
    "${cmd}" doc --locked --release --no-deps
)

set -xeuo pipefail

if ((${#})); then
    case ${1} in
        setup) _setup ;;
        build) _rust ;;
    esac
fi
