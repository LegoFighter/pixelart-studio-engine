"""What sync.sh runs: reads the site's deck and writes the app's, or says what differs."""
import glob
import json
import os
import re
import sys

here, site, check = sys.argv[1], sys.argv[2], sys.argv[3] == "1"
go = open(f"{site}/internal/cards/deck.go", encoding="utf-8").read() + "\n"
LIT = r'"((?:[^"\\]|\\.)*)"'
CARD = re.compile(rf"\{{ID: {LIT}, Say: {LIT}(?:, Mechanic: {LIT},\s*How: {LIT})?\}},")


def text(s):
    return json.loads(f'"{s}"')


deck = {}
for kind, name in (("place", "Places"), ("deed", "Deeds"), ("catch", "Catches")):
    head = f"\nvar {name} = []Card{{\n"
    if head not in go:
        sys.exit(f"{name} is not in deck.go as this script knows it")
    body = go.split(head, 1)[1].split("\n}\n", 1)[0]
    cards = []
    for m in CARD.finditer(body):
        card = {"id": text(m[1]), "say": text(m[2])}
        if m[3] is not None:
            card |= {"mechanic": text(m[3]), "how": text(m[4])}
        cards.append(card)
    if len(cards) != body.count("{ID:"):
        sys.exit(f"{name}: a card is written in a way this script does not know")
    deck[kind] = cards
if any(("mechanic" in c) != (kind != "place") for kind, cs in deck.items() for c in cs):
    sys.exit("a place has a mechanic, or a deed or catch has none")

out = {f"{here}/crates/pxs-editor/data/cards.json": json.dumps(deck, ensure_ascii=False, indent=1) + "\n"}
words = [c["say"] for cs in deck.values() for c in cs]
for path in sorted(glob.glob(f"{here}/crates/pxs-editor/i18n/*.json")):
    there = f"{site}/internal/i18n/lang/{os.path.basename(path)}"
    if os.path.basename(path) == "strings.json" or not os.path.exists(there):
        continue
    said, raw = json.load(open(there, encoding="utf-8")), open(path, encoding="utf-8").read()
    cat = json.loads(raw)
    new = {w: said[w] for w in words if said.get(w, "").strip()}
    if any(cat.get(w) != t for w, t in new.items()):
        out[path] = json.dumps(cat | new, ensure_ascii=False, indent=1) + ("\n" if raw.endswith("\n") else "")

other = [p for p, t in out.items() if not os.path.exists(p) or open(p, encoding="utf-8").read() != t]
for p in other:
    print(("differs: " if check else "written: ") + os.path.relpath(p, here))
    if not check:
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w", encoding="utf-8").write(out[p])
print(", ".join(f"{len(cs)} of {k}" for k, cs in deck.items()))
sys.exit(1 if check and other else 0)
