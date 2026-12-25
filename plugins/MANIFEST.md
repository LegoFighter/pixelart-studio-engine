# The manifest

`manifest.json` says what a plugin is, who wrote it and what it may do. The Engine shows it to a person before they
install the plugin. The check (`scripts/check-plugins.sh`, and `cargo test --workspace`) reads it first.

A complete example is in [README.md](README.md).

## Fields you write

| Field | Needed | What it is |
|---|---|---|
| `id` | yes | The plugin's id, and the name of its folder. 2 to 40 characters of `a-z`, `0-9` and single dashes. It never changes. |
| `name` | yes | The name a person reads. 2 to 40 characters. No two plugins have the same. |
| `version` | yes | `MAJOR.MINOR.PATCH` in digits, like `1.0.0`. Raise it with every change. |
| `about` | yes | The summary a person reads in the list: what it does and what must be installed. 20 to 300 characters, one line. |
| `author` | yes | Your name as it is shown: a name or a handle, 2 to 60 characters. Never a mail address, never a link. |
| `licence` | yes | The licence of your plugin's own code, as one of: `0BSD`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `CC0-1.0`, `ISC`, `MIT`, `MPL-2.0`, `Unlicense`, `Zlib`. |
| `category` | yes | The one category it is listed under: an `id` from [CATEGORIES.json](CATEGORIES.json). |
| `permissions` | yes | What it may do: `{ "exec": [...], "env": [...] }`. Both lists must be there; write `[]` for none. |
| `homepage` | no | An `https://` address of a page about the plugin or about you. Up to 200 characters. |
| `engine` | no | The oldest Engine it runs with, as `MAJOR.MINOR.PATCH`. An older Engine does not install it. Leave it out when it runs with any. |
| `targets` | no | The platforms whose exports it runs after: `linux`, `linux-x86_64`, `linux-aarch64`, `windows-x86_64`, `macos`, `web`. Leave it out for every export. |
| `settings` | no | What the person fills in under Export. Up to 16. See below. |
| `stub` | no | `true` for a first version that does not do everything yet. The catalogue marks it. |
| `withdrawn` | no | Set by a reviewer, or on your request: the reason the plugin is withdrawn, 20 to 300 characters. See *Withdrawal* in the README. |

### `permissions`

- `exec`: the programs the plugin runs, up to 8. Each is a name alone, found on the person's PATH: no path, no
  spaces, no arguments. No shell, no interpreter and no launcher (`SHELLS` in `crates/pxs-export/src/plugin.rs` is
  the list; `python3`, `lua5.4` and `bash.exe` count too). Name exactly the programs your Lua runs. A plugin in the
  registry names only reviewed programs: see below.
- `env`: the environment variables your programs are given, up to 16. Each by its own name in capitals, digits and
  `_`, like `BUTLER_API_KEY`. No `*`. Not `PATH`, `HOME`, `SHELL`, the temp folder's variables, or anything that
  begins with `LD_` or `DYLD_`.

The person types the value of each variable under Export. The Engine keeps it in the keychain and hands it to your
programs. Your Lua never sees it. The value belongs to your plugin alone: another plugin that names the same variable
asks for its own, and when yours is removed its values go with it.

### Reviewed programs

Your Lua runs in a sandbox. A program it starts does not: it can do whatever the person can on their computer, and the
Engine says so before anybody installs a plugin. So a plugin in the registry may name only programs from one short
list:

| Program | What it is |
|---|---|
| `butler` | itch.io's own upload tool |
| `steamcmd` | Valve's own tool for uploading builds to Steam |

Your plugin needs another one? Ask for it first, in a pull request of its own that adds it to `PROGRAMS` in
`crates/pxs-export/src/plugin.rs` and to this table. Say who makes the program, where people get it, what your plugin
does with it, and whether it can be told to run other programs or to fetch code and run it. A program that can will
hardly come onto the list. The new list is in the next version of the Engine: raise `engine` in your manifest to it.

While you write your plugin you can load it from your folder with any program that is no shell. The check for a pull
request (`scripts/check-plugins.sh <your id>`) is the one that asks for the list.

### `settings`

Each setting is one field under Export:

| Field | Needed | What it is |
|---|---|---|
| `key` | yes | The name your Lua reads it by (`plugin.settings.<key>`): `a-z`, digits and `_`, starting with a letter, up to 32 characters. |
| `label` | yes | The words beside the field. Up to 80 characters. |
| `required` | no | `true`: the plugin does not start while the field is empty. |
| `default` | no | The value when the field is left empty. Up to 200 characters. |
| `example` | no | A value as somebody would type it. The field shows it as a hint, and the check runs your plugin with it. A required setting needs an `example` or a `default`. |

Settings are kept as plain text. A key or a password is no setting: ask for it in `permissions.env`.

## Fields you do not write

The index and the app write these. The check refuses a manifest that has them.

| Field | Who writes it |
|---|---|
| `sha256` | the index: the hash of `plugin.lua` |
| `file_list` | the index: each file with its hash and size |
| `ours` | the index: `true` for the ids listed in [OURS](OURS) |
| `folder` | the app: where a plugin was loaded from by hand |

## Fields from earlier manifests

A manifest written before the registry still loads. These fields are read and need not be written:

| Field | What the check accepts |
|---|---|
| `kind` | `"publish"`, or left out. The category says what a plugin is for. |
| `entry` | `"plugin.lua"`, or left out. |
| `files` | `["plugin.lua"]`, or left out. |
| `private` | `false`, or left out. |
| `price_credits` | `0`, or left out. |

## Limits, in one place

| What | Limit |
|---|---|
| `README.md` | 80 characters at least, 32 KiB at most |
| `manifest.json` | 16 KiB |
| `plugin.lua` | 256 KiB, as text; never compiled Lua |
| Files in a plugin's folder | exactly these three; no pictures, no folders |
| `id` | 2 to 40 characters |
| `name` | 2 to 40 characters |
| `about`, `withdrawn` | 20 to 300 characters |
| `author` | 2 to 60 characters |
| Programs in `permissions.exec` | 8 |
| Variables in `permissions.env` | 16 |
| Settings | 16 |
| Categories in the catalogue | 12 |

The app shows no icon for a plugin, so a plugin has no picture.
