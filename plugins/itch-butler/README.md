# itch.io upload

Uploads a finished export to your project on itch.io with butler, itch.io's own upload tool.

## What it does

After an export it runs `butler push <the export's folder> <user/game>:<channel> --userversion <version>` once for
each platform you exported. The export's folder goes to itch.io, to the project you name, and nowhere else.

## What must be installed

- `butler`, from https://itch.io/docs/butler/, on your PATH.
- Log in once with `butler login`, or give the plugin your `BUTLER_API_KEY` (the Engine keeps it in your keychain and
  hands it to butler; the plugin's Lua never sees it).

## Settings

| Setting | What to enter |
|---|---|
| itch.io project (user/game) | your project as `user/game`, as in its address on itch.io |
| Channel | the channel to push to; `{target}` stands for the platform of the export (`linux-x86_64`, `windows-x86_64`, …), which is also what it is when you leave it as it is |

## Programs and environment

It may run `butler`. It is given `BUTLER_API_KEY`.
