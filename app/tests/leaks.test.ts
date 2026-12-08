import { summarise, toBb, verbOf, kindLabel, type LeakHand } from "../src/guided/leaks";
const ok = (c: boolean, m: string) => { if (!c) { console.log("FAIL", m); process.exitCode = 1; } };
ok(verbOf("Bet 13") === "bet" && verbOf("Raise to 40") === "raise" && verbOf("All-in 100") === "allin" && verbOf("Call") === "call" && verbOf("Fold") === "fold" && verbOf("Check") === "check", "verbs");
ok(kindLabel("call", "fold") === "Called where folding was best" && kindLabel("bet", "bet") === "Bet, but another size was best", "labels");
const rows = toBb({ ok: true, error: "", startPot: 600, stopped: null, secs: 5, rows: [
  { street: "flop", pot: 600, did: "Bets 200", best: "Checks", didVerb: "bet", bestVerb: "check", loss: 60, share: 0.1, nearest: false },
  { street: "turn", pot: 1000, did: "Calls", best: "Calls", didVerb: "call", bestVerb: "call", loss: 0, share: 1, nearest: false },
  { street: "river", pot: 2000, did: "Calls", best: "Folds", didVerb: "call", bestVerb: "fold", loss: 4, share: 0.4, nearest: true }] }, 6);
ok(Math.abs(rows[0].potBb - 6) < 1e-9 && Math.abs(rows[0].lossBb - 0.6) < 1e-9 && Math.abs(rows[2].potBb - 20) < 1e-9, "big blinds");
const hands: LeakHand[] = [
  { no: 1, cards: "AsKd", board: "Ks 7h 2d 9c 4s", players: 2, state: "done", note: "", secs: 60, rows, stopped: null },
  { no: 2, cards: "QsQd", board: "Ks 7h 2d", players: 3, state: "done", note: "", secs: 80, rows: [rows[0]], stopped: "ended early" },
  { no: 3, cards: "7s7d", board: "Ks 7h 2d", players: 2, state: "failed", note: "no", secs: 0, rows: [{ ...rows[0], lossBb: 99 }], stopped: null }];
const s = summarise(hands);
ok(s.hands === 2 && s.decisions === 4 && Math.abs(s.totalBb - 1.24) < 1e-9 && Math.abs(s.perHandBb - 0.62) < 1e-9, "totals leave failed hands out: " + JSON.stringify([s.hands, s.decisions, s.totalBb]));
ok(s.mistakes === 2 && s.cutShort === 1, "mistakes and cut short");
ok(s.byStreet.map((x) => `${x.street}:${x.decisions}:${x.mistakes}`).join() === "flop:2:2,turn:1:0,river:1:0", "streets " + JSON.stringify(s.byStreet));
// the river call gives up 0.04 bb of a 20 bb pot: under half a percent, so it is not listed as a difference
ok(s.byKind.length === 1 && s.byKind[0].label === "Bet where checking was best" && s.byKind[0].count === 2 && Math.abs(s.byKind[0].lossBb - 1.2) < 1e-9, "kinds " + JSON.stringify(s.byKind));
ok(s.worst.length === 2 && s.worst[0].no === 1 && s.worst[0].street === "flop" && s.worst[0].what === "bet where checking was best", "worst");
ok(summarise([]).hands === 0 && summarise([]).perHandBb === 0, "empty");
console.log(process.exitCode ? "leak sums: FAILED" : "leak sums: all checks passed");
