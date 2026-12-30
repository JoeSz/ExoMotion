#!/usr/bin/env bash
# Puts the skins into the folder of a finished program: packaging/skins.sh FOLDER
# They are those of all Exo programs, in the repository exocommon beside this one.
exec bash "$(dirname "$0")/../../exocommon/tools/pack-skins.sh" "$1"
