#!/usr/bin/env python3
"""Checks the editor's catalogs: python3 i18n/check.py <code> … (from crates/pxs-editor). Every key of
i18n/strings.json translated, with the same {N} placeholders."""
import json, re, sys, collections
keys = json.load(open("i18n/strings.json"))
bad = 0
for code in sys.argv[1:]:
    cat = json.load(open(f"i18n/{code}.json"))
    missing = [k for k in keys if not cat.get(k, "").strip()]
    wrong = [k for k in keys if cat.get(k) and collections.Counter(re.findall(r"\{\d+\}", k)) != collections.Counter(re.findall(r"\{\d+\}", cat[k]))]
    print(f"{code}: {len(keys) - len(missing)}/{len(keys)} translated, {len(missing)} missing, {len(wrong)} wrong")
    for k in wrong[:10]:
        print("  wrong:", k, "->", cat[k])
    bad += len(missing) + len(wrong)
sys.exit(1 if bad else 0)
