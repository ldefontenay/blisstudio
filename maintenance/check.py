r"""BlisStudio's check-up in one command, in a minute or two. It spends no
credits and shows no window. It reads only, but for one playlist it makes,
"BlisStudio check", renames, publishes for some seconds and deletes (agreed with
the user, log entry 37, Q3).

    python maintenance/check.py             everything
    python maintenance/check.py --read      without that playlist
    python maintenance/check.py --accept    then make what was seen the baseline
    python maintenance/check.py sign-in     open the check-up's own BlisStudio,
                                            for the user to sign in, once

What each check means, and what to do about it, is in
.claude/skills/maintain-blisstudio/SKILL.md. Whole outputs are kept in
test-data/maintenance/results, which git ignores.
"""
import json, os, pathlib, re, subprocess, sys, time, tomllib, urllib.request
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "test-data" / "maintenance"
OUT = DATA / "results"
PHASE0 = ROOT / "test-data" / "phase-0"
SEEN = ROOT / "maintenance" / "seen.json"
AGENT = {"User-Agent": "Mozilla/5.0 (compatible; blisstudio-checkup)"}
sys.stdout.reconfigure(encoding="utf-8")
results = []  # (name, "ok" | "LOOK" | "FAILED" | "NOT CHECKED", what)


def run(cmd, timeout=170, cwd=ROOT, env=None):
    try:
        p = subprocess.run(cmd, cwd=cwd, env={**os.environ, **(env or {})}, timeout=timeout,
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
        return p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        return -1, f"Still running after {timeout} seconds, and stopped."
    except OSError as e:
        return -1, str(e)


def keep(name, text):
    (OUT / f"{name}.txt").write_text(text, encoding="utf-8")


def note(name, state, what=""):
    results.append((name, state, what.strip()))


def get(url, data=None):
    headers = {**AGENT, **({"Content-Type": "application/json"} if data else {})}
    with urllib.request.urlopen(urllib.request.Request(url, data, headers), timeout=30) as r:
        return r.geturl(), r.read().decode("utf-8", "replace")


# --- The program -----------------------------------------------------------

def tidy():
    code, text = run(["cargo", "fmt", "--check"])
    note("formatting", "ok" if code == 0 else "LOOK", "" if code == 0 else "cargo fmt would change files")


def build():
    """Clippy, then the tests' program, whose path is returned."""
    code, text = run(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"])
    keep("clippy", text)
    note("clippy", "ok" if code == 0 else "FAILED", "" if code == 0 else "see results/clippy.txt")
    code, text = run(["cargo", "test", "--no-run", "--message-format=json"])
    for line in text.splitlines():
        if line.startswith("{") and '"executable":"' in line:
            j = json.loads(line)
            if j.get("profile", {}).get("test"):
                return j["executable"]
    keep("build", text)
    note("build", "FAILED", "see results/build.txt")


def unit(exe):
    code, text = run([exe])
    keep("unit", text)
    note("ordinary tests", "ok" if code == 0 else "FAILED",
         (re.findall(r"test result: .*?;.*?;", text) or ["see results/unit.txt"])[-1])


def live(exe, test, folder, again=True):
    """One live check, in a process and a browser folder of its own: two
    sharing a folder make songs fail that play well alone."""
    (DATA / folder).mkdir(parents=True, exist_ok=True)
    env = {"BLISSTUDIO_DATA": str(DATA / folder), "BLISSTUDIO_SILENT": "1", "BLISSTUDIO_WEB_LOG": "1"}
    if test != "live_change":
        env["BLISSTUDIO_CHECK_PLAYLIST"] = ""
    code, text = run([exe, f"live::{test}", "--exact", "--ignored", "--nocapture"], env=env)
    keep(test, text)
    tried = "1 passed" in text or "1 failed" in text
    if code != 0 and again and test != "live_change":
        # A page slow to come is not a break: once more, and said.
        why = re.search(r"panicked at .*\n(.*)", text)
        note(f"{test}, first try", "LOOK", f"failed, and tried again: {why.group(1) if why else 'no reason given'}")
        return live(exe, test, folder, again=False)
    for line in text.splitlines():
        if line.startswith("CHECKED "):
            note(line[8:].split(":")[0], "ok", line.partition(": ")[2])
        elif line.startswith("NOT CHECKED "):
            note(line[12:].split(":")[0], "NOT CHECKED", line.partition(": ")[2])
    if code != 0 or not tried:
        why = re.search(r"panicked at .*\n(.*)", text)
        note(test, "FAILED", why.group(1) if why else f"see results/{test}.txt")


def playlists():
    """The user's playlists by ID, asked for now."""
    probe("playlists-list", {}, "check-playlists.json")
    v = json.loads((PHASE0 / "check-playlists.json").read_text(encoding="utf-8"))
    return {p["id"]: p["name"] for p in json.loads(v["result"]["content"][0]["text"])["playlists"]}


def probe(tool, args, file):
    (PHASE0 / file).unlink(missing_ok=True)  # never an earlier answer
    code, text = run(["cargo", "run", "-q", "--", "raw", tool, json.dumps(args), file],
                     cwd=ROOT / "spike" / "suno-probe")
    if code != 0:
        raise RuntimeError(f"{tool}: {text.strip().splitlines()[-1]}")


def changes(exe):
    """Changes made on suno.com's pages, on a playlist made for it, which must
    be the only thing that differs, and gone at the end."""
    before = playlists()
    probe("playlists-create", {"name": "BlisStudio check"}, "check-made.json")
    new = [i for i, name in playlists().items() if i not in before and name == "BlisStudio check"]
    if len(new) != 1:
        note("changing a playlist", "FAILED", f"{len(new)} new playlists called BlisStudio check, not 1: nothing was changed")
        return
    os.environ["BLISSTUDIO_CHECK_PLAYLIST"] = new[0]
    live(exe, "live_change", "signed-in")
    after = playlists()
    note("playlists afterwards", "ok" if after == before else "FAILED",
         "as they were" if after == before else "NOT as they were: look for one called BlisStudio check, and tell the user")


def lists_agree():
    """Everything BlisStudio does through the browser or the server is in the maps."""
    web = (ROOT / "src" / "web.rs").read_text(encoding="utf-8")
    enum = re.search(r"pub enum Task \{(.*?)\n\}", web, re.S).group(1)
    tasks = re.findall(r"^    ([A-Z]\w+)", enum, re.M)
    page = (ROOT / "docs" / "browser-map.md").read_text(encoding="utf-8")
    absent = [t for t in tasks if f"`{t}`" not in page]
    note("browser map", "LOOK" if absent else "ok",
         f"not in docs/browser-map.md: {', '.join(absent)}" if absent else f"{len(tasks)} browser tasks, all listed")


def crates():
    """Known security faults in the crates used, from osv.dev: names and versions only."""
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    pk = [p for p in lock["package"] if "registry" in p.get("source", "")]
    q = {"queries": [{"package": {"name": p["name"], "ecosystem": "crates.io"}, "version": p["version"]} for p in pk]}
    _, text = get("https://api.osv.dev/v1/querybatch", json.dumps(q).encode())
    bad = [f"{p['name']} {p['version']}: {', '.join(v['id'] for v in r['vulns'])}"
           for p, r in zip(pk, json.loads(text)["results"]) if r.get("vulns")]
    note("security of crates", "LOOK" if bad else "ok", "; ".join(bad) or f"{len(pk)} crates, none with a known fault")
    _, text = run(["cargo", "update", "--dry-run"])
    keep("crates", text)
    n = len(re.findall(r"^\s+Updating \S+ v", text, re.M))
    note("newer crates", "ok", f"{n} could be updated (see results/crates.txt)")


# --- Suno ------------------------------------------------------------------

def server():
    code, text = run(["cargo", "run", "-q", "--", "probe"], cwd=ROOT / "spike" / "suno-probe")
    keep("probe", text)
    if code != 0 or "Probe finished" not in text:
        last = (text.strip().splitlines() or ["no answer"])[-1]
        note("Suno's MCP server", "FAILED", f"{last} If the sign-in was refused: `cargo run -- login` in spike/suno-probe, with the user")
        return False
    code, text = run([sys.executable, str(ROOT / "maintenance" / "compare-tools.py")])
    keep("compare-tools", text)
    for line in text.splitlines():
        if line.startswith("GONE") and "USES IT" in line:
            note("a tool BlisStudio uses", "FAILED", line)
    unsent = {}
    for tool, arg in re.findall(r"PROBLEM: (\S+) requires `(.+?)`", text):
        unsent.setdefault(arg, []).append(tool)
    for arg, tools in unsent.items():
        note("PROBLEM", "LOOK", f"BlisStudio never sends `{arg}`, which Suno requires for {', '.join(tools)}")
    s = re.search(r"Summary: (.*)", text)
    note("Suno's MCP server", "ok" if code == 0 else "LOOK", (s.group(1) if s else text[-200:]) + " See results/compare-tools.txt")
    return True


def payload(name):
    v = json.loads((PHASE0 / f"call-{name}.json").read_text(encoding="utf-8"))
    return json.loads(v["result"]["content"][0]["text"])


def facts(probed):
    """What may change without any tool changing, and says something new is there."""
    now = {}
    if probed:
        load = lambda f: json.loads((PHASE0 / f).read_text(encoding="utf-8"))
        usage = payload("account-usage")
        now["server version"] = load("initialize-reply.json")["result"]["serverInfo"]["version"]
        now["models"] = sorted(usage["allowed_models"])
        now["account features"] = sorted(usage["features"])
        now["server prompts"] = sorted(p["name"] for p in load("prompts-list.json"))
        now["server resources"] = sorted(r["uri"] for r in load("resources-list.json"))
    _, text = get("https://api.suno.com/.well-known/oauth-protected-resource/mcp")
    now["sign-in scopes"] = sorted(json.loads(text)["scopes_supported"])
    # The developer API: its portal, and where its documents would most likely be.
    at, text = get("https://platform.suno.com/")
    words = " ".join(re.sub(r"<script.*?</script>|<style.*?</style>|<[^>]+>", " ", text, flags=re.S).split())
    now["API portal"] = [at.split("?")[0], words[:600]]
    there = []
    for url in ("https://platform.suno.com/docs", "https://platform.suno.com/pricing", "https://docs.suno.com/",
                "https://api.suno.com/openapi.json", "https://suno.com/api", "https://suno.com/developers"):
        try:
            at, _ = get(url)
            if "/auth/login" not in at:
                there.append(url)
        except OSError:
            pass
    now["API documents open to anyone"] = there
    _, text = get("https://suno.com/release-notes")
    now["Suno's release notes"] = sorted(set(re.findall(r"/release-notes/([a-z0-9][a-z0-9.-]+)", text)))
    _, text = get("https://suno.com/terms")
    found = re.search(r"(?:last revised|last updated|effective)[^<]{0,60}20\d\d", text, re.I)
    now["Suno's terms"] = found.group(0) if found else "date not found"

    was = json.loads(SEEN.read_text(encoding="utf-8")) if SEEN.exists() else {}
    for key, value in now.items():
        old = was.get(key)
        if old == value:
            note(key, "ok", "unchanged")
        elif isinstance(value, list) and isinstance(old, list) and key != "API portal":
            plus, minus = [v for v in value if v not in old], [v for v in old if v not in value]
            note(key, "LOOK", f"new: {', '.join(plus) or 'none'}; gone: {', '.join(minus) or 'none'}")
        else:
            note(key, "LOOK", f"was {old}; is {value}")
    (OUT / "seen.json").write_text(json.dumps({**was, **now, "checked": time.strftime("%Y-%m-%d")},
                                              indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def github():
    repo = ["-R", "ldefontenay/blisstudio"]
    _, issues = run(["gh", "issue", "list", *repo, "--json", "number,title", "-q", '.[]|"#\\(.number) \\(.title)"'])
    note("reports on GitHub", "LOOK" if issues.strip() else "ok", issues or "none open")
    _, runs = run(["gh", "run", "list", *repo, "-L", "3", "--json", "name,conclusion", "-q", '.[]|"\\(.name) \\(.conclusion)"'])
    note("GitHub builds", "LOOK" if "failure" in runs or not runs.strip() else "ok", ", ".join(runs.split("\n")).strip(", "))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    if "sign-in" in sys.argv:
        (DATA / "signed-in").mkdir(exist_ok=True)
        code, _ = run(["cargo", "build"])
        if code == 0:
            subprocess.Popen([str(ROOT / "target" / "debug" / "blisstudio.exe")], cwd=ROOT,
                             env={**os.environ, "BLISSTUDIO_DATA": str(DATA / "signed-in")})
            print("The check-up's own BlisStudio is open. File, Sign in to Suno, then close it.")
        else:
            print("BlisStudio did not build.")
        return
    began = time.time()

    def guarded(name, f, *a):
        try:
            return f(*a)
        except Exception as e:  # one check's trouble must not hide the others
            note(name, "FAILED", f"{type(e).__name__}: {e}")

    with ThreadPoolExecutor(12) as pool:
        go = lambda name, f, *a: pool.submit(guarded, name, f, *a)
        jobs = [go("formatting", tidy), go("maps", lists_agree), go("crates", crates), go("GitHub", github)]
        probed, exe = go("probe", server), go("build", build)
        jobs.append(go("facts", lambda: facts(probed.result())))
        if exe.result():
            jobs += [go("unit", unit, exe.result()),
                     go("explore", live, exe.result(), "live_explore_play_and_comments", "signed-out-1"),
                     go("pages", live, exe.result(), "live_creator_and_playlist", "signed-out-2"),
                     go("signed in", live, exe.result(), "live_signed_in_pages", "signed-in")]
            if probed.result():
                jobs.append(go("replies", live, exe.result(), "live_replies_are_understood", "signed-out-1"))
                jobs[-2].result()  # the same browser folder, one at a time
                signed_in = any(n == "sign-in" and s == "ok" for n, s, _ in results)
                if "--read" in sys.argv:
                    note("changing a playlist", "NOT CHECKED", "--read was given")
                elif signed_in:
                    jobs.append(go("changing a playlist", changes, exe.result()))
                else:
                    note("changing a playlist", "NOT CHECKED", "the check-up's browser is not signed in")
        for j in jobs:
            j.result()

    order = ["FAILED", "LOOK", "NOT CHECKED", "ok"]
    for state in order:
        for name, s, what in results:
            if s == state:
                print(f"{s}: {name}" + (f": {what}" if what else ""))
    print(f"\n{', '.join(f'{sum(r[1] == s for r in results)} {s}' for s in order)}, in {time.time() - began:.0f} seconds.")
    if "--accept" in sys.argv:
        (SEEN).write_text((OUT / "seen.json").read_text(encoding="utf-8"), encoding="utf-8")
        print(run([sys.executable, str(ROOT / "maintenance" / "compare-tools.py"), "--accept"])[1].splitlines()[-1])
    sys.exit(1 if any(r[1] == "FAILED" for r in results) else 0)


main()
