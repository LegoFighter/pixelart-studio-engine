# Woandershin mitnehmen

Unter **Teilen**, neben **Zum Mitnehmen**, stellst du dein Spiel auf itch.io. Oder ein Klick packt es für Linux, für Windows oder für deine eigene Website und öffnet den Ordner, in dem es liegt.

Mach damit, was du willst: verschenk es, verkauf es, ändere es. Auch der Player darin ist frei, und du schuldest dafür nichts.

## itch.io

Auf itch.io werden viele kleine Spiele gespielt. Drück neben **Zum Mitnehmen** auf itch.io. Das erste Mal dauert eine Minute, und die Seite zeigt dir immer nur den nächsten Schritt:

- **butler holen.** butler ist das kleine Programm von itch.io, das Spiele dorthin schickt. Es kostet nichts und ist etwa 11 MB groß. Die Engine holt es von itch.io, sobald du den Knopf drückst. Hast du es schon, gibt es nichts zu holen.
- **Bei itch.io anmelden.** Dein Browser geht auf, und dort erlaubst du butler, deine Spiele zu schicken. Die Anmeldung bleibt bei butler auf diesem Computer. Die Engine liest sie nie.
- **Seite anlegen.** Auf itch.io gibst du der Seite einen Titel, wählst bei „Kind of project“ die Art „HTML“ und speicherst. Dann drückst du dort auf „View page“ und trägst die Adresse in der Engine ein: `https://someone.itch.io/moon-garden` oder kurz `someone/moon-garden`.
- **Auf itch.io stellen.** Dein Spiel wird für den Browser gepackt und geschickt. Wenn du sie ankreuzt, gehen auch Fassungen zum Herunterladen für Linux und Windows mit.

Eine Sache bleibt, nur dieses eine Mal: Drück auf itch.io auf „Edit game“, setz bei deiner Datei das Häkchen „This file will be played in the browser“ und speichere. Solange die Seite ein Entwurf ist, siehst nur du sie. Wähl dort „Public“, wenn alle spielen dürfen.

Von da an gibt es einen Knopf: **Die neueste Fassung schicken**. Deine KI kann ihn für dich drücken, wenn du sie darum bittest.

Ein Konto bei pixelart.studio brauchst du dafür nicht. Bevor du drückst, wird nichts geholt und nichts geschickt.

## Export, im Einzelnen

Hinter dem Zahnrad, unter **Export**, gibt es den Rest: mehrere Systeme auf einmal, Name und Version des Exports und ein Plugin, das ihn danach hochlädt.

| für | du bekommst |
|---|---|
| Linux (x86-64, ARM64) | einen Ordner und ein `.tar.gz` |
| Windows (x86-64) | einen Ordner und ein `.zip` mit der `.exe` |
| das Web | einen Ordner für jeden Webserver und ein `.zip` |
| macOS | noch nicht |

## Was darin ist

```
MyGame/
  pixelart-player(.exe)   der Player
  data/game.json          dein Spiel
  data/atlas/             seine Bilder
  data/scripts/           sein Code
  LICENSES/               Hinweise zu den Teilen, aus denen der Player gebaut ist
```
