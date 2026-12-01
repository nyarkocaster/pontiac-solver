import { solvePercent, stepsToTarget } from "../src/guided/activity";
// a solve whose gap falls as 60 / step^1.1 and stops at 0.5: the target is reached near step 78
const gap = (step: number) => 60 / Math.pow(step, 1.1);
const first = { step: 10, gap: gap(10) }; const out: string[] = [];
if (stepsToTarget(first, { step: 15, gap: gap(15) }, 0.5, 1000) !== 0) throw new Error("too early to tell");
if (Math.abs(stepsToTarget(first, { step: 30, gap: gap(30) }, 0.5, 1000) - 77.6) > 1) throw new Error("steps to the target");
// readings every 10 steps; between them the bar goes on moving with the step count
let lastPct = 0;
for (let step = 20; step <= 77; step++) {
  const read = { step: step - (step % 10), gap: gap(step - (step % 10)) };
  const p = solvePercent(first, read, step, 0.5, 1000);
  if (p < lastPct) throw new Error("went backwards at step " + step);
  if (Math.abs(p - Math.min(97, (100 * step) / 77.6)) > 2) throw new Error("not even with time at step " + step);
  lastPct = p; if (step % 10 === 5) out.push(`${step}:${p.toFixed(0)}%`);
}
console.log(out.join("  "));
if (solvePercent(first, { step: 80, gap: 0.4 }, 80, 0.5, 1000) !== 100) throw new Error("done is 100");
if (solvePercent({ step: 0, gap: 0 }, { step: 0, gap: 0 }, 50, 0, 200) !== 25) throw new Error("step count when there is no target");
console.log("solve percent: all checks passed");
