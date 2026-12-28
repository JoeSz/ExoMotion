#!/usr/bin/env bash
# packaging/appimage-check.sh APPIMAGE : unpacks it into a folder of its own, and looks whether it starts and plays a film with its own Qt, mpv and ffmpeg.
# Needs xvfb-run and desktop-file-validate.
set -euo pipefail
APPIMAGE="$(readlink -f "$1")"; W="$(mktemp -d "${TMPDIR:-/tmp}/exomotion-check.XXXXXX")"; trap 'rm -rf "${W:?}"' EXIT
cd "$W"
"$APPIMAGE" --appimage-extract > /dev/null
desktop-file-validate squashfs-root/exomotion.desktop
squashfs-root/AppRun --version
squashfs-root/usr/bin/ffmpeg -version > ffmpeg.txt; head -n 1 ffmpeg.txt
squashfs-root/usr/bin/ffmpeg -v error -f lavfi -i testsrc2=duration=30 -c:v libx264 film.mkv
code=0
EXOMOTION_MPV_LOG="$W/mpv.log" LIBGL_ALWAYS_SOFTWARE=1 timeout 20 xvfb-run -a squashfs-root/AppRun film.mkv > told.txt 2>&1 || code=$?
# 124: still running when the time was up. The film has to have a picture, too.
if [ "$code" -ne 124 ] || ! grep -q "first video frame after restart" mpv.log; then
  echo "error: the AppImage does not play the film (code $code)"; tail -n 20 told.txt; [ ! -f mpv.log ] || tail -n 20 mpv.log
  exit 1
fi
grep -m 1 "VO:" mpv.log || true
echo "plays"
