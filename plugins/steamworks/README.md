# Steam upload (stub)

Writes the build script SteamPipe wants and runs `steamcmd` with it. A first version: one depot, no launch options,
and the Steamworks SDK inside the game (achievements, overlay) is not part of it.

## What it does

After an export it writes `steam/app_build.vdf` into the export's folder, with your App ID, your depot and the
export's folder as the content, and then runs `steamcmd +login <your build account> +run_app_build <that file> +quit`.
The export goes to Steam, to the app you name, and nowhere else.

## What must be installed

- `steamcmd`, from Valve, on your PATH.
- A Steamworks partner account with an app and a depot.
- Log in with `steamcmd` once yourself, so that it keeps the login: the plugin has no password of yours.

## Settings

| Setting | What to enter |
|---|---|
| Steam App ID | the number of your app |
| Steam build account | the account `steamcmd` logs in with |
| Depot ID | the number of the depot the export goes into |
| Branch to set live | a branch to set live after the upload; leave it empty for none |

## Programs and environment

It may run `steamcmd`. It is given nothing from your environment.
