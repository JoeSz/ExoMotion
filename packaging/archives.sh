#!/usr/bin/env bash
# packaging/archives.sh OUTPUT_FOLDER : the archives without mpv, after `cargo build --release --workspace` for both systems (as in .github/workflows/build.yml)
#   exomotion-VERSION-linux-x86_64.tar.gz    needs Qt 6 and mpv of the system
#   exomotion-VERSION-windows-x86_64.zip     mpv is loaded by a button, or put beside it
set -euo pipefail
OUTPUT="$(mkdir -p "$1" && cd "$1" && pwd)"; HERE="$(cd "$(dirname "$0")" && pwd)"; BUILT="${BUILT:-target}"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
W="$(mktemp -d)"; trap 'rm -rf "${W:?}"' EXIT
for system in linux windows; do
  folder="$W/$system/exomotion"; mkdir -p "$folder"; from="$BUILT/release"; ending=""
  if [ "$system" = windows ]; then from="$BUILT/x86_64-pc-windows-gnu/release"; ending=.exe; fi
  install -m 755 "$from/exomotion$ending" "$folder/"
  # (A scanner takes the example for a virus on Windows, which is a false alarm: until that is settled it is only in the archive for Linux.)
  example=example-film-card; [ "$system" = linux ] || example=""
  for plugin in recorder cutter cast remote $example; do
    install -D -m 755 "$from/$plugin$ending" "$folder/plugins/$plugin/$plugin$ending"; install -m 644 "plugins/$plugin/plugin.toml" "$folder/plugins/$plugin/"
  done
  # The program itself, which the small one loads (src/starter.rs): beside it, as in the other Exo programs.
  [ "$system" = windows ] || install -m 644 "$from/libexomotion_app.so" "$folder/exomotion.app"
  bash "$HERE/skins.sh" "$folder"; install -m 644 README.md LICENSE "$folder/"
done
if x86_64-w64-mingw32-objdump -p "$W/windows/exomotion/exomotion.exe" | grep -iE 'DLL Name: (libgcc|libstdc|libwinpthread)'; then echo "it needs a library of MinGW" >&2; exit 1; fi
tar --create --owner=0 --group=0 --numeric-owner -C "$W/linux" exomotion | gzip -9 > "$OUTPUT/exomotion-$VERSION-linux-x86_64.tar.gz"
rm -f "$OUTPUT/exomotion-$VERSION-windows-x86_64.zip"; (cd "$W/windows" && zip -q -9 -X -r "$OUTPUT/exomotion-$VERSION-windows-x86_64.zip" exomotion)
ls -la "$OUTPUT"
