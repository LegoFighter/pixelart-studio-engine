#!/bin/sh
# Puts the engine into the desktop's menu with its icon, and makes the desktop know a game's save file (.pxge), for
# this user (nothing outside ~/.local, and the user's list of default programs):
#   ./install.sh            from the unpacked folder
set -eu
here=$(cd "$(dirname "$0")" && pwd)
apps=${XDG_DATA_HOME:-$HOME/.local/share}/applications
icons=${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps
mkdir -p "$apps" "$icons"
cp "$here/studio.pixelart.engine.png" "$icons/"
sed "s|@EXEC@|\"$here/pixelart-studio-engine\"|" "$here/studio.pixelart.engine.desktop" > "$apps/studio.pixelart.engine.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
# ("Open in Game Engine" on pixelart.studio leads here)
command -v xdg-mime >/dev/null && xdg-mime default studio.pixelart.engine.desktop x-scheme-handler/pixelart-engine 2>/dev/null || true
# a game's save file: its kind (*.pxge, and its first bytes), its icon, and a double click that opens it in the engine
mime=${XDG_DATA_HOME:-$HOME/.local/share}/mime
kinds=${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/mimetypes
mkdir -p "$mime/packages" "$kinds"
cp "$here/studio.pixelart.engine.xml" "$mime/packages/"
cp "$here/studio.pixelart.engine.png" "$kinds/application-x-pixelart-studio-game.png"
command -v update-mime-database >/dev/null && update-mime-database "$mime" 2>/dev/null || true
command -v xdg-mime >/dev/null && xdg-mime default studio.pixelart.engine.desktop application/x-pixelart-studio-game 2>/dev/null || true
echo "pixelart.studio Engine is in your menu."
