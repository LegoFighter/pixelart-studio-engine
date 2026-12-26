# Packaging: what the system knows about the Engine

Two things lead from the system into the Engine: the link `pixelart-engine://open/<project>` ("Open in Game Engine"
on pixelart.studio) and a game's save file, `<name>.pxge` (`crates/pxs-pxge/FORMAT.md`). Both arrive as the program's
argument; a second start hands them to the app that runs (`crates/pxs-editor/src/link.rs`).

| | the link | a save file |
|---|---|---|
| kind | scheme `pixelart-engine` | MIME type `application/x-pixelart-studio-game`, ending `.pxge`, first bytes `PXGE\r\n\x1a\n` |
| as an argument | the link | the file's path, or a `file://` address |

## Linux: done

`scripts/build-linux.sh` puts `install.sh`, `studio.pixelart.engine.desktop` and `studio.pixelart.engine.xml` into
the folder; `./install.sh` works for the one user, inside `~/.local/share` (or `XDG_DATA_HOME`):

- the menu entry with the icon (`applications/`, `icons/hicolor/256x256/apps/`),
- the kind of file (`mime/packages/studio.pixelart.engine.xml`, then `update-mime-database`): by its ending and
  by its first bytes, so a renamed save file is still known,
- the file's icon (`icons/hicolor/256x256/mimetypes/application-x-pixelart-studio-game.png`, the Engine's logo),
- the Engine as the program for both (`xdg-mime default`, which writes the user's `mimeapps.list`).

Tried on Fedora (KDE): GLib (`gio info`) and KDE (`kmimetypefinder5`) name the type for a save
file and for a renamed one, and `gio mime` names the Engine as its program. Not tried: a real double click in a file
manager, and other desktops.

Not there:

- A picture of the game as the file's thumbnail. A save file carries one (`pxs_pxge::peek_file` reads it without
  unpacking the game); a thumbnailer is a small program plus a `.thumbnailer` file for GNOME and a plugin for KDE.
- A file dropped onto the window under Wayland: winit 0.30 hands on drops under X11 only. "Open file…" and a double
  click work under both.
- Packages (`.deb`, `.rpm`, Flatpak): there are none; a Flatpak would name the MIME type in its manifest and ship
  the same XML.

## Windows: still to do

The package is a zip. Its programs are built on Windows (`scripts/build-windows.ps1`) and packed by
`EXES=<folder> scripts/build-windows.sh`. On Windows 11 it was started with a game, and an AI looked at that game and
played it over `--mcp` (2026-12-26); the player's picture is the one of Linux in every pixel. The programs are not
signed, so Windows asks before the first start ("More info", "Run anyway").

There is no installer, so nothing tells Windows about `.pxge` or about the link. What works today: "Open file…", a file dropped onto the window, and "Open with" → the `.exe`
(Windows passes the path as the argument, which the Engine reads).

To do, in an installer or at the app's first start, for the one user (`HKEY_CURRENT_USER\Software\Classes`):

```
.pxge                                     (Default) = "PixelartStudio.Game"
                                          "Content Type" = "application/x-pixelart-studio-game"
PixelartStudio.Game                       (Default) = "pixelart.studio game"
PixelartStudio.Game\DefaultIcon           (Default) = "<path>\pixelart-studio-engine.exe,0"
PixelartStudio.Game\shell\open\command    (Default) = "\"<path>\pixelart-studio-engine.exe\" \"%1\""
```

then `SHChangeNotify(SHCNE_ASSOCCHANGED, …)`. The `.exe` has no icon resource yet (the window's icon is drawn at
run time), so `DefaultIcon` needs one built in first. The link needs the same under `pixelart-engine` with
`"URL Protocol" = ""`. The documents folder is read as `%USERPROFILE%\Documents`; a documents folder moved to
OneDrive is not found (the right way is `SHGetKnownFolderPath(FOLDERID_Documents)`). None of this was built or
tried.

## macOS: still to do

`scripts/build-macos.sh` writes the app's `Info.plist`. Two things are missing, and the second is the larger:

1. The plist does not name the file. To add: `UTExportedTypeDeclarations` with the identifier
   `studio.pixelart.engine.game` (conforming to `public.data`, ending `pxge`, MIME type as above) and
   `CFBundleDocumentTypes` with that type, role `Editor`, and the icon; and `CFBundleURLTypes` with the scheme
   `pixelart-engine` for the link.
2. macOS does not pass a double-clicked file as an argument: it sends the running app an event
   (`application:openURLs:`), also at its start. winit 0.30 does not hand this event on, so the Engine would start
   and open nothing. It needs an own handler on the app's delegate (objc2), feeding the same place as a second start
   does (`Msg::Linked`).

What works without them: "Open file…", a file dropped onto the window, and the path as an argument from a terminal.
None of this was built or tried on a Mac.
