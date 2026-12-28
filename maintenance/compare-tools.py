r"""Compares Suno's MCP server as it is now with the last one we accepted.

    python maintenance/compare-tools.py            what changed
    python maintenance/compare-tools.py --full     every setting, and words taken out
    python maintenance/compare-tools.py --accept   make the new list the baseline

Run the probe first (`cargo run -- probe` in spike/suno-probe): it writes
test-data/phase-0/tools-list.json, which git ignores. The baseline is
docs/suno-tools.json, which is committed. Tool lists hold nothing private.
Exit code: 0 nothing changed, 1 something changed, 2 could not compare.
"""
import json, pathlib, shutil, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIVE = ROOT / "test-data" / "phase-0" / "tools-list.json"
BASE = ROOT / "docs" / "suno-tools.json"
sys.stdout.reconfigure(encoding="utf-8")
FULL = "--full" in sys.argv


def load(path):
    tools = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(tools, list) or len(tools) < 10:
        print(f"{path} does not hold a whole tool list. Run the probe again.")
        sys.exit(2)
    return {t["name"]: t for t in tools}


def fields(schema, at=""):
    """Every field of a schema by its path, with what limits it (not its words)."""
    out = {}
    if not isinstance(schema, dict):
        return out
    for name, inner in (schema.get("properties") or {}).items():
        path = f"{at}{name}"
        limits = {k: sorted(map(str, v)) if isinstance(v, list) else v for k, v in inner.items()
                  if k in ("type", "enum", "minimum", "maximum", "minLength", "maxLength",
                           "minItems", "maxItems", "pattern", "default")}
        out[path] = (limits, inner.get("description", ""))
        out.update(fields(inner, path + "."))
    if isinstance(schema.get("items"), dict):
        out.update(fields(schema["items"], at))
    for key in ("oneOf", "anyOf", "allOf"):
        for part in schema.get(key) or []:
            if isinstance(part, dict):
                out.update(fields(part, at))
    return out


def short(value):
    text = " ".join(str(value).split())
    return text if len(text) <= 300 else text[:300] + "..."


def main():
    if not LIVE.exists():
        print("No live list. Run the probe first.")
        sys.exit(2)
    age = (time.time() - LIVE.stat().st_mtime) / 3600
    print(f"Live list read {age:.1f} hours ago.")
    if age > 24:
        print("WARNING: that is old. Run the probe again.")
    live, base = load(LIVE), load(BASE)
    source = "".join(p.read_text(encoding="utf-8") for p in (ROOT / "src").rglob("*.rs"))
    used = {n for n in base.keys() | live.keys() if f'"{n}"' in source}

    added = sorted(live.keys() - base.keys())
    gone = sorted(base.keys() - live.keys())
    print(f"Baseline {len(base)} tools, live {len(live)}, {len(used)} used by BlisStudio.\n")
    for name in gone:
        print(f"GONE: {name}" + ("  *** BLISSTUDIO USES IT ***" if name in used else ""))
    for name in added:
        t = live[name]
        print(f"NEW: {name}\n  {t.get('description', '').strip()}")
        print(f"  arguments: {json.dumps(t.get('inputSchema', {}).get('properties', {}))}\n")

    changed = 0
    for name in sorted(live.keys() & base.keys()):
        lines = []
        for part, label in (("inputSchema", "argument"), ("outputSchema", "reply field")):
            was, now = base[name].get(part) or {}, live[name].get(part) or {}
            old, new = fields(was), fields(now)
            plus, minus = sorted(new.keys() - old.keys()), sorted(old.keys() - new.keys())
            if plus:
                lines.append(f"  new {label}s: {', '.join(plus)}")
            if minus:
                lines.append(f"  {label}s GONE: {', '.join(minus)}")
            for path in sorted(old.keys() & new.keys()):
                if old[path][0] != new[path][0]:
                    lines.append(f"  {label} {path}: {old[path][0]} -> {new[path][0]}")
                elif FULL and old[path][1] != new[path][1]:
                    lines.append(f"  {label} {path} now reads: {new[path][1]}")
            if part == "inputSchema":
                need = set(now.get("required") or []) ^ set(was.get("required") or [])
                if need:
                    lines.append(f"  required now: {sorted(now.get('required') or [])}")
        if base[name].get("annotations") != live[name].get("annotations"):
            lines.append(f"  annotations: {base[name].get('annotations')} -> {live[name].get('annotations')}")
        old = set((base[name].get("description") or "").replace("\n", " ").split(". "))
        new = set((live[name].get("description") or "").replace("\n", " ").split(". "))
        if FULL:
            lines += [f"  - words: {s}" for s in sorted(old - new)]
        lines += [f"  + words: {s if FULL else short(s)}" for s in sorted(new - old)
                  if s.rstrip(". ") not in {o.rstrip(". ") for o in old}]
        if lines:
            changed += 1
            print(f"CHANGED: {name}" + ("  (used by BlisStudio)" if name in used else ""))
            print("\n".join(lines) + "\n")

    # Whatever the baseline says: what Suno requires, and BlisStudio never names.
    missing = [(n, a) for n in sorted(used & live.keys())
               for a in live[n].get("inputSchema", {}).get("required") or [] if f'"{a}"' not in source]
    for name, arg in missing:
        print(f"PROBLEM: {name} requires `{arg}`, which BlisStudio never sends.")
    print(f"Summary: {len(added)} new, {len(gone)} gone, {changed} changed.")
    unused = sorted(live.keys() - used)
    print(f"Offered but not used by BlisStudio ({len(unused)}): {', '.join(unused)}")
    if "--accept" in sys.argv:
        shutil.copyfile(LIVE, BASE)
        shutil.copyfile(LIVE.with_name("tools-summary.txt"), ROOT / "docs" / "suno-tools-summary.txt")
        print("Accepted: docs/suno-tools.json and suno-tools-summary.txt are now the live ones.")
    sys.exit(1 if added or gone or changed or missing else 0)


main()
