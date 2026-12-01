import asyncio
from playwright.async_api import async_playwright
# The sound a finished solve makes: the choice (chime, engine, nothing), that it is remembered, and that each sound
# really produces audio. The page's audio is rendered off-line and its loudness is printed for each quarter second.
PATCH = """() => { window.__ctxs = []; window.AudioContext = class extends OfflineAudioContext { constructor() { super(1, 44100 * 3.5, 44100); window.__ctxs.push(this); } close() { return Promise.resolve(); } }; }"""
LOUD = """async () => { const c = window.__ctxs.pop(); const b = await c.startRendering(); const d = b.getChannelData(0); const out = []; let peak = 0;
  for (let i = 0; i + 11025 <= d.length; i += 11025) { let s = 0; for (let j = i; j < i + 11025; j++) { s += d[j] * d[j]; peak = Math.max(peak, Math.abs(d[j])); } out.push(Math.round(Math.sqrt(s / 11025) * 1000) / 1000); }
  return { loudnessPerQuarterSecond: out, peak: Math.round(peak * 100) / 100 }; }"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        # the choice is shown while a solve runs, so start one that takes minutes and stop it at the end
        async def start():
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("button", name="Tournament").click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name="Raise, two callers").click(); await pg.wait_for_timeout(800)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in ["K♠", "7♥", "2♦"]: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(3500); await pg.get_by_role("button", name="Solve this spot").click(); await pg.wait_for_timeout(2500)
        await start()
        sel = pg.get_by_label("When a long solve finishes, play")
        print("choices:", await sel.locator("option").all_inner_texts(), "| starts as:", await sel.input_value())
        await pg.evaluate(PATCH)
        for kind in ["chime", "engine"]:
            await sel.select_option(kind); await pg.get_by_role("button", name="Hear it").click(); await pg.wait_for_timeout(300)
            print(kind, await pg.evaluate(LOUD), "| stored:", await pg.evaluate("localStorage.getItem('pontiac-sound')"))
        await sel.select_option("off"); print("nothing: 'Hear it' shown:", await pg.get_by_role("button", name="Hear it").count() == 1, "| stored:", await pg.evaluate("localStorage.getItem('pontiac-sound')"))
        await sel.select_option("engine")
        await pg.get_by_role("button", name="Stop early").click(); await pg.wait_for_timeout(6000)
        await pg.reload(); await pg.wait_for_timeout(1500)
        print("after a reload, the app's setting:", await pg.evaluate("localStorage.getItem('pontiac-sound')"))
        await pg.wait_for_timeout(3500); print("errors:", errs[:3]); await b.close()
asyncio.run(main())
