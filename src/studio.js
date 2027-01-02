async ({title, tracks, id, op, selection}) => {
    const send = (ok, why, items) => window.chrome.webview.postMessage(
        JSON.stringify({kind: "done", ok, why, items}));
    const visible = selector => [...document.querySelectorAll(selector)]
        .filter(el => el.getClientRects().length && !el.disabled);
    const button = name => visible("button, [role=menuitem]").find(el =>
        (el.getAttribute("aria-label") || el.innerText).trim() === name);
    // Studio opens its context menus on mousedown, before a click.
    const openMenu = target => {
        const bounds = target.getBoundingClientRect();
        target.dispatchEvent(new MouseEvent("mousedown", {
            bubbles: true, cancelable: true, button: 0,
            clientX: bounds.x + 5, clientY: bounds.y + 5
        }));
    };
    const names = () => visible('[aria-label^="Volume, "]')
        .map(el => el.getAttribute("aria-label").slice(8));
    const wait = async (test, reason) => {
        const end = Date.now() + 18000;
        while (Date.now() < end) {
            const value = test();
            if (value) return value;
            if (button("Log in") || button("Sign in")) throw Error("signed-out");
            await new Promise(resolve => setTimeout(resolve, 200));
        }
        throw Error(reason);
    };
    const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
    const picker = () => visible("h1,h2,h3,[role=heading]").find(el =>
        el.innerText.trim() === "My Projects")?.closest('[role=dialog],dialog');
    const cards = panel => {
        if (!panel) return [];
        const list = [];
        for (const title of panel.querySelectorAll("button[aria-labelledby]")) {
            if (!title.getClientRects().length || !title.innerText.trim()) continue;
            let row = title.parentElement;
            while (row && row !== panel && !row.querySelector('button[data-context-menu-trigger="true"]'))
                row = row.parentElement;
            if (!row || row === panel || row.querySelectorAll("button[aria-labelledby]").length !== 1)
                continue;
            const triggers = row.querySelectorAll('button[data-context-menu-trigger="true"]');
            if (triggers.length !== 1) continue;
            const name = title.innerText.trim();
            const detail = row.innerText.trim().slice(name.length).trim().replace(/\s*\n\s*/g, ", ");
            list.push({node: title, menu: triggers[0], title: name, detail});
        }
        return list;
    };
    const openPicker = async () => {
        const menu = () => visible('button[aria-label^="Project menu "]')[0];
        await wait(() => picker() || button("Browse Studio projects") || menu(), "project");
        if (button("Turn off What's This?")) {
            button("Turn off What's This?").click();
            await pause(300);
        }
        if (!picker()) {
            if (button("Browse Studio projects")) button("Browse Studio projects").click();
            else {
                openMenu(menu());
                (await wait(() => button("Open Project"), "picker")).click();
            }
        }
        const panel = await wait(picker, "picker");
        // Newest First can arrive before the first batch of titles.
        let last = "", stable = 0;
        return wait(() => {
            if (picker() !== panel) throw Error("changed");
            const rows = cards(panel);
            if (!rows.length && !/no projects|no results|haven't created|no studio projects/i.test(panel.innerText))
                return false;
            const snapshot = JSON.stringify(rows.map(r => [r.title, r.detail]));
            stable = snapshot === last ? stable + 1 : 0;
            last = snapshot;
            return stable >= 4 ? rows : false;
        }, "picker");
    };
    // These references belong only to this My Projects dialog. Titles, dates
    // and even the cover pictures can all be identical for different projects.
    const remember = rows => {
        const batch = crypto.randomUUID();
        const items = rows.map(({title, detail}, i) => ({title, detail, key: batch + "-" + i}));
        const panel = picker();
        window.__blisPickStudio = selection => {
            const current = cards(picker());
            const i = items.findIndex(item => item.key === selection.key);
            if (i < 0 || panel !== picker() || current.length !== rows.length ||
                selection.title !== items[i].title || selection.detail !== items[i].detail ||
                current.some((r, n) => r.node !== rows[n].node || r.menu !== rows[n].menu ||
                    r.title !== rows[n].title || r.detail !== rows[n].detail)) throw Error("changed");
            return rows[i];
        };
        return items;
    };
    const resolve = () => {
        if (typeof window.__blisPickStudio !== "function") throw Error("changed");
        return window.__blisPickStudio(selection);
    };
    const removeProject = async () => {
        const row = resolve();
        const panel = picker();
        const before = cards(panel);
        row.menu.scrollIntoView({block: "nearest"});
        resolve();
        const previous = new Set(visible("button,[role=menuitem]"));
        openMenu(row.menu);
        const item = await wait(() => {
            const choices = visible("button,[role=menuitem]").filter(b => {
                if (previous.has(b) || b.innerText.trim() !== "Delete") return false;
                const labels = b.parentElement?.parentElement?.parentElement?.innerText.trim().split(/\n+/);
                return labels && ["Open","Details","Duplicate","Delete"].every(x => labels.includes(x));
            });
            return choices.length === 1 && choices[0];
        }, "delete-menu");
        resolve();
        const dialogs = () => visible('dialog,[role=dialog],[role=alertdialog]');
        const prior = new Set(dialogs());
        if (!item.isConnected) throw Error("changed");
        delete window.__blisPickStudio;
        item.click();
        // Some versions ask again. Never choose a permanent-delete action.
        let answered = false;
        await wait(() => {
            const modal = dialogs().find(d => !prior.has(d));
            if (modal) {
                if (answered) return false;
                const current = cards(panel);
                if (picker() !== panel || current.length !== before.length ||
                    current.some((r,i) => r.node !== before[i].node || r.title !== before[i].title ||
                        r.detail !== before[i].detail)) throw Error("delete-unconfirmed");
                const buttons = [...modal.querySelectorAll("button")];
                const confirm = buttons.filter(b => /^(delete|delete project|move to trash)$/i.test(b.innerText.trim()));
                if (!modal.innerText.includes(row.title) || /permanent|cannot be undone/i.test(modal.innerText) ||
                    confirm.length !== 1 || !buttons.some(b => b.innerText.trim() === "Cancel"))
                    throw Error("delete-unconfirmed");
                answered = true;
                confirm[0].click();
                return false;
            }
            if (picker() !== panel) return false;
            const left = cards(panel);
            const rest = before.filter(r => r.node !== row.node);
            return !row.node.isConnected && left.length === rest.length &&
                left.every((r,i) => r.node === rest[i].node && r.title === rest[i].title);
        }, "delete-unconfirmed");
        await pause(600);
        const remaining = cards(panel);
        const expected = before.filter(r => r.node !== row.node);
        if (picker() !== panel || remaining.length !== expected.length ||
            remaining.some((r,i) => r.node !== expected[i].node || r.title !== expected[i].title))
            throw Error("delete-unconfirmed");
        send(true, "", remember(remaining));
    };
    try {
        const project = "Project menu " + title;
        if (id) {
            const start = () => visible("button").find(el => el.innerText.startsWith("Edit Your Song"));
            await wait(() => start() || names().length, "library");
            if (!start()) throw Error("busy-project");
            start().click();
            const search = await wait(() => visible('input[placeholder="Search"]')[0], "library");
            const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
            setter.call(search, title);
            search.dispatchEvent(new Event("input", {bubbles: true}));
            // Same-title covers can differ by less than a second. Match the artwork's clip ID.
            const row = () => visible('[role="group"][data-clip-status="complete"]').find(el =>
                el.getAttribute("aria-label") === title && [...el.querySelectorAll("img")].some(img =>
                    [img.src, img.dataset.src].some(url => url?.includes(id))));
            const open = await wait(() => [...(row()?.querySelectorAll("button") || [])]
                .find(el => el.innerText.trim() === "Open"), "song");
            open.click();
            const mix = await wait(() => button("Single-track\nUse the full mix"), "mix");
            mix.click();
            const clip = () => visible("button").find(el => {
                const label = el.getAttribute("aria-label") || "";
                return label.startsWith("Remove ") && label.endsWith(" bars · " + title);
            });
            await wait(() => clip() && button("Split Stems"), "clip");
            button("Split Stems").click();
            (await wait(() => button("Advanced"), "advanced")).click();
            await wait(() => button("Show stems") && button("Split"), "advanced");
            const countLabel = () => document.body.innerText.match(/^\d+ stems?$/mi)?.[0];
            let count;
            let stable = 0;
            for (let attempt = 0; attempt < 20 && stable < 5; attempt++) {
                await new Promise(resolve => setTimeout(resolve, 400));
                const current = countLabel();
                stable = current && current === count ? stable + 1 : 0;
                count = current;
            }
            if (stable < 5) count = undefined;
            const split = button("Split");
            if (!split) throw Error("advanced");
            if (!clip()) throw Error("clip");
            const labels = visible("button").map(el => el.getAttribute("aria-label") || "");
            const selected = labels.filter(label => label.startsWith("Remove ") && !label.includes(" bars · "))
                .map(label => label.slice(7));
            const price = split.parentElement.innerText.match(/\d+ credits?/i)?.[0];
            send(true, "", [
                clip().getAttribute("aria-label").slice(7),
                "Selected in Advanced Split: " + (selected.join(", ") || "none"),
                "Existing stems: " + (count || "count unavailable"),
                "Cost: " + (price || "not shown by Studio"),
                "No split requested."
            ].join("\r\n"));
            return;
        }

        if (op === "list") {
            send(true, "", remember(await openPicker()));
            return;
        }
        if (op === "delete") {
            await removeProject();
            return;
        }
        if (!tracks) {
            const ready = () => !picker() && button(project) && names().length > 0;
            let row;
            if (op === "open") {
                row = resolve();
                delete window.__blisPickStudio;
            } else {
                // A restored project can have the same title as another one.
                // Check the picker even if the current title already matches.
                const choices = (await openPicker()).filter(r => r.title === title);
                if (!choices.length) throw Error("missing");
                if (choices.length !== 1) throw Error("ambiguous");
                row = choices[0];
            }
            row.node.click();
            await wait(ready, "empty");
            let list = names();
            for (let i = 0; i < 5; i++) {
                await new Promise(resolve => setTimeout(resolve, 300));
                const current = names();
                if (JSON.stringify(list) !== JSON.stringify(current)) {
                    if (i === 4) throw Error("changed");
                    list = current;
                }
            }
            if (!button(project) || !list.length) throw Error("project");
            send(true, "", list);
            return;
        }
        const unchanged = () => !picker() && button(project) && JSON.stringify(names()) === JSON.stringify(tracks);
        if (!unchanged() || !button("Export menu")) throw Error("changed");
        if (document.body.innerText.includes("What's This?") && button("Turn off What's This?")) {
            button("Turn off What's This?").click();
            await new Promise(resolve => setTimeout(resolve, 300));
        }
        const target = button("Export menu");
        openMenu(target);
        const exportButton = await wait(() => button("Multitrack"), "export");
        if (!unchanged()) throw Error("changed");
        exportButton.click();
        // Only WebView2's completed download event can report success.
    } catch (error) {
        send(false, error.message);
    }
}
