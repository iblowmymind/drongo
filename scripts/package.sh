#!/usr/bin/env bash
# Build the release files for one platform into dist/:
#
#   drongo-server-LABEL-PLATFORM.tar.gz    drongo (drongo.exe on Windows), with
#                                          drongo.service on Linux
#   drongo-manager-LABEL-PLATFORM.tar.gz   drongo-manager.exe on Windows,
#                                          Drongo Manager.app on macOS
#   drongo-manager-LABEL-PLATFORM.AppImage the Manager on Linux, with its icon
#                                          and menu entry
#   drongo-client-LABEL-PLATFORM           Drongo Client, in the same forms
#
# Usage: scripts/package.sh PLATFORM LABEL [VERSION]
#   PLATFORM  linux-x86_64, linux-arm64, macos-universal or windows-x86_64
#   LABEL     the files' version: nightly-<commit> or X.Y.Z
#   VERSION   the apps' version on macOS: nightly.<commit> or X.Y.Z
#             (default: LABEL)
#
# The server has the web Manager and the web client in it, which
# scripts/build-web.sh builds first, with the same DRONGO_BUILD_VERSION; they
# are the same for every platform.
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

for app in manager client; do
  if [ ! -d "web/dist/$app" ]; then
    echo "no web pages: run scripts/build-web.sh $app first" >&2
    exit 1
  fi
done

root=$PWD
dist=$root/dist
stage=$root/target/package/$platform
rm -rf "$stage"
mkdir -p "$stage/server" "$stage/manager" "$stage/client" "$dist"

# The apps have a Cargo.lock and a target folder each, and show
# VERSION (DRONGO_BUILD_VERSION, read by its build.rs).
build() {
  cargo build --locked --release "$@" --bin drongo
  local app
  for app in manager client; do
    DRONGO_BUILD_VERSION=$version cargo build --locked --release "$@" \
      --manifest-path "$app/Cargo.toml" --bin "drongo-$app"
  done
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

# appimage APP FILE: an app as an AppImage, packed by linuxdeploy
# (LINUXDEPLOY names a copy to use instead of downloading it).
appimage() {
  local app=$1 arch tool
  arch=$(uname -m)
  tool=${LINUXDEPLOY:-$root/target/package/linuxdeploy-$arch.AppImage}
  if [ ! -f "$tool" ]; then
    curl --fail --location --retry 3 -o "$tool.part" \
      "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$arch.AppImage"
    mv "$tool.part" "$tool"
    chmod +x "$tool"
  fi
  # A build machine need not have FUSE: the tool unpacks itself instead.
  APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$arch LDAI_OUTPUT=$2 "$tool" \
    --appdir "$stage/$app" \
    --executable "$app/target/release/drongo-$app" \
    --desktop-file "packaging/drongo-$app.desktop" \
    --icon-file "$app/src/ui/icon-256.png" --icon-filename "drongo-$app" \
    --output appimage
}

# macapp APP NAME ICON: an app as a macOS bundle for both processors.
macapp() {
  local app=$1 name=$2 bundle="$stage/$1/$2.app"
  mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
  lipo -create "$app/target/aarch64-apple-darwin/release/drongo-$app" "$app/target/x86_64-apple-darwin/release/drongo-$app" \
    -output "$bundle/Contents/MacOS/drongo-$app"
  cp "packaging/$3" "$bundle/Contents/Resources/icon.icns"
  cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>drongo-$app</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundleIdentifier</key><string>io.iblowmymind.drongo-$app</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleDisplayName</key><string>$name</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  plutil -lint "$bundle/Contents/Info.plist"
  codesign --force --sign - "$bundle"
  codesign --verify --deep --strict "$bundle"
}

# packed PART FILE...: the archive of the server or an app.  tar keeps the
# executable bit and the app bundle's layout; Windows 10 and later open
# .tar.gz with tar or File Explorer.
packed() {
  local part=$1
  local archive=$dist/drongo-$part-$label-$platform.tar.gz
  shift
  tar -czf "$archive" -C "$stage/$part" "$@"
  echo "Built $archive:"
  tar -tzvf "$archive"
}

case "$platform" in
  linux-x86_64 | linux-arm64)
    if [ "$platform" = linux-x86_64 ]; then linux_on x86_64; else linux_on aarch64; fi
    build
    cp target/release/drongo "$stage/server/drongo"
    cp packaging/drongo.service "$stage/server/drongo.service"
    packed server drongo drongo.service
    for app in manager client; do
      appimage "$app" "$dist/drongo-$app-$label-$platform.AppImage"
      echo "Built $dist/drongo-$app-$label-$platform.AppImage"
    done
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

    macapp manager "Drongo Manager" icon.icns
    macapp client "Drongo Client" client.icns
    packed manager "Drongo Manager.app"
    packed client "Drongo Client.app"
    packed server drongo
    ;;

  windows-x86_64)
    # The MSVC runtime linked in, so neither program needs the VC++
    # redistributable.
    export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="${CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS:-} -C target-feature=+crt-static"
    rustup target add x86_64-pc-windows-msvc
    build --target x86_64-pc-windows-msvc
    cp target/x86_64-pc-windows-msvc/release/drongo.exe "$stage/server/drongo.exe"
    packed server drongo.exe
    for app in manager client; do
      cp "$app/target/x86_64-pc-windows-msvc/release/drongo-$app.exe" "$stage/$app/"
      packed "$app" "drongo-$app.exe"
    done
    ;;

  *)
    echo "unknown platform $platform (linux-x86_64, linux-arm64, macos-universal, windows-x86_64)" >&2
    exit 2
    ;;
esac
