// Run with node maintenance/studio-projects.cjs. No browser, account or network.
const assert = require("node:assert/strict");
const vm = require("node:vm");
const fs = require("node:fs");
const path = require("node:path");
const source = fs.readFileSync(path.join(__dirname, "../src/studio.js"), "utf8");

function fixture(mode) {
    let result, popup, modal, batch = 0, clock = 0;
    const clicks = [];
    const el = (innerText, props = {}) => ({
        innerText, isConnected: true, getClientRects: () => [1],
        getBoundingClientRect: () => ({x: 10, y: 10}),
        getAttribute: () => null, scrollIntoView() {}, ...props
    });
    const panel = el("My Projects", {querySelectorAll: () => rows.map(r => r.title)});
    let active = mode === "restored";
    const heading = el("My Projects", {closest: () => panel});
    const rows = [0,1,2].map(n => {
        const name = "Same (Cover)";
        const title = el(name, {click() { active = true; clicks.push(n); }});
        const row = {title};
        const remove = () => {
            title.isConnected = false;
            rows.splice(rows.indexOf(row), 1);
            modal = null;
            clicks.push(n);
        };
        const menu = el("", {dispatchEvent() {
            const parentElement = {parentElement: {parentElement: {innerText: "Open\nDetails\nDuplicate\nDelete"}}};
            popup = el("Delete", {parentElement, click() {
                if (mode === "direct") return remove();
                const confirm = el("Delete", {click: remove});
                const text = mode === "unsafe" ? "Delete permanently " + name : "Delete " + name;
                modal = el(text, {querySelectorAll: () => [confirm, el("Cancel")]});
            }});
        }});
        title.parentElement = el(name + "\nDec 30, 2026", {
            querySelector: () => menu,
            querySelectorAll: selector => selector.includes("labelledby") ? [title] : [menu]
        });
        return row;
    });
    let exporting = false;
    const project = el("Project menu Same (Cover)", {dispatchEvent() {
        popup = el("Open Project", {click() { active = false; popup = null; }});
    }});
    const menu = el("Export menu", {dispatchEvent() { exporting = true; }});
    const multi = el("Multitrack", {click() { clicks.push("multitrack"); }});
    const document = {body: {innerText: ""}, querySelectorAll(selector) {
        if (selector.startsWith("h1")) return active ? [] : [heading];
        if (selector.startsWith('[aria-label^="Volume') && active) {
            const name = exporting && mode === "changed-export" ? "Piano" : "Bass";
            return [el("", {getAttribute: () => "Volume, " + name})];
        }
        if (selector.startsWith('button[aria-label^="Project menu')) return active ? [project] : [];
        if (selector.startsWith("button") && active)
            return [project, menu, popup, exporting && multi].filter(Boolean);
        if (selector.startsWith("dialog")) return [panel, modal].filter(Boolean);
        if (selector.startsWith("button")) return [popup].filter(Boolean);
        return [];
    }};
    const window = {chrome: {webview: {postMessage: s => { result = JSON.parse(s); }}}};
    const run = vm.runInNewContext("(" + source + ")", {
        window, document, crypto: {randomUUID: () => String(++batch)},
        MouseEvent: class {}, Date: {now: () => clock},
        setTimeout: (callback,ms) => { clock += ms; callback(); }
    });
    return {rows, clicks, async act(args) { result = null; await run(args); return result; }};
}

(async () => {
    for (const mode of ["direct", "confirm", "unsafe", "stale", "reordered", "edited", "reloaded"]) {
        const f = fixture(mode);
        const list = await f.act({op:"list"});
        assert.equal(list.items.length,3);
        assert.equal(new Set(list.items.map(i => i.key)).size,3);
        const selection = list.items[1];
        if (mode === "stale") f.rows.splice(0,1);
        if (mode === "reordered") f.rows.reverse();
        if (mode === "edited") selection.title += " changed";
        if (mode === "reloaded") await f.act({op:"list"});
        const result = await f.act({op:"delete",selection});
        if (mode === "direct" || mode === "confirm") {
            assert.equal(result.ok,true);
            assert.equal(result.items.length,2);
            assert.deepEqual(f.clicks,[1]);
            assert.equal((await f.act({op:"delete",selection})).why,"changed");
        } else {
            assert.equal(result.ok,false);
            assert.deepEqual(f.clicks,[]);
        }
    }
    const f = fixture();
    assert.equal((await f.act({title:"Same (Cover)"})).why,"ambiguous");
    assert.equal((await f.act({title:"Other title"})).why,"missing");
    const restored = fixture("restored");
    assert.equal((await restored.act({title:"Same (Cover)"})).why,"ambiguous");
    for (const mode of ["export", "changed-export"]) {
        const g = fixture(mode);
        const selection = (await g.act({op:"list"})).items[1];
        const title = selection.title;
        const opened = await g.act({op:"open",title,selection});
        assert.deepEqual(opened.items, ["Bass"]);
        assert.deepEqual(g.clicks, [1]);
        const result = await g.act({title,tracks:opened.items});
        if (mode === "export") {
            // Success comes from WebView2, never from clicking Multitrack.
            assert.equal(result, null);
            assert.deepEqual(g.clicks, [1, "multitrack"]);
        } else {
            assert.equal(result.why, "changed");
            assert.deepEqual(g.clicks, [1]);
        }
    }
    console.log("Studio: 12 offline checks passed.");
})().catch(err => {console.error(err); process.exitCode = 1;});
