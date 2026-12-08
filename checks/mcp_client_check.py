# Talks to `python -m pontiac mcp` with the official MCP client library (pip install mcp), as an assistant's program would:
# the handshake, the tool and prompt lists, one whole solve with a question about it, and the errors an assistant sees
# for a wrong argument, a file outside the work folder and an unknown tool. Run from the repository root.
import asyncio, json, os, time
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
def text(r): return "\n".join(c.text for c in r.content if hasattr(c, "text"))
async def main():
    params = StdioServerParameters(command="python3", args=["-m", "pontiac", "mcp"], env={**os.environ, "PONTIAC_WORK": "/tmp/mcpwork"})
    async with stdio_client(params) as (r, w):
        async with ClientSession(r, w) as s:
            init = await s.initialize(); print("handshake:", init.server_info.name, init.server_info.version, "| protocol", init.protocol_version, "| capabilities:", [k for k, v in init.capabilities.model_dump().items() if v])
            tools = (await s.list_tools()).tools; print("tools:", len(tools), [t.name for t in tools])
            bad = [t.name for t in tools if not t.description or t.input_schema.get("type") != "object"]; print("tools without a description or a proper input schema:", bad or "none")
            prompts = (await s.list_prompts()).prompts; print("prompts:", [p.name for p in prompts])
            if prompts: p = await s.get_prompt(prompts[0].name, {}); print("  first prompt, characters:", sum(len(m.content.text) for m in p.messages))
            g = await s.call_tool("guide", {}); print("guide:", len(text(g)), "characters, error:", g.is_error)
            v = await s.call_tool("version", {}); print("version:", text(v)[:120])
            lst = await s.call_tool("example_spot", {}); print("example_spot, no name:", text(lst)[:110]); ex = await s.call_tool("example_spot", {"name": "river_quick"}); spot = None
            t = text(ex); print("example_spot:", t[:140].replace("\n", " "))
            try: j = json.loads(t); spot = j.get("spot", j)
            except Exception as e: print("  example_spot is not JSON:", e)
            if spot:
                spot["target_exploitability_pct"] = 1.0; spot["max_seconds"] = 60
                e = await s.call_tool("estimate", {"spot": spot}); print("estimate:", text(e)[:200].replace("\n", " "), "| error:", e.is_error)
                st = await s.call_tool("solve_start", {"spot": spot, "save": "mcp_test.pontiac"}); print("solve_start:", text(st)[:200].replace("\n", " "), "| error:", st.is_error)
                try: job = json.loads(text(st)).get("job") or json.loads(text(st)).get("job_id")
                except Exception: job = None
                t0 = time.time()
                while job and time.time() - t0 < 300:
                    js = await s.call_tool("job_status", {"job": job, "wait_seconds": 20}); d = json.loads(text(js))
                    print("  job_status:", {k: d[k] for k in d if k in ("state", "status", "done", "seconds", "error")}, "| last line:", str(d.get("log") or d.get("last_lines") or "")[-90:].replace("\n", " "))
                    print("   status keys:", list(d.keys()))
                    if d.get("state") in ("done", "failed", "stopped", "finished") or d.get("done") or d.get("finished") or d.get("error") or d.get("result"): print("  result keys:", list((d.get("result") or {}).keys())[:10]); break
            if spot:
                q = await s.call_tool("query", {"file": "mcp_test.pontiac", "node": "river", "hand": "AQs"}); print("query on the solved file:", text(q)[:200].replace("\n", " "), "| error:", q.is_error)
            lf = await s.call_tool("list_files", {}); print("list_files:", text(lf)[:200].replace("\n", " "))
            bad = await s.call_tool("pushfold", {"stack": 10}); print("pushfold with a wrong argument name:", text(bad)[:200]); pf = await s.call_tool("pushfold", {"stack_bb": 10}); print("pushfold:", text(pf)[:160].replace("\n", " "), "| error:", pf.is_error)
            ic = await s.call_tool("icm", {"stacks": [5000, 3000, 2000], "payouts": [50, 30, 20]}); print("icm:", text(ic)[:160].replace("\n", " "), "| error:", ic.is_error)
            sf = await s.call_tool("sweep_flops", {"flops": 5}); print("sweep_flops:", text(sf)[:160].replace("\n", " "))
            esc = await s.call_tool("query", {"file": "../../etc/passwd", "node": "flop"}); print("a file name pointing outside the work folder:", text(esc)[:140].replace("\n", " "), "| error:", esc.is_error)
            unk = await s.call_tool("no_such_tool", {}); print("unknown tool:", text(unk)[:100], "| error:", unk.is_error)
asyncio.run(main())
