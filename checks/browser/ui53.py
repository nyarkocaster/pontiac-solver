import asyncio, re, json, urllib.request, shutil, os
from playwright.async_api import async_playwright
# Practice in turn through the small library files: three files made by the headless program are added to the library,
# one is opened, Practice offers "all 3 small library files, in turn", hands come on different flops with each turn
# solved as it is dealt, grades are given, and the count for the pack is kept apart from the count for one spot.
# Needs /tmp/pack/pack0.plib … pack2.plib (pontiac solve spot.json --library packN.plib).
async def main():
    for i in range(3):
        data = list(open(f"/tmp/pack/pack{i}.plib", "rb").read())
        req = urllib.request.Request("http://127.0.0.1:8765/library_import_file", data=json.dumps({"bytes": data, "fileName": f"pack{i}.plib"}).encode(), method="POST")
        urllib.request.urlopen(req).read()
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Library").first.click(); await pg.wait_for_timeout(1000)
        print("library rows with Open:", await pg.get_by_role("button", name="Open", exact=True).count())
        await pg.get_by_role("button", name="Open", exact=True).first.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=60000); await pg.wait_for_timeout(1000)
        await pg.locator("button.btn-quiet:visible:text-is('Practice')").first.click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act, [data-over]").first.wait_for(timeout=30000)
        sel = P.get_by_label("Which spots to practice")
        print("spots choice:", [flat(t) for t in await sel.locator("option").all_inner_texts()] if await sel.count() else "not offered")
        if not await sel.count(): bad.append("rotation not offered"); print("PROBLEMS:", bad); await b.close(); return
        # one hand on this spot first, so the two counts can be told apart
        for _ in range(14):
            if await P.locator("[data-over]").count(): break
            await pg.keyboard.press("Enter" if await P.locator("[data-continue]").count() else "1"); await pg.wait_for_timeout(700)
        one = flat(await P.locator("[data-session]").inner_text())[:60]
        await sel.select_option("true"); await pg.wait_for_timeout(2500)
        flops = set(); grades = 0
        for hand in range(9):
            await P.locator("button.act, [data-over]").first.wait_for(timeout=60000)
            if await P.locator("[role=alert]").count(): print("   alert:", flat(await P.locator("[role=alert]").inner_text())[:200])
            if await P.locator("[data-spot]").count(): print("   spot:", flat(await P.locator("[data-spot]").inner_text())[-40:])
            if await P.locator("[data-spot]").count(): flops.add(flat(await P.locator("[data-spot]").inner_text())[-8:])
            for _ in range(16):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(600); continue
                n = await P.locator("button.act:not([disabled])").count()
                if n: await pg.keyboard.press("1" if hand % 2 else str(n)); grades += 1
                await pg.wait_for_timeout(900)
            if not await P.locator("[data-over]").count(): bad.append(f"hand {hand} did not end: {flat(await P.inner_text())[-200:]}"); break
            if hand == 4: await pg.screenshot(path="/tmp/shots/practice_pack.png")
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(1500)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(1500)
        print("flops played:", sorted(flops)); print("alerts:", [flat(t) for t in await P.locator("[role=alert]").all_inner_texts()])
        pack = flat(await P.locator("[data-session]").inner_text())[:70]; print("count on one spot:", one); print("count on the pack:", pack)
        if len(flops) < 2: bad.append("the flop never changed")
        m = re.search(r"(\d+) hands", pack)
        if not m or int(m.group(1)) < 8: bad.append("pack hands not counted")
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(600)
        print("back in a result:", await pg.locator(".res-grid button.action-row:visible").count() > 0)
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
