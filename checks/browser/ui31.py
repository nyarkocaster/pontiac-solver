import asyncio
from playwright.async_api import async_playwright
# The sound a finished solve makes: the button in the menu bar steps through chime, engine and nothing, plays each new
# choice once, and the choice is remembered. The page's audio is rendered off-line and its loudness is printed for each
# quarter second, so "it makes a sound" is checked without speakers.
PATCH = """() => { window.__ctxs = []; window.AudioContext = class extends OfflineAudioContext { constructor() { super(1, 44100 * 3.5, 44100); window.__ctxs.push(this); } close() { return Promise.resolve(); } }; }"""
LOUD = """async () => { const c = window.__ctxs.pop(); if (!c) return 'no sound was started'; const b = await c.startRendering(); const d = b.getChannelData(0); const out = []; let peak = 0;
  for (let i = 0; i + 11025 <= d.length; i += 11025) { let s = 0; for (let j = i; j < i + 11025; j++) { s += d[j] * d[j]; peak = Math.max(peak, Math.abs(d[j])); } out.push(Math.round(Math.sqrt(s / 11025) * 1000) / 1000); }
  return { loudnessPerQuarterSecond: out, peak: Math.round(peak * 100) / 100 }; }"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        btn = pg.get_by_role("button", name="Finished-solve sound")
        print("starts as:", await btn.inner_text(), "|", await btn.get_attribute("aria-label"))
        await pg.evaluate(PATCH)
        for _ in range(3):
            await btn.click(); await pg.wait_for_timeout(300)
            print((await btn.inner_text()).strip(), "| stored:", await pg.evaluate("localStorage.getItem('pontiac-sound')"), "|", await pg.evaluate(LOUD))
        await btn.click(); await pg.wait_for_timeout(300); await pg.evaluate(LOUD)
        await pg.reload(); await pg.wait_for_timeout(1500)
        print("after a reload:", (await pg.get_by_role("button", name="Finished-solve sound").inner_text()).strip(), "| stored:", await pg.evaluate("localStorage.getItem('pontiac-sound')"))
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
