#!/usr/bin/env bash
# Build the release files for one platform into dist/:
#
#   drongo-server-LABEL-PLATFORM.tar.gz    drongo (drongo.exe on Windows), with
#                                          drongo.service on Linux
#   drongo-manager-LABEL-PLATFORM.tar.gz   drongo-manager.exe on Windows,
#                                          Drongo Manager.app on macOS
#   drongo-manager-LABEL-PLATFORM.AppImage the Manager on Linux, with its icon
#                                          and menu entry
#
# Usage: scripts/package.sh PLATFORM LABEL [VERSION]
#   PLATFORM  linux-x86_64, linux-arm64, macos-universal or windows-x86_64
#   LABEL     the files' version: nightly-<commit> or X.Y.Z
#   VERSION   the Manager app's version on macOS: nightly.<commit> or X.Y.Z
#             (default: LABEL)
#
# The server has the web Manager in it, which scripts/build-web.sh builds
# first, with the same DRONGO_BUILD_VERSION; it is the same for every
# platform.
#
# The Executive client (drongo-executive) is left out: any Telnet client
# reaches the Executive.  `cargo build --release` still builds it.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ $# -lt 2 ] || [ $# -gt 3 ]; then
  echo "usage: $0 PLATFORM LABEL [VERSION]" >&2
  exit 2
fi
platform=$1
label=$2
version=${3:-$2}
case "$label$version" in
  */* | *' '* | '') echo "LABEL and VERSION must be plain names" >&2; exit 2 ;;
esac

if [ ! -d web/dist/manager ]; then
  echo "no web Manager: run scripts/build-web.sh first" >&2
  exit 1
fi

root=$PWD
dist=$root/dist
stage=$root/target/package/$platform
rm -rf "$stage"
mkdir -p "$stage/server" "$stage/manager" "$dist"

# The manager has its own Cargo.lock and target folder, and shows
# VERSION (DRONGO_BUILD_VERSION, read by its build.rs).
build() {
  cargo build --locked --release "$@" --bin drongo
  DRONGO_BUILD_VERSION=$version cargo build --locked --release "$@" \
    --manifest-path manager/Cargo.toml --bin drongo-manager
}

# A Linux archive is built on its own architecture, so that a mislabelled
# runner shows here rather than in a user's download.
linux_on() {
  local machine
  machine=$(uname -m)
  if [ "$machine" != "$1" ]; then
    echo "$platform must be built on $1; this machine is $machine" >&2
    exit 1
  fi
}

# The Manager as an AppImage, packed by linuxdeploy (LINUXDEPLOY names a
# copy to use instead of downloading it).
appimage() {
  local arch tool
  arch=$(uname -m)
  tool=${LINUXDEPLOY:-$root/target/package/linuxdeploy-$arch.AppImage}
  if [ ! -f "$tool" ]; then
    curl --fail --location --retry 3 -o "$tool.part" \
      "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$arch.AppImage"
    mv "$tool.part" "$tool"
    chmod +x "$tool"
  fi
  # A build machine need not have FUSE: the tool unpacks itself instead.
  APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$arch LDAI_OUTPUT=$1 "$tool" \
    --appdir "$stage/manager" \
    --executable manager/target/release/drongo-manager \
    --desktop-file packaging/drongo-manager.desktop \
    --icon-file manager/src/ui/icon-256.png --icon-filename drongo-manager \
    --output appimage
}

manager=$dist/drongo-manager-$label-$platform.tar.gz
case "$platform" in
  linux-x86_64 | linux-arm64)
    if [ "$platform" = linux-x86_64 ]; then linux_on x86_64; else linux_on aarch64; fi
    build
    cp target/release/drongo "$stage/server/drongo"
    cp packaging/drongo.service "$stage/server/drongo.service"
    server_files=(drongo drongo.service)
    manager=$dist/drongo-manager-$label-$platform.AppImage
    appimage "$manager"
    ;;

  macos-universal)
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
      rustup target add "$target"
      build --target "$target"
    done
    lipo -create target/aarch64-apple-darwin/release/drongo target/x86_64-apple-darwin/release/drongo \
      -output "$stage/server/drongo"
    codesign --force --sign - "$stage/server/drongo"

    app="$stage/manager/Drongo Manager.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    lipo -create manager/target/aarch64-apple-darwin/release/drongo-manager manager/target/x86_64-apple-darwin/release/drongo-manager \
      -output "$app/Contents/MacOS/drongo-manager"
    cp packaging/icon.icns "$app/Contents/Resources/icon.icns"
    cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>drongo-manager</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundleIdentifier</key><string>io.iblowmymind.drongo-manager</string>
<key>CFBundleName</key><string>Drongo Manager</string>
<key>CFBundleDisplayName</key><string>Drongo Manager</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    plutil -lint "$app/Contents/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --deep --strict "$app"
    server_files=(drongo)
    manager_files=("Drongo Manager.app")
    ;;

  windows-x86_64)
    # The MSVC runtime linked in, so neither program needs the VC++
    # redistributable.
    export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="${CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS:-} -C target-feature=+crt-static"
    rustup target add x86_64-pc-windows-msvc
    build --target x86_64-pc-windows-msvc
    cp target/x86_64-pc-windows-msvc/release/drongo.exe "$stage/server/drongo.exe"
    cp manager/target/x86_64-pc-windows-msvc/release/drongo-manager.exe "$stage/manager/drongo-manager.exe"
    server_files=(drongo.exe)
    manager_files=(drongo-manager.exe)
    ;;

  *)
    echo "unknown platform $platform (linux-x86_64, linux-arm64, macos-universal, windows-x86_64)" >&2
    exit 2
    ;;
esac

# tar keeps the executable bit and the app bundle's layout; Windows 10 and
# later open .tar.gz with tar or File Explorer.
server=$dist/drongo-server-$label-$platform.tar.gz
tar -czf "$server" -C "$stage/server" "${server_files[@]}"
echo "Built $server:"
tar -tzvf "$server"
if [[ $manager == *.tar.gz ]]; then
  tar -czf "$manager" -C "$stage/manager" "${manager_files[@]}"
  echo "Built $manager:"
  tar -tzvf "$manager"
else
  echo "Built $manager"
fi
