#!/usr/bin/env bash
# packaging/appimage.sh [OUTPUT_FOLDER] : exomotion-VERSION-linux-x86_64.AppImage, one file with Qt, mpv and ffmpeg that runs without installing anything.
# Run it in the project folder after `cargo build --release --workspace`. What is built on an older system also runs on newer ones, not the other way round:
# the releases are built on Debian 13 (.github/workflows/build.yml).
#
# Where things are, when it is not Debian (all of them may be left out):
#   BUILT        the folder with the programs             target/release
#   QT_PLUGINS   the plugins of Qt 6                       /usr/lib/x86_64-linux-gnu/qt6/plugins
#   MPV          the folder of bin/ffmpeg, lib/libmpv.so.2 /usr
#   APPIMAGETOOL https://github.com/AppImage/appimagetool  appimagetool
#   RUNTIME      the start part of AppImages, else appimagetool loads it
set -euo pipefail
BUILT="${BUILT:-target/release}"; QT_PLUGINS="${QT_PLUGINS:-/usr/lib/x86_64-linux-gnu/qt6/plugins}"; MPV="${MPV:-/usr}"; APPIMAGETOOL="${APPIMAGETOOL:-appimagetool}"
OUTPUT="$(mkdir -p "${1:-dist}" && cd "${1:-dist}" && pwd)"; HERE="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
die() { printf 'appimage: %s\n' "$1" >&2; exit 1; }
[ "$("$BUILT/exomotion" --version)" = "ExoMotion $VERSION" ] || die "$BUILT/exomotion is not version $VERSION"
readelf -d "$BUILT/libexomotion_app.so" | grep -q 'RPATH.*ORIGIN' || die "the program does not look into its own folder (build.rs)"
readelf -d "$BUILT/exomotion" | grep -q 'RPATH.*lib/exomotion' || die "the starter does not look into lib/exomotion (build.rs)"
library() { # its place, by its name
  local place="$MPV/lib/$1"; [ -f "$place" ] || place="$(ldconfig -p | awk -v name="$1" '$1 == name { print $NF; exit }')"
  if [ -f "$place" ]; then readlink -f "$place"; fi
}

W="$(mktemp -d "${TMPDIR:-/tmp}/exomotion.XXXXXX")"; trap 'rm -rf "${W:?}"' EXIT
APP="$W/ExoMotion.AppDir"; BIN="$APP/usr/bin"; LIB="$APP/usr/lib/exomotion"; LICENSES="$APP/usr/share/licenses"; mkdir -p "$BIN" "$LIB/bin" "$LICENSES"
install -m 755 "$BUILT/exomotion" "$BIN/"; install -m 755 "$BUILT/libexomotion_app.so" "$LIB/"
for plugin in recorder cutter cast remote example-film-card; do
  install -D -m 755 "$BUILT/$plugin" "$BIN/plugins/$plugin/$plugin"; install -m 644 "plugins/$plugin/plugin.toml" "$BIN/plugins/$plugin/"
done
bash "$HERE/skins.sh" "$BIN"; install -m 644 README.md LICENSE "$LICENSES/"

files=("$BUILT/libexomotion_app.so" "$MPV/bin/ffmpeg" "$MPV/bin/ffprobe" "$(library libmpv.so.2)")
# (SDL2 of today opens SDL3 only when it runs: nothing else tells that it is needed.)
sdl="$(library libSDL3.so.0)"; [ -z "$sdl" ] || { install -m 755 "$sdl" "$LIB/libSDL3.so.0"; files+=("$sdl"); }
for name in platforms/libqxcb.so platforms/libqwayland.so platforms/libqwayland-generic.so platforms/libqwayland-egl.so platforms/libqoffscreen.so \
  platformthemes/libqxdgdesktopportal.so platforminputcontexts/libcomposeplatforminputcontextplugin.so platforminputcontexts/libibusplatforminputcontextplugin.so \
  xcbglintegrations/libqxcb-egl-integration.so xcbglintegrations/libqxcb-glx-integration.so wayland-shell-integration/libxdg-shell.so \
  wayland-graphics-integration-client/libqt-plugin-wayland-egl.so wayland-graphics-integration-client/libdmabuf-server.so \
  wayland-decoration-client/libbradient.so wayland-decoration-client/libadwaita.so iconengines/libqsvgicon.so imageformats/libqsvg.so imageformats/libqico.so \
  styles/breeze6.so styles/breeze.so; do
  if [ -f "$QT_PLUGINS/$name" ]; then
    install -D -m 755 "$QT_PLUGINS/$name" "$LIB/qt6/plugins/$name"; files+=("$QT_PLUGINS/$name")
  else
    echo "left out, not installed here: $name"
  fi
