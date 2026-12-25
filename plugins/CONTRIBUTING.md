# Handing in a plugin

[README.md](README.md) says what a plugin is and how to write and try one. This page says what you agree to when you
send one, and what happens after.

## The rules

1. **One pull request, one plugin.** It adds or changes one folder under `plugins/`, and `plugins/index.json`, which
   a script writes. Nothing else. A program that is not on the list of reviewed ones yet comes in a pull request of
   its own, before the plugin ([MANIFEST.md](MANIFEST.md)).
2. **It is yours.** You wrote the plugin, or you have the right to hand it in. It holds nothing you may not pass
   on.
3. **It says its licence.** `licence` in the manifest names the licence of your plugin's own code, from the list in
   [MANIFEST.md](MANIFEST.md).
4. **It says who you are, the way you want it shown.** `author` is a name or a handle. No mail address stands in any
   file of a plugin. Your commits carry the name and the address your git is set to: set them to what you want
   everybody to see.
5. **It says what it does.** The README names the programs that must be installed and every place an export goes.
   The plugin does that and nothing else.
6. **It passes the check.** `cargo test --workspace` is the gate. There is no other.
7. **A person reads it.** We read every plugin before it is merged. We may ask for changes or say no, and we say
   why. Nobody is owed a merge.
8. **You look after it.** When the tool it runs changes, send an update. A plugin that stops working and is not
   fixed is withdrawn, with the reason.
9. **Nothing is sold.** No plugin in the registry costs anything, and nobody is paid for one.

## After the merge

The catalogue offers your plugin in its category. The Engine shows your name with it and says that it comes from
the community and was reviewed, not written, by pixelart.studio. Before anybody installs it, they see its licence,
the programs it may run and the variables it is given.

An update is a new pull request with a higher `version`. Whoever has the plugin is told, and asked again if the new
version may do more.

We can withdraw a plugin at any time, and you can ask us to withdraw yours. A withdrawn plugin is no longer offered
and does not run for the people who have it until they decide.

## If you find a problem in a plugin

An ordinary mistake is an issue in this repository. A plugin that harms people is not: write to the support address in
the README of this repository, so that we can withdraw it before everybody reads how.

## The terms

Your plugin stays yours. You hand it in under the licence its manifest names, and everybody who gets it, gets it under
that licence. Each licence on the list lets the registry and the Engine pass your plugin on.

By opening the pull request you say that you wrote the plugin or have the right to hand it in (if an employer or a
client may own what you write, they agreed first). You are not paid.

The plugins written by pixelart.studio are free like the Engine, under The Unlicense: do with them what you like.
Their manifests say `LicenseRef-pixelart-studio-Engine`, which stands for that.
