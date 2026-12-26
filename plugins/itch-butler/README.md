# itch.io upload

Uploads a finished export to your project on itch.io with butler, itch.io's own upload tool.

## What it does

After an export it runs `butler push <the export's folder> <user/game>:<channel> --userversion <version>` once for
each platform you exported. The export's folder goes to itch.io, to the project you name, and nowhere else.

## What must be installed

- `butler`. The Engine gets it for you: on the page Share, beside "Take it with you", press "itch.io", then "Get butler".
  Or install it yourself from https://itch.io/docs/butler/, on your PATH.
- A sign-in at itch.io: the same place in the Engine, "Sign in at itch.io", or `butler login` in a terminal. Or give the
  plugin your `BUTLER_API_KEY` (the Engine keeps it in your keychain and hands it to butler; the plugin's Lua never sees
  it).

To put a game on itch.io for the browser you need no plugin: Share does it. The plugin is for an export of several
systems at once, with channels of your own.

## Settings

| Setting | What to enter |
|---|---|
| itch.io project (user/game) | your project as `user/game`, as in its address on itch.io |
| Channel | the channel to push to; `{target}` stands for the platform of the export (`linux-x86_64`, `windows-x86_64`, …), which is also what it is when you leave it as it is |

## Programs and environment

It may run `butler`. It is given `BUTLER_API_KEY`.
