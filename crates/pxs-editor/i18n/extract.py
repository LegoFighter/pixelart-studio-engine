#!/usr/bin/env python3
"""Collects the editor's words for the catalogs: python3 i18n/extract.py (from crates/pxs-editor).
Writes i18n/strings.json: what tr(), gold(), plain(), bold(), muted() and badge() are given, literal or format!, with the
format's {…} as {1}, {2} (the numbers tr() takes out at run time; a {…} that is not a number never matches, which is
harmless: it stays English)."""
import json, re, glob

lit = r'"((?:[^"\\]|\\.)*)"'
calls = [r'tr\(&?' + lit, r'tr\(&format!\(' + lit, r'gold\(ui, ' + lit, r'plain\(ui, ' + lit, r'bold\(' + lit, r'bold\(format!\(' + lit,
         r'muted\(' + lit, r'muted\(format!\(' + lit, r'badge\(ui, ' + lit]
keys = []
# (and every other literal that reads like words on screen: a capital, then lowercase words; tr() finds them at run
# time through the helpers, whatever expression they come through)
calls.append(lit)
# (and "{at}/who" is the place of a field, PXS_VIEW a switch: no words)
names = {"Claude", "Claude Code, Codex", "Codex", "Copilot", "Cursor", "Gemini", "Windsurf", "Linux", "GNOME"}
skip = re.compile(r"^(/|PXS_|XDG_|AnimationDuration|https?:|[a-z0-9_.-]+$|\{\}$)|\.(rs|json|png|lua|px|md)\b|^[a-z_]+\(|^\{[^{}]*\}(/[a-z{}]+)+$|::")
for f in sorted(glob.glob("src/*.rs")):
    # (mcp.rs, playing.rs, bridge.rs and design_tool.rs speak to the maker's coding agent, not to the maker: their words stay English, like
    # those meant for a model; stub.rs, tour.rs and deck_tests.rs belong to the tests and show nothing)
    if f.endswith(("i18n.rs", "icon.rs", "mcp.rs", "playing.rs", "design_tool.rs", "deck_tests.rs", "stub.rs", "tour.rs", "bridge.rs")):
        continue
    src = re.sub(r"(?s)\n#\[cfg\(test\)\]\n(?:pub(?:\(crate\))? )?mod \w+ \{.*", "", open(f).read())
    # (and so do the parts of others whose heading says so; what a comment quotes is on no page)
    src = re.sub(r"(?s)// --- [^\n]*\(for the AI\)\n.*?(?=\n\s*// --- |\Z)", "", src)
    src = re.sub(r"(?m)^\s*//.*$", "", src)
    src = re.sub(r"eprintln!\([^\n]*", "", src) # (for a terminal)
    if f.endswith("main.rs"): # (its switches speak to who starts it from a terminal)
        src = re.sub(r"(?s)\nfn main\(\).*", "", src)
    for c in calls:
        for m in re.finditer(c, src):
            s = bytes(m.group(1), "utf-8").decode("unicode_escape").encode("latin-1").decode("utf-8")
            if s in names or c == lit and (skip.search(s) or not re.match(r"^[A-Z{•…(]", s)):
                continue
            n = [0]
            def num(_):
                n[0] += 1
                return "{" + str(n[0]) + "}"
            s = re.sub(r"\{[^{}]*\}", num, s)
            if re.search(r"[A-Za-z]{2}", s) and s not in keys:
                keys.append(s)
# (the server's kinds of refusal for posted games in the app's words: they stand in the API crate, and the Share page
# shows them in the language chosen; what stands behind each `=>` of its function `said`)
said = re.search(r"(?s)\nfn said\(.*?\n}\n", open("../pxs-api/src/posting.rs").read()).group(0)
for m in re.finditer(r'=>\s*(?:format!\()?' + lit, said):
    s = re.sub(r"\{[^{}]*\}", "{1}", m.group(1))
    if s not in keys:
        keys.append(s)
# (the categories of the plugin catalogue: their names and lines are the registry's, plugins/CATEGORIES.json, and the
# app shows them in the language chosen like its own words)
for c in json.load(open("../../plugins/CATEGORIES.json")):
    for s in (c["name"], c["about"]):
        if s not in keys:
            keys.append(s)
# (the words the Engine puts on slides: they stand in the crate that makes them, for the web page as well)
words = re.search(r"(?s)\npub const WORDS: .*?\n\];", open("../pxs-deck/src/lib.rs").read()).group(0)
for m in re.finditer(lit, words):
    if m.group(1) not in keys:
        keys.append(m.group(1))
# (what stands on the cards of a new game: data/cards.json, written by tools/cards/sync.sh from the web's)
for kind in json.load(open("data/cards.json")).values():
    for c in kind if isinstance(kind, list) else []:
        if c["say"] not in keys:
            keys.append(c["say"])
json.dump(sorted(keys), open("i18n/strings.json", "w"), ensure_ascii=False, indent=1)
print(len(keys), "strings,", sum(len(k) for k in keys), "chars")
