import asyncio, re, tempfile, os
from playwright.async_api import async_playwright
# From the leak report straight to practice: a record of two heads-up hands is opened, the leak finder reviews them,
# and "Practice" on the costliest decision solves that hand again and opens Practice at that decision with the cards held.
def hand(no, cards, river_act):
    return f"""PokerStars Hand #25000000000{no}: Hold'em No Limit ($0.50/$1.00 USD) - 2026/12/01 12:0{no}:00 ET
Table 'Practice' 2-max Seat #1 is the button
Seat 1: Hero ($30 in chips)
Seat 2: Villain ($30 in chips)
Hero: posts small blind $0.50
Villain: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [{cards}]
Hero: raises $1.50 to $2.50
Villain: calls $1.50
*** FLOP *** [Ks 7h 2d]
Villain: checks
Hero: bets $1.65
Villain: calls $1.65
*** TURN *** [Ks 7h 2d] [9c]
Villain: checks
Hero: checks
*** RIVER *** [Ks 7h 2d 9c] [3s]
Villain: bets $5.50
Hero: {river_act}
*** SUMMARY ***
Total pot $13.80 | Rake $0
Board [Ks 7h 2d 9c 3s]


"""
TEXT = hand(1, "Ah Kd", "calls $5.50") + hand(2, "7s 7d", "folds")
async def main():
    f = os.path.join(tempfile.mkdtemp(), "session.txt"); open(f, "w").write(TEXT)
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Paste a hand history").click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("Open a file").set_input_files(f); await pg.wait_for_timeout(2500)
        box = pg.locator("[aria-label='Leak finder']")
        await box.locator("#leak-count").fill("0"); await box.locator("#leak-size").fill("0")
        # in a small test machine a flop solve is "bigger than the free memory": load one hand and allow it first
        await pg.locator("td button:visible", has_text="Study").first.click(); await pg.wait_for_timeout(2500)
        anyway = pg.locator("label:visible", has_text="Solve anyway").locator("input")
        print("notes:", [flat(x)[:200] for x in await pg.locator("p.text-danger:visible, .text-mine:visible").all_inner_texts()][:3])
        if await anyway.count(): print("ticking Solve anyway"); await anyway.check(); await pg.wait_for_timeout(300)
        await box.locator("button", has_text="Start").click()
        for i in range(360):
            await pg.wait_for_timeout(5000)
            if await box.locator("button", has_text="Stop").count() == 0: break
            if i % 12 == 0: print("  ", flat(await box.locator("[role=status]").first.inner_text())[:150], flush=True)
        print(flat(await box.locator("p.text-sm").first.inner_text()))
        for li in await box.locator("details li").all_inner_texts(): print("   hand:", flat(li))
        rows = box.locator("tr", has=pg.locator("[data-leak-practice]"))
        print("rows with Practice:", await rows.count())
        if not await rows.count(): bad.append("no Practice button in the costliest decisions"); print("PROBLEMS:", bad + errs); await b.close(); return
        print("costliest:", flat(await rows.first.inner_text()))
        await box.screenshot(path="/tmp/shots/leak_practice_button.png")
        await rows.first.locator("[data-leak-practice]").click()
        P = pg.locator("[data-practice]:visible")
        try: await P.wait_for(timeout=900000)
        except Exception: bad.append("Practice did not open: " + flat(await pg.inner_text("body"))[-300:])
        else:
            await pg.wait_for_timeout(2500)
            t = flat(await P.inner_text()); print("practice:", t[:420])
            if "7" not in t: bad.append("the held hand is not shown")
            await pg.screenshot(path="/tmp/shots/leak_practice_open.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