done
printf '[Paths]\nPrefix = ../lib/exomotion\nPlugins = qt6/plugins\n' > "$BIN/qt.conf"
install -m 755 "$(readlink -f "$MPV/bin/ffmpeg")" "$LIB/bin/ffmpeg"; install -m 755 "$(readlink -f "$MPV/bin/ffprobe")" "$LIB/bin/ffprobe"; install -m 755 "$(library libmpv.so.2)" "$LIB/libmpv.so.2"
LD_LIBRARY_PATH="$([ "$MPV" = /usr ] || echo "$MPV/lib:$MPV/lib/pulseaudio")" python3 "$HERE/libraries.py" "$LIB" "${files[@]}"

# Only these two get the folder of the libraries: what else is started from here (the browser, GStreamer) keeps those of the system.
for name in ffmpeg ffprobe; do
  printf '#!/bin/sh\nhere="$(dirname "$(readlink -f "$0")")/../lib/exomotion"\nLD_LIBRARY_PATH="$here" exec "$here/bin/%s" "$@"\n' "$name" > "$BIN/$name"; chmod 755 "$BIN/$name"
done
cat > "$APP/AppRun" <<'RUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
# Where the drivers of the graphics card for videos lie: in Arch, Fedora and Debian.
: "${LIBVA_DRIVERS_PATH:=/usr/lib/dri:/usr/lib64/dri:/usr/lib/x86_64-linux-gnu/dri}"
export LIBVA_DRIVERS_PATH
exec "$here/usr/bin/exomotion" "$@"
RUN
chmod 755 "$APP/AppRun"
cp ui/icons/app/viewfinder-record.svg "$APP/exomotion.svg"; rsvg-convert -w 256 -h 256 "$APP/exomotion.svg" -o "$APP/.DirIcon"
system="$(sed -n 's/^PRETTY_NAME="\(.*\)"$/\1/p' /etc/os-release)"
{ echo "The libraries in usr/lib/exomotion come from the packages of $system; only the place where they look for each other was changed."
  echo "Their sources: https://packages.debian.org/source/trixie/ (Debian), https://archlinux.org/packages (Arch Linux)"; echo; ls "$LIB" | grep '\.so'; } > "$LICENSES/LIBRARIES.txt"
if [ "$MPV" != /usr ]; then
  cp -r "$MPV/share/licenses" "$LICENSES/packages"
elif command -v dpkg > /dev/null; then # The licenses of just these packages. (dpkg says no to files that are not from a package: ours.)
  for file in "${files[@]}" "$LIB"/*.so*; do { ldconfig -p | awk -v name="$(basename "$file")" '$1 == name { print $NF; exit }'; echo "$file"; } | xargs -r -n1 readlink -f | xargs -r dpkg -S 2> /dev/null | cut -d: -f1 || true; done |
    sort -u | while read -r package; do [ ! -f "/usr/share/doc/$package/copyright" ] || install -D -m 644 "/usr/share/doc/$package/copyright" "$LICENSES/packages/$package.txt"; done
fi
cat > "$APP/exomotion.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=ExoMotion
GenericName=Video Player
Comment=Plays videos and music, and records the screen
Exec=exomotion %F
Icon=exomotion
Categories=AudioVideo;Player;Video;
MimeType=video/x-matroska;video/mp4;video/webm;video/quicktime;video/x-msvideo;video/mpeg;audio/mpeg;audio/flac;audio/ogg;audio/mp4;
X-AppImage-Version=$VERSION
DESKTOP
name="exomotion-$VERSION-linux-x86_64.AppImage"
# (It unpacks itself: works without FUSE, too.)
ARCH=x86_64 VERSION="$VERSION" "$APPIMAGETOOL" --appimage-extract-and-run --no-appstream ${RUNTIME:+--runtime-file "$RUNTIME"} "$APP" "$W/$name" > "$W/told.txt" 2>&1 || { cat "$W/told.txt" >&2; exit 1; }
chmod 755 "$W/$name"; mv -f "$W/$name" "$OUTPUT/$name"
# (objdump says no to what is not a program, such as our two start scripts.)
needs="$(find "$APP" -type f \( -name '*.so*' -o -path '*/bin/*' \) -print0 | { xargs -0 objdump -T 2> /dev/null || true; } | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1)"
echo "$name: $(du -m "$OUTPUT/$name" | cut -f1) MB, unpacked $(du -sm "$APP" | cut -f1) MB, needs glibc ${needs#GLIBC_} or newer"
