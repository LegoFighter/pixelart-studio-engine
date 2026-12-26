# Taking it elsewhere

Under **Share**, beside **Take it with you**, you put your game on itch.io. Or one press packs it for Linux, for Windows, or for your own website, and opens the folder it lies in.

Do what you like with it: give it away, sell it, change it. The player inside is free too, and you owe nothing for it.

## itch.io

itch.io is a site where many small games are played. Press itch.io beside **Take it with you**. The first time takes a minute, and the page shows you only the step that comes next:

- **Get butler.** butler is itch.io's own small program for sending games. It costs nothing and is about 11 MB. The Engine fetches it from itch.io when you press the button. If you have it already, there is nothing to get.
- **Sign in at itch.io.** Your browser opens, and there you allow butler to send your games. The sign-in stays with butler on this computer. The Engine never reads it.
- **Make the page.** On itch.io you give it a title, choose "HTML" under "Kind of project" and save. Then you press "View page" there and put the address into the Engine: `https://someone.itch.io/moon-garden`, or in short `someone/moon-garden`.
- **Put it on itch.io.** Your game is packed for the browser and sent. If you tick them, versions to download for Linux and Windows go along.

One thing is left, only once: on itch.io press "Edit game", tick "This file will be played in the browser" beside your file, and save. While the page is a draft, only you see it. Choose "Public" there when everybody may play.

From then on there is one button: **Send the newest version**. Your AI can press it for you, when you ask it to.

You need no account at pixelart.studio for this. Nothing is fetched and nothing is sent before you press.

## Export, in detail

Behind the gear, **Export** has the rest: several systems at once, the name and the version of the export, and a plugin that uploads it afterwards.

| for | you get |
|---|---|
| Linux (x86-64, ARM64) | a folder and a `.tar.gz` |
| Windows (x86-64) | a folder and a `.zip` with the `.exe` |
| the web | a folder for any web server, and a `.zip` |
| macOS | not yet |

## What is inside

```
MyGame/
  pixelart-player(.exe)   the player
  data/game.json          your game
  data/atlas/             its pictures
  data/scripts/           its code
  LICENSES/               notices of the parts the player is built from
```
