//! Three-player game starting on the flop, turn or river: betting tree, exact terminal
//! evaluation with card removal, and a multithreaded DCFR solver.
use crate::cards::*;
use rayon::prelude::*;
use std::cell::UnsafeCell;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Action { Fold, Check, Call, Bet(f64), Raise(f64), AllIn(f64) }
impl Action {
    pub fn label(&self) -> String {
        match self {
            Action::Fold => "Fold".into(), Action::Check => "Check".into(), Action::Call => "Call".into(),
            Action::Bet(x) => format!("Bet {:.0}", x), Action::Raise(x) => format!("Raise to {:.0}", x),
            Action::AllIn(x) => format!("All-in {:.0}", x),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Decision, FoldEnd, Showdown, Chance }

pub const NO_STREET: usize = usize::MAX;

#[derive(Default)]
pub struct NodeData {
    // Both tables are actions x hands[player], kept as 16-bit numbers with one scale per node
    // (the real value is entry * scale / 32767). Half the memory of plain 32-bit storage, and the
    // solver's speed is limited by how fast memory can be read.
    pub regrets: Vec<i16>,
    pub strat_sum: Vec<i16>,
    pub regret_scale: f32,
    pub sum_scale: f32,
}

pub struct Node {
    pub kind: Kind,
    /// decision: who acts. fold end: who wins.
    pub player: usize,
    pub actions: Vec<Action>,
    /// decision: one per action. chance: one per entry of `cards`.
    pub children: Vec<usize>,
    /// chance only: the cards that can come, and how many real cards each one stands for
    pub cards: Vec<u8>,
    pub weights: Vec<f32>,
    /// chance only: cards not on the board before this deal
    pub remaining: f64,
    /// cards dealt inside the tree to reach this node: [turn, river], 255 = not dealt here
    pub dealt: [u8; 2],
    /// index into `Game::streets` of the final board this node sits on (NO_STREET before the river card)
    pub street: usize,
    /// chips each player has put in since the start of the tree
    pub invested: [f64; 3],
    pub folded: [bool; 3],
    /// the largest amount in at the start of this street (the bet a raise multiplies starts from here)
    pub base: f64,
    /// terminal nodes: the pots to award as (chips after rake, who contests it). A pot with one
    /// contestant is simply returned to them (an uncalled bet, or a walk).
    pub pots: Vec<(f64, [bool; 3])>,
    pub data: UnsafeCell<NodeData>,
    /// fixed strategy (actions x hands[player]). A hand whose entries are all zero or negative
    /// is not locked and keeps being solved.
    pub locked: Option<Vec<f32>>,
    /// where this node sits among the removed lines (`NO_CUTS` = nothing below here is removed)
    pub cuts_at: u32,
    /// the number of each action in the full list, kept only where a size was added (empty otherwise)
    pub nums: Vec<u8>,
    /// true when every hand at this node is locked
    pub full_lock: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Config {
    /// 3 cards (flop), 4 cards (turn) or 5 cards (river)
    pub board: Vec<u8>,
    pub pot: f64,
    pub stack: f64,
    pub ranges: [Vec<f32>; 3],
    /// pot-fraction bet sizes on each street
    pub flop_bet_sizes: Vec<f64>,
    pub turn_bet_sizes: Vec<f64>,
    pub bet_sizes: Vec<f64>,
    pub raise_sizes: Vec<f64>,
    pub flop_max_raises: usize,
    pub turn_max_raises: usize,
    pub max_raises: usize,
    /// how many cards per rank to deal on the turn / river (0 = every card, exact)
    pub turn_cards: usize,
    pub river_cards: usize,
    /// all-in is offered when the remaining stack is at most this multiple of the pot
    pub allin_spr: f64,
    pub extra: Extra,
}

/// Optional settings; `Default` gives equal stacks, no rake, nobody folded.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Extra {
    /// stack behind per player; `None` gives everyone `Config::stack`
    pub stacks: Option<[f64; 3]>,
    /// players who folded before the tree starts (their chips are already in `Config::pot`)
    pub folded: [bool; 3],
    /// share of the pot taken as rake, and the most that can be taken (0 cap = no cap)
    pub rake_rate: f64,
    pub rake_cap: f64,
    /// the smallest legal opening bet in the units of `Config::pot` (the big blind); 0 = none
    #[serde(default)]
    pub min_bet: f64,
    /// raise sizes as multiples of the bet being raised (2.5 = raise to 2.5 times the bet)
    pub raise_mults: Vec<f64>,
    /// play for tournament prize money instead of chips
    pub icm: Option<crate::icm3::IcmCfg>,
    /// bets and raises left out of the tree. Each is a betting line from the start of the tree,
    /// written as the number of each action in the full list at its decision, joined by "-"
    /// ("0-2" = the first action, then the third). Cards are not part of a line: a removed bet is
    /// gone on every turn and river card.
    #[serde(default)]
    pub removed: Vec<String>,
    /// where in `removed` this tree starts (a tree cut out of a bigger one, as an exact turn solve is)
    #[serde(default)]
    pub removed_start: u32,
    /// bet or raise sizes added at single decisions. Each is the betting line to the decision (as in
    /// `removed`, empty for the first decision), then "+" and the chips: the size of a bet, or the
    /// amount a raise goes to on that street ("0-2+350"). An added action is numbered 200, 201, …
    /// at its decision, so the numbers of the usual actions never move.
    #[serde(default)]
    pub added: Vec<String>,
}

/// The removed lines as a tree of action numbers, walked alongside the game tree while it is built.
#[derive(Default, Clone)]
pub struct Cuts { kids: Vec<HashMap<u8, u32>>, cut: Vec<bool>, adds: Vec<Vec<f64>> }
/// The number of the first added action at a decision.
pub const ADDED: usize = 200;
pub const NO_CUTS: u32 = u32::MAX;
impl Cuts {
    pub fn new(lines: &[String], added: &[String]) -> Result<Self, String> {
        let mut c = Cuts { kids: vec![HashMap::new()], cut: vec![false], adds: vec![vec![]] };
        for add in added {
            let (line, chips) = add.split_once('+').ok_or_else(|| format!("'{add}' is not a size to add"))?;
            let chips: f64 = chips.trim().parse().map_err(|_| format!("'{add}' is not a size to add"))?;
            if !(chips > 0.0) || !chips.is_finite() { return Err(format!("'{add}' is not a size to add")); }
            let mut at = 0usize;
            for part in line.split('-').filter(|x| !x.trim().is_empty()) {
                let a: u8 = part.trim().parse().map_err(|_| format!("'{add}' is not a size to add"))?;
                at = match c.kids[at].get(&a) { Some(&n) => n as usize, None => { c.kids.push(HashMap::new()); c.cut.push(false); c.adds.push(vec![]); let n = c.kids.len() - 1; c.kids[at].insert(a, n as u32); n } };
            }
            if c.adds[at].len() >= 50 { return Err("too many sizes added at one decision".into()); }
            c.adds[at].push(chips);
        }
        for line in lines {
            let mut at = 0usize;
            for part in line.split('-') {
                let a: u8 = part.trim().parse().map_err(|_| format!("'{line}' is not a line to remove"))?;
                at = match c.kids[at].get(&a) { Some(&n) => n as usize, None => { c.kids.push(HashMap::new()); c.cut.push(false); c.adds.push(vec![]); let n = c.kids.len() - 1; c.kids[at].insert(a, n as u32); n } };
            }
            if at == 0 { return Err("a line to remove cannot be empty".into()); }
            c.cut[at] = true;
        }
        Ok(c)
    }
    /// The place reached from `at` by action number `a` of the full list.
    pub fn step(&self, at: u32, a: usize) -> u32 {
        if at == NO_CUTS || a > 255 { return NO_CUTS; }
        self.kids.get(at as usize).and_then(|k| k.get(&(a as u8))).copied().unwrap_or(NO_CUTS)
    }
    /// The sizes added at `at`, in chips.
    pub fn added(&self, at: u32) -> &[f64] { if at == NO_CUTS { &[] } else { self.adds.get(at as usize).map(|v| v.as_slice()).unwrap_or(&[]) } }
    /// True when action number `a` at `at` is one of the removed lines.
    pub fn is_cut(&self, at: u32, a: usize) -> bool { let n = self.step(at, a); n != NO_CUTS && self.cut[n as usize] }
}

/// One hand in a showdown sweep: hand index, strength group, its two cards, position in the player's hand list.
#[derive(Clone, Copy)]
pub struct HandInfo { pub h: u16, pub k: u16, pub a: u8, pub b: u8, pub pos: u16 }

/// Showdown ordering for one final (five-card) board.
pub struct Street {
    pub card: u8,              // the river card dealt (255 when the tree starts on the river)
    pub strength: Vec<u32>,    // per hand index, 0 = blocked by the board
    /// strength order by card pair: rank[a * W + b] = 1 + index of the hand's strength group (0 = no such hand)
    pub rank: Vec<u16>,
    /// each player's hands that are possible on this board, weakest first
    pub sorted: [Vec<u16>; 3],
    /// the same lists with each hand's cards, strength group and place in the player's hand list alongside
    pub info: [Vec<HandInfo>; 3],
    /// per card: every possible hand holding it as (strength group, hand index), weakest first
    pub by_card: Vec<Vec<(u16, u16)>>,
}

/// Row width of the card-by-card tables (52 cards padded to a multiple of 8 for vector maths).
pub const W: usize = 56;

pub struct Game {
    pub deck: Deck,
    pub cfg: Config,
    pub nodes: Vec<Node>,
    pub streets: Vec<Street>,
    /// final-board index by (turn card, river card) dealt in the tree
    pub street_of: HashMap<(u8, u8), usize>,
    /// the cards dealt after a given board prefix (key: turn card dealt in the tree, 255 = none yet)
    pub samples: HashMap<u8, Vec<(u8, f32)>>,
    /// stack behind per player at the start of the tree
    pub stacks: [f64; 3],
    pub valid: Vec<u16>,          // hands not blocked by the starting board
    pub card_hands: Vec<Vec<u16>>, // per card: valid hands containing it
    pub hands: [Vec<u16>; 3],     // each player's hands with non-zero weight
    pub hpos: [Vec<u32>; 3],      // hand index -> position in hands[p] (u32::MAX if absent)
    pub allocated: bool,
    /// unique per game; keeps per-thread scratch memory from leaking between games
    pub id: u64,
    /// when set, best-response checks may deviate at locked nodes too (for testing)
    pub br_ignores_locks: bool,
    /// prize-money payoffs, when the spot is played for prizes
    pub icm: Option<crate::icm3::Icm3>,
    /// set to abandon a solver step part-way: nothing is learned after it is set
    pub stop: std::sync::atomic::AtomicBool,
    /// the removed lines of `cfg.extra.removed`
    pub cuts: Cuts,
}

// Solver threads only ever touch disjoint river subtrees at the same time.
unsafe impl Sync for Game {}
unsafe impl Sync for Node {}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Train(u32), Average, BestResponse }

#[derive(Clone)]
/// `last_inc`: the last bet or full raise on this street. `noraise`: players who had already matched the
/// betting when an all-in for less than a full raise came in; they may call or fold, not raise again.
struct St { inv: [f64; 3], folded: [bool; 3], acted: [bool; 3], raises: usize, last_inc: f64, base: f64, cuts_at: u32, noraise: [bool; 3] }

fn make_street(deck: &Deck, board: &[u8], card: u8, hands: &[Vec<u16>; 3]) -> Street {
    let mut strength = vec![0u32; NH];
    for (i, &(a, b)) in deck.cards.iter().enumerate() {
        if board.contains(&a) || board.contains(&b) { continue; }
        strength[i] = eval7(&[board[0], board[1], board[2], board[3], board[4], a, b]);
    }
    let mut order: Vec<u16> = (0..NH as u16).filter(|&i| strength[i as usize] > 0).collect();
    order.sort_by_key(|&i| strength[i as usize]);
    let mut rank = vec![0u16; 52 * W];
    let (mut gi, mut last) = (0u16, 0u32);
    for &h in &order {
        if strength[h as usize] != last { gi += 1; last = strength[h as usize]; }
        let (a, b) = deck.cards[h as usize];
        rank[a as usize * W + b as usize] = gi; rank[b as usize * W + a as usize] = gi;
    }
    let mut sorted: [Vec<u16>; 3] = Default::default();
    for p in 0..3 {
        sorted[p] = hands[p].iter().cloned().filter(|&h| strength[h as usize] > 0).collect();
        sorted[p].sort_by_key(|&h| strength[h as usize]);
    }
    let mut by_card: Vec<Vec<(u16, u16)>> = vec![vec![]; 52];
    for &h in &order { let (a, b) = deck.cards[h as usize]; let k = rank[a as usize * W + b as usize]; by_card[a as usize].push((k, h)); by_card[b as usize].push((k, h)); }
    let mut info: [Vec<HandInfo>; 3] = Default::default();
    for p in 0..3 {
        let mut pos = vec![0u16; NH];
        for (i, &h) in hands[p].iter().enumerate() { pos[h as usize] = i as u16; }
        info[p] = sorted[p].iter().map(|&h| { let (a, b) = deck.cards[h as usize]; HandInfo { h, k: rank[a as usize * W + b as usize], a, b, pos: pos[h as usize] } }).collect();
    }
    Street { card, strength, rank, sorted, info, by_card }
}

thread_local! {
    /// Two zeroed card-by-card tables reused by every showdown on this thread.
    pub(crate) static TABLES: std::cell::RefCell<(Vec<f32>, Vec<f32>)> = std::cell::RefCell::new((vec![0f32; 52 * W], vec![0f32; 52 * W]));
    /// Spare reach vectors per player, valid for one game only (tagged with its id).
    static BUF: std::cell::RefCell<Vec<f32>> = std::cell::RefCell::new(Vec::new());
    static POOL: std::cell::RefCell<(u64, [Vec<Vec<f32>>; 3])> = std::cell::RefCell::new((0, Default::default()));
}
static NEXT_GAME_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// True when one more card of this suit changes what flushes are possible (two or more on board).
pub fn hot_suit(board: &[u8], suit: u8) -> bool { board.iter().filter(|&&c| c % 4 == suit).count() >= 2 }

/// Picks the cards a chance node deals. With `per_rank` = 0 every card comes (exact). Otherwise
/// every card of a flush-relevant suit comes, and for the other suits `per_rank` cards of each
/// rank stand in for the rest, spread evenly over those suits.
pub fn sample_cards(board: &[u8], per_rank: usize) -> Vec<(u8, f32)> {
    let avail: Vec<u8> = (0..52u8).filter(|c| !board.contains(c)).collect();
    if per_rank == 0 || per_rank >= 4 { return avail.iter().map(|&c| (c, 1.0)).collect(); }
    let mut out: Vec<(u8, f32)> = avail.iter().filter(|&&c| hot_suit(board, c % 4)).map(|&c| (c, 1.0)).collect();
    let cold: Vec<u8> = avail.iter().cloned().filter(|&c| !hot_suit(board, c % 4)).collect();
    let mut suit_left = [0f64; 4];
    for &c in &cold { suit_left[(c % 4) as usize] += 1.0; }
    let total = cold.len() as f64;
    let mut given = [0f64; 4];
    let mut picked = 0f64;
    for rank in (0..13u8).rev() {
        let mut here: Vec<u8> = cold.iter().cloned().filter(|c| c / 4 == rank).collect();
        if here.is_empty() { continue; }
        let k = per_rank.min(here.len());
        let w = here.len() as f32 / k as f32;
        for _ in 0..k {
            // take the suit that is furthest behind its fair share
            picked += 1.0;
            let (mut best, mut best_def) = (0usize, f64::MIN);
            for (i, c) in here.iter().enumerate() {
                let su = (c % 4) as usize;
                let def = suit_left[su] / total * picked - given[su];
                if def > best_def { best_def = def; best = i; }
            }
            let c = here.remove(best);
            given[(c % 4) as usize] += 1.0;
            out.push((c, w));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

#[inline(always)]
pub(crate) fn row(m: &[f32], a: usize) -> &[f32; W] { m[a * W..a * W + W].try_into().unwrap() }
#[inline(always)]
pub(crate) fn rowu(m: &[u16], a: usize) -> &[u16; W] { m[a * W..a * W + W].try_into().unwrap() }

/// Inputs for the per-hand sum over cards at a showdown.
struct Kern<'a> {
    s: u16,
    ca1: &'a [f32; W], ca2: &'a [f32; W], cl1: &'a [f32; W], cl2: &'a [f32; W], ct1: &'a [f32; W], ct2: &'a [f32; W],
    r1a: &'a [f32; W], r1b: &'a [f32; W], r2a: &'a [f32; W], r2b: &'a [f32; W], ka: &'a [u16; W], kb: &'a [u16; W],
}
impl Kern<'_> {
    /// The five products for card `c`: all*all, then (lower*lower, tie*lower, lower*tie, tie*tie)
    /// for a three-way showdown or (lower*all, tie*all) for a two-way one.
    #[inline(always)]
    fn term(&self, c: usize, three_way: bool) -> [f32; 5] {
        let la = if self.ka[c] < self.s { 1.0f32 } else { 0.0 }; let lb = if self.kb[c] < self.s { 1.0f32 } else { 0.0 };
        let ea = if self.ka[c] == self.s { 1.0f32 } else { 0.0 }; let eb = if self.kb[c] == self.s { 1.0f32 } else { 0.0 };
        let (p1a, p1b, p2a, p2b) = (self.r1a[c], self.r1b[c], self.r2a[c], self.r2b[c]);
        let a1 = self.ca1[c] - p1a - p1b; let a2 = self.ca2[c] - p2a - p2b;
        let l1 = self.cl1[c] - p1a * la - p1b * lb; let t1 = self.ct1[c] - p1a * ea - p1b * eb;
        if three_way {
            let l2 = self.cl2[c] - p2a * la - p2b * lb; let t2 = self.ct2[c] - p2a * ea - p2b * eb;
            [a1 * a2, l1 * l2, t1 * l2, l1 * t2, t1 * t2]
        } else { [a1 * a2, l1 * a2, t1 * a2, 0.0, 0.0] }
    }
}

impl Kern<'_> {
    /// As `term`, for when no opponent hand ties the hero hand: only all*all and lower*lower
    /// (three-way) or lower*all (two-way) can be non-zero.
    #[inline(always)]
    fn term_no_ties(&self, c: usize, three_way: bool) -> [f32; 2] {
        let la = if self.ka[c] < self.s { 1.0f32 } else { 0.0 }; let lb = if self.kb[c] < self.s { 1.0f32 } else { 0.0 };
        let (p1a, p1b, p2a, p2b) = (self.r1a[c], self.r1b[c], self.r2a[c], self.r2b[c]);
        let a1 = self.ca1[c] - p1a - p1b; let a2 = self.ca2[c] - p2a - p2b;
        let l1 = self.cl1[c] - p1a * la - p1b * lb;
        if three_way { let l2 = self.cl2[c] - p2a * la - p2b * lb; [a1 * a2, l1 * l2] } else { [a1 * a2, l1 * a2] }
    }
}
#[inline(always)]
fn kern_nt_body(k: &Kern, three_way: bool) -> [f32; 2] {
    let mut acc = [[0f32; 8]; 2];
    for base in (0..W).step_by(8) { for j in 0..8 { let t = k.term_no_ties(base + j, three_way); acc[0][j] += t[0]; acc[1][j] += t[1]; } }
    [acc[0].iter().sum(), acc[1].iter().sum()]
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn kern_nt_avx2(k: &Kern, three_way: bool) -> [f32; 2] { kern_nt_body(k, three_way) }
#[inline(always)]
fn kern_nt(k: &Kern, three_way: bool) -> [f32; 2] {
    #[cfg(target_arch = "x86_64")]
    { if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") { return unsafe { kern_nt_avx2(k, three_way) }; } }
    kern_nt_body(k, three_way)
}

#[inline(always)]
fn kern_body(k: &Kern, three_way: bool) -> [f32; 5] {
    // eight independent partial sums per output so the compiler can use vector instructions
    let mut acc = [[0f32; 8]; 5];
    for base in (0..W).step_by(8) {
        for j in 0..8 {
            let t = k.term(base + j, three_way);
            for i in 0..5 { acc[i][j] += t[i]; }
        }
    }
    let mut out = [0f32; 5];
    for i in 0..5 { out[i] = acc[i].iter().sum(); }
    out
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn kern_avx2(k: &Kern, three_way: bool) -> [f32; 5] { kern_body(k, three_way) }
#[inline(always)]
fn kern(k: &Kern, three_way: bool) -> [f32; 5] {
    #[cfg(target_arch = "x86_64")]
    { if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") { return unsafe { kern_avx2(k, three_way) }; } }
    kern_body(k, three_way)
}

#[inline(always)]
fn kern_all_body(c1: &[f32; W], c2: &[f32; W], r1a: &[f32; W], r1b: &[f32; W], r2a: &[f32; W], r2b: &[f32; W]) -> f32 {
    let mut acc = [0f32; 8];
    for base in (0..W).step_by(8) { for j in 0..8 { let c = base + j; acc[j] += (c1[c] - r1a[c] - r1b[c]) * (c2[c] - r2a[c] - r2b[c]); } }
    acc.iter().sum()
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn kern_all_avx2(c1: &[f32; W], c2: &[f32; W], r1a: &[f32; W], r1b: &[f32; W], r2a: &[f32; W], r2b: &[f32; W]) -> f32 { kern_all_body(c1, c2, r1a, r1b, r2a, r2b) }
#[inline(always)]
fn kern_all(c1: &[f32; W], c2: &[f32; W], r1a: &[f32; W], r1b: &[f32; W], r2a: &[f32; W], r2b: &[f32; W]) -> f32 {
    #[cfg(target_arch = "x86_64")]
    { if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") { return unsafe { kern_all_avx2(c1, c2, r1a, r1b, r2a, r2b) }; } }
    kern_all_body(c1, c2, r1a, r1b, r2a, r2b)
}

struct Ctx { board: Vec<u8>, dealt: [u8; 2], street: usize }

impl Game {
    /// Builds the tree. With `allocate` false no solver memory is reserved (for size estimates).
    pub fn new(mut cfg: Config, allocate: bool) -> Result<Self, String> {
        if cfg.board.len() < 3 || cfg.board.len() > 5 { return Err("the board needs 3 cards (flop), 4 (turn) or 5 (river)".into()); }
        let deck = Deck::new();
        let valid: Vec<u16> = (0..NH as u16).filter(|&i| { let (a, b) = deck.cards[i as usize]; !cfg.board.contains(&a) && !cfg.board.contains(&b) }).collect();
        let mut card_hands = vec![vec![]; 52];
        for &h in &valid { let (a, b) = deck.cards[h as usize]; card_hands[a as usize].push(h); card_hands[b as usize].push(h); }
        let mut hands: [Vec<u16>; 3] = Default::default();
        let mut hpos: [Vec<u32>; 3] = [vec![u32::MAX; NH], vec![u32::MAX; NH], vec![u32::MAX; NH]];
        let mut is_valid = vec![false; NH]; for &h in &valid { is_valid[h as usize] = true; }
        for p in 0..3 {
            for i in 0..NH {
                if !is_valid[i] { cfg.ranges[p][i] = 0.0; }
                if cfg.ranges[p][i] > 0.0 { hpos[p][i] = hands[p].len() as u32; hands[p].push(i as u16); }
            }
            if hands[p].is_empty() { return Err(format!("player {} has an empty range", p + 1)); }
        }
        let stacks = cfg.extra.stacks.unwrap_or([cfg.stack; 3]);
        if stacks.iter().any(|&x| x < 0.0) { return Err("a stack cannot be negative".into()); }
        if cfg.extra.folded.iter().filter(|&&f| !f).count() < 2 { return Err("at least two players must still be in the hand".into()); }
        let mut g = Game { deck, cfg, stacks, nodes: vec![], streets: vec![], street_of: HashMap::new(), samples: HashMap::new(), valid, card_hands, hands, hpos, allocated: allocate, br_ignores_locks: false, icm: None, cuts: Cuts::default(), stop: std::sync::atomic::AtomicBool::new(false),
            id: NEXT_GAME_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) };
        // deal structure: which turn and river cards exist in this tree
        let b0 = g.cfg.board.clone();
        match b0.len() {
            5 => { let st = make_street(&g.deck, &b0, 255, &g.hands); g.streets.push(st); g.street_of.insert((255, 255), 0); }
            4 => { g.add_rivers(&b0, 255); }
            _ => {
                let turns = sample_cards(&b0, g.cfg.turn_cards);
                for &(t, _) in &turns { let mut b = b0.clone(); b.push(t); g.add_rivers(&b, t); }
                g.samples.insert(254, turns);
            }
        }
        g.cuts = Cuts::new(&g.cfg.extra.removed, &g.cfg.extra.added)?;
        let start = if g.cfg.extra.removed.is_empty() && g.cfg.extra.added.is_empty() { NO_CUTS } else { g.cfg.extra.removed_start };
        let st = St { inv: [0.0; 3], folded: g.cfg.extra.folded, acted: [false; 3], raises: 0, last_inc: 0.0, base: 0.0, cuts_at: start, noraise: [false; 3] };
        let street = if b0.len() == 5 { 0 } else { NO_STREET };
        g.build(st, 0, &Ctx { board: b0, dealt: [255, 255], street });
        if let Some(c) = g.cfg.extra.icm.clone() { g.icm = Some(crate::icm3::Icm3::new(&g, c)?); }
        Ok(g)
    }

    fn add_rivers(&mut self, board4: &[u8], turn: u8) {
        let rivers = sample_cards(board4, self.cfg.river_cards);
        for &(r, _) in &rivers {
            let mut b = board4.to_vec(); b.push(r);
            self.street_of.insert((turn, r), self.streets.len());
            let st = make_street(&self.deck, &b, r, &self.hands);
            self.streets.push(st);
        }
        self.samples.insert(turn, rivers);
    }

    /// 3 = the tree starts on the flop, 4 = turn, 5 = river.
    pub fn start_len(&self) -> usize { self.cfg.board.len() }
    pub fn starts_on_turn(&self) -> bool { self.cfg.board.len() == 4 }
    /// How many board cards are out at a node (3, 4 or 5).
    pub fn board_len(&self, node: &Node) -> usize { self.cfg.board.len() + node.dealt.iter().filter(|&&c| c != 255).count() }

    fn push(&mut self, kind: Kind, player: usize, st: &St, cx: &Ctx) -> usize {
        let pots = match kind { Kind::FoldEnd | Kind::Showdown => self.pots(st), _ => vec![] };
        self.nodes.push(Node { kind, player, actions: vec![], children: vec![], cards: vec![], weights: vec![], remaining: 0.0, dealt: cx.dealt, street: cx.street,
            invested: st.inv, folded: st.folded, base: st.base, cuts_at: st.cuts_at, nums: vec![], pots, data: UnsafeCell::new(NodeData::default()), locked: None, full_lock: false });
        self.nodes.len() - 1
    }

    /// Splits the chips into a main pot and side pots. Each level of commitment among the players
    /// still in forms a pot contested by those who put in at least that much; folded players'
    /// chips stay in as dead money. Rake comes out of the contested pots only.
    fn pots(&self, st: &St) -> Vec<(f64, [bool; 3])> {
        let mut levels: Vec<f64> = (0..3).filter(|&q| !st.folded[q]).map(|q| st.inv[q]).collect();
        levels.sort_by(|a, b| a.partial_cmp(b).unwrap());
        levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut out: Vec<(f64, [bool; 3])> = vec![];
        let mut prev = 0.0;
        for (i, &lv) in levels.iter().enumerate() {
            let mut amount: f64 = (0..3).map(|q| st.inv[q].min(lv) - st.inv[q].min(prev)).sum();
            if i == 0 { amount += self.cfg.pot; }
            let mut mask = [false; 3];
            for q in 0..3 { mask[q] = !st.folded[q] && st.inv[q] >= lv - 1e-9; }
            out.push((amount, mask));
            prev = lv;
        }
        // anything a folded player put in above the top level goes with the top pot
        let over: f64 = (0..3).map(|q| st.inv[q] - st.inv[q].min(prev)).sum();
        if let Some(last) = out.last_mut() { last.0 += over; }
        let contested: f64 = out.iter().filter(|p| p.1.iter().filter(|&&m| m).count() >= 2).map(|p| p.0).sum();
        // when everyone else folded, the pot the winner takes is still raked on what was called
        let single = out.len() == 1 && out[0].1.iter().filter(|&&m| m).count() == 1;
        let rate = self.cfg.extra.rake_rate;
        if rate > 0.0 {
            let cap = if self.cfg.extra.rake_cap > 0.0 { self.cfg.extra.rake_cap } else { f64::MAX };
            if single {
                let w = (0..3).find(|&q| out[0].1[q]).unwrap();
                let second = (0..3).filter(|&q| q != w).map(|q| st.inv[q]).fold(0.0, f64::max);
                let called = out[0].0 - (st.inv[w] - second).max(0.0);
                out[0].0 -= (rate * called).min(cap);
            } else if contested > 0.0 {
                let keep = 1.0 - (rate * contested).min(cap) / contested;
                for p in out.iter_mut() { if p.1.iter().filter(|&&m| m).count() >= 2 { p.0 *= keep; } }
            }
        }
        out
    }

    /// Builds the node reached in state `st` with `first` the first candidate to act.
    fn build(&mut self, st: St, first: usize, cx: &Ctx) -> usize {
        let active = (0..3).filter(|&q| !st.folded[q]).count();
        if active == 1 { return self.push(Kind::FoldEnd, (0..3).find(|&q| !st.folded[q]).unwrap(), &st, cx); }
        let stacks = self.stacks;
        let maxinv = (0..3).filter(|&q| !st.folded[q]).map(|q| st.inv[q]).fold(0.0, f64::max);
        // players who still have chips behind
        let has_chips = |q: usize| !st.folded[q] && st.inv[q] < stacks[q] - 1e-9;
        let n_chips = (0..3).filter(|&q| has_chips(q)).count();
        let mut actor = None;
        for k in 0..3 {
            let q = (first + k) % 3;
            if !has_chips(q) { continue; }
            let owes = st.inv[q] < maxinv - 1e-9;
            // the only player with chips left has nothing to decide unless facing a bet
            if !owes && (st.acted[q] || n_chips < 2) { continue; }
            actor = Some(q); break;
        }
        let blen = cx.board.len();
        let p = match actor {
            Some(p) => p,
            None if blen < 5 => {
                // betting on this street is over: deal the next card
                let id = self.push(Kind::Chance, 0, &st, cx);
                let key = if blen == 3 { 254 } else { cx.dealt[0] };
                let deal = self.samples[&key].clone();
                let mut children = vec![];
                for &(c, _) in &deal {
                    let ns = St { inv: st.inv, folded: st.folded, acted: [false; 3], raises: 0, last_inc: 0.0, base: maxinv, cuts_at: st.cuts_at, noraise: [false; 3] };
                    let mut b = cx.board.clone(); b.push(c);
                    let ncx = if blen == 3 { Ctx { board: b, dealt: [c, 255], street: NO_STREET } }
                        else { Ctx { board: b, dealt: [cx.dealt[0], c], street: self.street_of[&(cx.dealt[0], c)] } };
                    children.push(self.build(ns, 0, &ncx));
                }
                let node = &mut self.nodes[id];
                node.cards = deal.iter().map(|x| x.0).collect(); node.weights = deal.iter().map(|x| x.1).collect();
                node.remaining = (52 - blen) as f64; node.children = children;
                return id;
            }
            None => return self.push(Kind::Showdown, 0, &st, cx),
        };
        let id = self.push(Kind::Decision, p, &st, cx);
        let pot_now = self.cfg.pot + st.inv.iter().sum::<f64>();
        let owed = maxinv - st.inv[p];
        // the most this player can usefully put in: their stack, or the biggest stack that could call
        let cover = (0..3).filter(|&q| q != p && !st.folded[q]).map(|q| stacks[q]).fold(0.0, f64::max);
        let top = stacks[p].min(cover);
        let mut acts: Vec<Action> = vec![];
        let (cap, sizes) = match blen { 3 => (self.cfg.flop_max_raises, self.cfg.flop_bet_sizes.clone()), 4 => (self.cfg.turn_max_raises, self.cfg.turn_bet_sizes.clone()), _ => (self.cfg.max_raises, self.cfg.bet_sizes.clone()) };
        // a player who had matched the betting before a short all-in may not raise again
        let can_raise = st.raises < cap && maxinv < top - 1e-9 && !st.noraise[p];
        let mut targets: Vec<f64> = vec![];
        if owed > 1e-9 {
            acts.push(Action::Fold); acts.push(Action::Call);
            if can_raise {
                for &f in &self.cfg.raise_sizes { targets.push(maxinv + f * (pot_now + owed)); }
                for &m in &self.cfg.extra.raise_mults { targets.push(st.base + m * (maxinv - st.base)); }
            }
        } else {
            acts.push(Action::Check);
            // an opening bet is never below the table's minimum bet (all-in for less is still allowed below)
            if can_raise { for &f in &sizes { targets.push(maxinv + (f * pot_now).max(1.0).max(self.cfg.extra.min_bet)); } }
        }
        if can_raise {
            let mut allin = false;
            for t in targets {
                // a raise is at least the last bet or full raise, and never less than the minimum bet
                let least = if owed > 1e-9 { st.last_inc.max(self.cfg.extra.min_bet) } else { 0.0 };
                let t = t.max(maxinv + least).round();
                if t >= top * 0.85 { allin = true; continue; }
                let a = if owed > 1e-9 { Action::Raise(t) } else { Action::Bet(t) };
                if !acts.contains(&a) { acts.push(a); }
            }
            if allin || (top - maxinv) <= self.cfg.allin_spr * pot_now { acts.push(Action::AllIn(top)); }
        }
        // bets and raises on the list of removed lines are left out; `full` numbers the actions before that
        let mut full: Vec<(usize, Action)> = acts.into_iter().enumerate().collect();
        // sizes added at this one decision. They keep the table's rules (minimum bet, a full raise,
        // no raise for a player a short all-in closed out) but not the usual cap on raises.
        let extra_sizes = self.cuts.added(st.cuts_at).to_vec();
        let mut any_added = false;
        if maxinv < top - 1e-9 && !st.noraise[p] {
            for (k, &chips) in extra_sizes.iter().enumerate() {
                let least = if owed > 1e-9 { st.last_inc.max(self.cfg.extra.min_bet) } else { self.cfg.extra.min_bet.max(1.0) };
                let t = (st.base + chips).max(maxinv + least).round();
                let a = if t >= top - 1e-9 { Action::AllIn(top) } else if owed > 1e-9 { Action::Raise(t) } else { Action::Bet(t) };
                if full.iter().any(|(_, b)| *b == a) { continue; }
                let amount = |x: &Action| match x { Action::Bet(v) | Action::Raise(v) => *v, Action::AllIn(_) => f64::INFINITY, _ => f64::NEG_INFINITY };
                let at = full.iter().position(|(_, b)| amount(b) > amount(&a)).unwrap_or(full.len());
                full.insert(at, (ADDED + k, a)); any_added = true;
            }
        }
        let mut acts: Vec<Action> = vec![];
        let mut nums: Vec<u8> = vec![];
        let mut children = vec![];
        for (num, a) in full.iter().map(|(n, a)| (*n, a)) {
            if matches!(a, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)) && self.cuts.is_cut(st.cuts_at, num) { continue; }
            acts.push(a.clone()); nums.push(num as u8);
            let mut s = st.clone();
            s.acted[p] = true;
            s.cuts_at = self.cuts.step(st.cuts_at, num);
            match a {
                Action::Fold => s.folded[p] = true,
                Action::Check => {}
                // a call can be for less than the bet when the caller is short
                Action::Call => s.inv[p] = maxinv.min(stacks[p]),
                Action::Bet(t) | Action::Raise(t) | Action::AllIn(t) => {
                    let by = t - maxinv;
                    // an all-in for less than a full bet or raise sets no new raise size and does not
                    // reopen the betting for those who had already matched
                    let full = !matches!(a, Action::AllIn(_)) || by >= st.last_inc.max(self.cfg.extra.min_bet).max(1.0) - 1e-9;
                    if full { s.last_inc = by; s.noraise = [false; 3]; }
                    else { for q in 0..3 { if q != p && !st.folded[q] && st.acted[q] && (st.inv[q] - maxinv).abs() < 1e-9 { s.noraise[q] = true; } } }
                    s.inv[p] = *t; s.raises += 1;
                }
            }
            children.push(self.build(s, (p + 1) % 3, cx));
        }
        let n = acts.len() * self.hands[p].len();
        let alloc = self.allocated;
        let node = &mut self.nodes[id];
        node.actions = acts; node.children = children;
        if any_added { node.nums = nums; }
        if alloc { *node.data.get_mut() = NodeData { regrets: vec![0; n], strat_sum: vec![0; n], regret_scale: 0.0, sum_scale: 0.0 }; }
        id
    }

    /// For each action at a decision, its number in the full list before any line was removed.
    pub fn full_numbers(&self, id: usize) -> Vec<usize> {
        let node = &self.nodes[id];
        if !node.nums.is_empty() { return node.nums.iter().map(|&n| n as usize).collect(); }
        let (mut out, mut num) = (Vec::with_capacity(node.actions.len()), 0usize);
        for a in &node.actions {
            // only bets and raises are ever removed, so the gaps are exactly the cut numbers
            while matches!(a, Action::Bet(_) | Action::Raise(_) | Action::AllIn(_)) && self.cuts.is_cut(node.cuts_at, num) { num += 1; }
            out.push(num); num += 1;
        }
        out
    }

    /// Fixes the strategy at a decision. Hands whose entries are all zero or negative stay free.
    pub fn set_lock(&mut self, id: usize, strat: Vec<f32>) {
        let node = &mut self.nodes[id];
        let nh = self.hands[node.player].len(); let na = node.actions.len();
        node.full_lock = (0..nh).all(|h| (0..na).any(|a| strat[a * nh + h] > 0.0));
        node.locked = Some(strat);
    }

    /// Bytes of solver memory the tree needs (whether or not it has been reserved).
    pub fn memory_bytes(&self) -> usize {
        self.nodes.iter().filter(|n| n.kind == Kind::Decision).map(|n| n.actions.len() * self.hands[n.player].len() * 4 + n.locked.as_ref().map_or(0, |l| l.len() * 4)).sum::<usize>()
            + self.nodes.len() * 160
    }

    /// Rough work per solver step: showdown evaluations times hands, in millions.
    pub fn work_units(&self) -> f64 {
        let s = self.nodes.iter().filter(|n| n.kind == Kind::Showdown).count() as f64;
        let h = (self.hands[0].len() + self.hands[1].len() + self.hands[2].len()) as f64;
        s * h / 1e6
    }

    /// A reach vector for player `p` from this thread's spare list. Entries outside the
    /// player's own hands are zero; the caller must overwrite every one of the player's hands.
    /// scratch space for one node update, reused per thread
    fn take_buf(&self, n: usize) -> Vec<f32> {
        let mut v = BUF.with(|b| std::mem::take(&mut *b.borrow_mut()));
        v.clear(); v.resize(n, 0.0);
        v
    }
    fn give_buf(&self, v: Vec<f32>) { BUF.with(|b| { if b.borrow().capacity() < v.capacity() { *b.borrow_mut() = v; } }); }
    fn take(&self, p: usize) -> Vec<f32> {
        POOL.with(|c| {
            let mut c = c.borrow_mut();
            if c.0 != self.id { c.0 = self.id; for q in 0..3 { c.1[q].clear(); } }
            c.1[p].pop()
        }).unwrap_or_else(|| vec![0f32; NH])
    }
    fn give(&self, p: usize, v: Vec<f32>) {
        POOL.with(|c| { let mut c = c.borrow_mut(); if c.0 == self.id { c.1[p].push(v); } });
    }

    /// Sum over all opponent hand pairs (h1, h2) that share no card with each other or with
    /// the hero hand, of r1[h1]*r2[h2]. Returned per hero hand (dense over `hero`'s hand list).
    /// `r1` must be the reach of player hero+1 and `r2` of player hero+2 (mod 3).
    pub fn reach_sum(&self, hero: usize, r1: &[f32], r2: &[f32]) -> Vec<f64> {
        let (o1, o2) = ((hero + 1) % 3, (hero + 2) % 3);
        TABLES.with(|t| {
            let mut t = t.borrow_mut(); let (m1, m2) = &mut *t;
            let (mut t1, mut t2, mut tq) = (0f64, 0f64, 0f64);
            let (mut c1, mut c2) = ([0f32; W], [0f32; W]);
            let mut cq = [0f64; 52];
            for &h in &self.hands[o1] {
                let h = h as usize; let x = r1[h]; if x == 0.0 { continue; }
                let (a, b) = self.deck.cards[h]; let (a, b) = (a as usize, b as usize);
                let q = x as f64 * r2[h] as f64;
                t1 += x as f64; tq += q; c1[a] += x; c1[b] += x; cq[a] += q; cq[b] += q;
                m1[a * W + b] = x; m1[b * W + a] = x;
            }
            for &h in &self.hands[o2] {
                let h = h as usize; let y = r2[h]; if y == 0.0 { continue; }
                let (a, b) = self.deck.cards[h]; let (a, b) = (a as usize, b as usize);
                t2 += y as f64; c2[a] += y; c2[b] += y;
                m2[a * W + b] = y; m2[b * W + a] = y;
            }
            let out = self.hands[hero].iter().map(|&h| {
                let h = h as usize; let (a, b) = self.deck.cards[h]; let (a, b) = (a as usize, b as usize);
                let x1 = t1 - c1[a] as f64 - c1[b] as f64 + r1[h] as f64;
                let x2 = t2 - c2[a] as f64 - c2[b] as f64 + r2[h] as f64;
                let (r1a, r1b, r2a, r2b) = (row(m1, a), row(m1, b), row(m2, a), row(m2, b));
                let mut bsum = kern_all(&c1, &c2, r1a, r1b, r2a, r2b) as f64;
                for c in [a, b] { bsum -= ((c1[c] - r1a[c] - r1b[c]) * (c2[c] - r2a[c] - r2b[c])) as f64; }
                let cc = tq - cq[a] - cq[b] + r1[h] as f64 * r2[h] as f64;
                x1 * x2 - bsum + cc
            }).collect();
            for &h in &self.hands[o1] { let (a, b) = self.deck.cards[h as usize]; let (a, b) = (a as usize, b as usize); m1[a * W + b] = 0.0; m1[b * W + a] = 0.0; }
            for &h in &self.hands[o2] { let (a, b) = self.deck.cards[h as usize]; let (a, b) = (a as usize, b as usize); m2[a * W + b] = 0.0; m2[b * W + a] = 0.0; }
            out
        })
    }

    /// Hero's counterfactual value at a showdown on final board `street`. `p1` (reach `r1`) is an
    /// opponent who is in the showdown; the other opponent (reach `r2`) is in it only if `three_way`.
    pub fn showdown(&self, street: usize, hero: usize, p1: usize, r1: &[f32], r2: &[f32], three_way: bool, pot: f64, invested: f64) -> Vec<f32> {
        let sd = &self.streets[street];
        let p2 = 3 - hero - p1;
        let (l1, l2, lh) = (&sd.info[p1][..], &sd.info[p2][..], &sd.info[hero][..]);
        let mut out = vec![0f32; self.hands[hero].len()];
        TABLES.with(|t| {
            let mut t = t.borrow_mut(); let (m1, m2) = &mut *t;
            // card-by-card reach tables and per-card sums over everything ("all")
            let mut ca = [[0f32; W]; 2];
            let (mut ta, mut caq) = ([0f64; 3], [0f64; 52]);
            for e in l1 {
                let h = e.h as usize; let x = r1[h]; if x == 0.0 { continue; }
                let (a, b) = (e.a as usize, e.b as usize);
                let q = x as f64 * r2[h] as f64;
                ta[0] += x as f64; ta[2] += q; ca[0][a] += x; ca[0][b] += x; caq[a] += q; caq[b] += q;
                m1[a * W + b] = x; m1[b * W + a] = x;
            }
            for e in l2 {
                let h = e.h as usize; let y = r2[h]; if y == 0.0 { continue; }
                let (a, b) = (e.a as usize, e.b as usize);
                ta[1] += y as f64; ca[1][a] += y; ca[1][b] += y;
                m2[a * W + b] = y; m2[b * W + a] = y;
            }
            // running sums over opponent hands strictly weaker than the hero hand ("lower") and tied with it
            let mut cl = [[0f32; W]; 2]; let (mut tl, mut clq) = ([0f64; 3], [0f64; 52]);
            // the tied tables are filled for one strength at a time and wiped again afterwards
            let mut ct = [[0f32; W]; 2]; let mut ctq = [0f64; 52];
            let (mut i1, mut i2, mut ih) = (0usize, 0usize, 0usize);
            while ih < lh.len() {
                let s = lh[ih].k;
                while i1 < l1.len() && l1[i1].k < s {
                    let e = l1[i1]; i1 += 1; let h = e.h as usize; let x = r1[h]; if x == 0.0 { continue; }
                    let (a, b) = (e.a as usize, e.b as usize);
                    let q = x as f64 * r2[h] as f64;
                    tl[0] += x as f64; tl[2] += q; cl[0][a] += x; cl[0][b] += x; clq[a] += q; clq[b] += q;
                }
                while i2 < l2.len() && l2[i2].k < s {
                    let e = l2[i2]; i2 += 1; let h = e.h as usize; let y = r2[h]; if y == 0.0 { continue; }
                    let (a, b) = (e.a as usize, e.b as usize);
                    tl[1] += y as f64; cl[1][a] += y; cl[1][b] += y;
                }
                let mut tt = [0f64; 3];
                let (mut e1, mut e2) = (i1, i2);
                while e1 < l1.len() && l1[e1].k == s {
                    let e = l1[e1]; e1 += 1; let h = e.h as usize; let x = r1[h]; if x == 0.0 { continue; }
                    let (a, b) = (e.a as usize, e.b as usize);
                    let q = x as f64 * r2[h] as f64;
                    tt[0] += x as f64; tt[2] += q; ct[0][a] += x; ct[0][b] += x; ctq[a] += q; ctq[b] += q;
                }
                while e2 < l2.len() && l2[e2].k == s {
                    let e = l2[e2]; e2 += 1; let h = e.h as usize; let y = r2[h]; if y == 0.0 { continue; }
                    let (a, b) = (e.a as usize, e.b as usize);
                    tt[1] += y as f64; ct[1][a] += y; ct[1][b] += y;
                }
                while ih < lh.len() && lh[ih].k == s {
                    let e = lh[ih]; ih += 1; let h = e.h as usize;
                    let (a, b) = (e.a as usize, e.b as usize);
                    let me = [r1[h] as f64, r2[h] as f64, r1[h] as f64 * r2[h] as f64];
                    let xa = |k: usize| ta[k] - if k < 2 { ca[k][a] as f64 + ca[k][b] as f64 } else { caq[a] + caq[b] } + me[k];
                    let xl = |k: usize| tl[k] - if k < 2 { cl[k][a] as f64 + cl[k][b] as f64 } else { clq[a] + clq[b] };
                    let xt = |k: usize| tt[k] - if k < 2 { ct[k][a] as f64 + ct[k][b] as f64 } else { ctq[a] + ctq[b] } + me[k];
                    let k = Kern { s, ca1: &ca[0], ca2: &ca[1], cl1: &cl[0], cl2: &cl[1], ct1: &ct[0], ct2: &ct[1],
                        r1a: row(m1, a), r1b: row(m1, b), r2a: row(m2, a), r2b: row(m2, b), ka: rowu(&sd.rank, a), kb: rowu(&sd.rank, b) };
                    // the sum over cards must leave out the hero's own two cards
                    // (a tie can also come from the hero's own hand sitting in an opponent's range)
                    let ties = tt[0] != 0.0 || tt[1] != 0.0 || me[0] != 0.0 || me[1] != 0.0;
                    let mut bb = [0f32; 5];
                    if ties {
                        bb = kern(&k, three_way);
                        for c in [a, b] { let t = k.term(c, three_way); for i in 0..5 { bb[i] -= t[i]; } }
                    } else {
                        let v = kern_nt(&k, three_way);
                        bb[0] = v[0]; bb[1] = v[1];
                        for c in [a, b] { let t = k.term_no_ties(c, three_way); bb[0] -= t[0]; bb[1] -= t[1]; }
                    }
                    let b = |i: usize| bb[i] as f64;
                    let g_aa = xa(0) * xa(1) - b(0) + xa(2);
                    let share = if three_way {
                        let g_ll = xl(0) * xl(1) - b(1) + xl(2);
                        let g_tl = xt(0) * xl(1) - b(2);
                        let g_lt = xl(0) * xt(1) - b(3);
                        let g_tt = xt(0) * xt(1) - b(4) + xt(2);
                        g_ll + 0.5 * (g_tl + g_lt) + g_tt / 3.0
                    } else {
                        let g_la = xl(0) * xa(1) - b(1) + xl(2);
                        let g_ta = xt(0) * xa(1) - b(2) + xt(2);
                        g_la + 0.5 * g_ta
                    };
                    out[e.pos as usize] = (pot * share - invested * g_aa) as f32;
                }
                for e in &l1[i1..e1] { let (a, b) = (e.a as usize, e.b as usize); ct[0][a] = 0.0; ct[0][b] = 0.0; ctq[a] = 0.0; ctq[b] = 0.0; }
                for e in &l2[i2..e2] { ct[1][e.a as usize] = 0.0; ct[1][e.b as usize] = 0.0; }
            }
            for e in l1 { let (a, b) = (e.a as usize, e.b as usize); m1[a * W + b] = 0.0; m1[b * W + a] = 0.0; }
            for e in l2 { let (a, b) = (e.a as usize, e.b as usize); m2[a * W + b] = 0.0; m2[b * W + a] = 0.0; }
        });
        out
    }

    fn scaled_reach(&self, hero: usize, r: [&[f32]; 3], util: f64) -> Vec<f32> {
        let (o1, o2) = ((hero + 1) % 3, (hero + 2) % 3);
        self.reach_sum(hero, r[o1], r[o2]).iter().map(|&x| (util * x) as f32).collect()
    }

    fn strategy(&self, id: usize, avg: bool) -> Vec<f32> {
        let node = &self.nodes[id]; let na = node.actions.len(); let nh = self.hands[node.player].len();
        if node.full_lock { return node.locked.clone().unwrap(); }
        let data = unsafe { &*node.data.get() };
        let src = if avg { &data.strat_sum } else { &data.regrets };
        let mut s = vec![0f32; na * nh];
        for h in 0..nh {
            let mut tot = 0f32;
            for a in 0..na { let v = src[a * nh + h].max(0) as f32; s[a * nh + h] = v; tot += v; }
            if tot > 0.0 { for a in 0..na { s[a * nh + h] /= tot; } } else { for a in 0..na { s[a * nh + h] = 1.0 / na as f32; } }
        }
        // locked hands play their fixed strategy; the rest stay as solved
        if let Some(l) = &node.locked {
            for h in 0..nh {
                let tot: f32 = (0..na).map(|a| l[a * nh + h].max(0.0)).sum();
                if tot > 0.0 { for a in 0..na { s[a * nh + h] = l[a * nh + h].max(0.0) / tot; } }
            }
        }
        s
    }
    pub fn avg_strategy(&self, id: usize) -> Vec<f32> { self.strategy(id, true) }

    /// The three reach vectors with every hand containing `card` removed.
    pub fn without_card(&self, r: [&[f32]; 3], card: u8) -> [Vec<f32>; 3] {
        let mut out = [r[0].to_vec(), r[1].to_vec(), r[2].to_vec()];
        for &h in &self.card_hands[card as usize] { for p in 0..3 { out[p][h as usize] = 0.0; } }
        out
    }

    /// Position (in hero's hand list) of hand (a, b) with the suit of card `c` swapped for another
    /// flush-irrelevant suit, so the swapped hand no longer holds `c`. Used when a sampled card
    /// stands in for its rank: a hand holding that exact card borrows the value of its twin.
    fn swapped(&self, hero: usize, a: u8, b: u8, c: u8, board: &[u8]) -> Option<usize> {
        let (rank, s) = (c / 4, c % 4);
        for s2 in 0..4u8 {
            if s2 == s || hot_suit(board, s2) { continue; }
            let sw = |x: u8| if x % 4 == s { x - s + s2 } else if x % 4 == s2 { x - s2 + s } else { x };
            let (a2, b2) = (sw(a), sw(b));
            if a2 == b2 || a2 == c || b2 == c || board.contains(&a2) || board.contains(&b2) || board.contains(&(rank * 4 + s2)) { continue; }
            let pos = self.hpos[hero][self.deck.idx[a2 as usize][b2 as usize] as usize];
            if pos != u32::MAX { return Some(pos as usize); }
        }
        None
    }

    /// Combines the per-card results at a chance node into one value per hero hand.
    /// Cards of flush-relevant suits are all dealt and count once each. For the other suits, the
    /// dealt cards of a rank stand in for every such card the hand does not block. With every
    /// card dealt this is the exact average.
    fn combine(&self, hero: usize, board: &[u8], cards: &[u8], parts: &[Vec<f32>]) -> Vec<f32> {
        let nhh = self.hands[hero].len();
        let rem = (52 - board.len()) as f64;
        // class = (rank, hot or cold suit); n = cards of the class off the board, k = dealt
        let cls = |c: u8| (c / 4) as usize * 2 + hot_suit(board, c % 4) as usize;
        let mut n = [0usize; 26]; let mut k = [0usize; 26];
        for c in 0..52u8 { if !board.contains(&c) { n[cls(c)] += 1; } }
        for &c in cards { k[cls(c)] += 1; }
        let nc = cards.len();
        let mut out = vec![0f32; nhh];
        let mut v = vec![0f64; nc]; let mut ok = vec![false; nc];
        for i in 0..nhh {
            let (a, b) = self.deck.cards[self.hands[hero][i] as usize];
            let mut usable = [0f64; 26];
            for j in 0..nc {
                let c = cards[j]; let cl = cls(c);
                ok[j] = false;
                if a == c || b == c {
                    if k[cl] == n[cl] { continue; }
                    match self.swapped(hero, a, b, c, board) { Some(pos) => { v[j] = parts[j][pos] as f64; } None => continue }
                } else { v[j] = parts[j][i] as f64; }
                ok[j] = true; usable[cl] += 1.0;
            }
            let (mut num, mut den) = (0f64, 0f64);
            for j in 0..nc {
                if !ok[j] { continue; }
                let cl = cls(cards[j]);
                let held = (cls(a) == cl) as usize + (cls(b) == cl) as usize;
                let w = n[cl].saturating_sub(held) as f64 / usable[cl];
                num += w * v[j]; den += w;
            }
            if den > 0.0 { out[i] = (num / den * (rem - 2.0) / (rem - 6.0)) as f32; }
        }
        out
    }

    /// The board at a node: starting cards plus those dealt inside the tree.
    pub fn board_at(&self, dealt: [u8; 2]) -> Vec<u8> {
        let mut b = self.cfg.board.clone();
        for &c in &dealt { if c != 255 { b.push(c); } }
        b
    }

    /// Counterfactual values for `hero` (dense over hero's hands) below node `id`.
    pub fn walk(&self, id: usize, hero: usize, r: [&[f32]; 3], mode: Mode) -> Vec<f32> {
        let node = &self.nodes[id];
        let inv = node.invested; let folded = node.folded;
        let _pot = self.cfg.pot + inv.iter().sum::<f64>();
        let nhh = self.hands[hero].len();
        let stopped = matches!(mode, Mode::Train(_)) && self.stop.load(std::sync::atomic::Ordering::Relaxed);
        if stopped { return vec![0f32; nhh]; }
        match node.kind {
            Kind::FoldEnd | Kind::Showdown if self.icm.is_some() => { return self.icm_terminal(id, hero, r); }
            Kind::FoldEnd => {
                let util = if node.player == hero { node.pots[0].0 - inv[hero] } else { -inv[hero] };
                return self.scaled_reach(hero, r, util);
            }
            Kind::Showdown => {
                if folded[hero] { return self.scaled_reach(hero, r, -inv[hero]); }
                // chips that come straight back (a pot only hero contests) reduce what is at risk
                let back: f64 = node.pots.iter().filter(|p| p.1[hero] && p.1.iter().filter(|&&m| m).count() == 1).map(|p| p.0).sum();
                let mut cost = inv[hero] - back;
                let mut val: Option<Vec<f32>> = None;
                for (amount, mask) in &node.pots {
                    let n = mask.iter().filter(|&&m| m).count();
                    if !mask[hero] || n < 2 { continue; }
                    let (o1, o2) = ((hero + 1) % 3, (hero + 2) % 3);
                    let v = if n == 3 { self.showdown(node.street, hero, o1, r[o1], r[o2], true, *amount, cost) }
                        else if mask[o1] { self.showdown(node.street, hero, o1, r[o1], r[o2], false, *amount, cost) }
                        else { self.showdown(node.street, hero, o2, r[o2], r[o1], false, *amount, cost) };
                    cost = 0.0;
                    val = Some(match val { None => v, Some(mut acc) => { for i in 0..acc.len() { acc[i] += v[i]; } acc } });
                }
                return val.unwrap_or_else(|| self.scaled_reach(hero, r, -cost));
            }
            Kind::Chance => {
                // in chips a folded player's result is settled; for prize money it still depends on how the others finish
                if folded[hero] && self.icm.is_none() { return self.scaled_reach(hero, r, -inv[hero]); }
                let parts: Vec<Vec<f32>> = (0..node.cards.len()).into_par_iter().map(|k| {
                    let card = node.cards[k];
                    let mut nr = [self.take(0), self.take(1), self.take(2)];
                    for p in 0..3 { for &h in &self.hands[p] { nr[p][h as usize] = r[p][h as usize]; } }
                    for &h in &self.card_hands[card as usize] { for p in 0..3 { nr[p][h as usize] = 0.0; } }
                    let mut v = self.walk(node.children[k], hero, [&nr[0], &nr[1], &nr[2]], mode);
                    for &h in &self.card_hands[card as usize] { let pos = self.hpos[hero][h as usize]; if pos != u32::MAX { v[pos as usize] = 0.0; } }
                    let [n0, n1, n2] = nr; self.give(0, n0); self.give(1, n1); self.give(2, n2);
                    v
                }).collect();
                return self.combine(hero, &self.board_at(node.dealt), &node.cards, &parts);
            }
            Kind::Decision => {}
        }
        let p = node.player;
        let na = node.actions.len();
        let sigma = self.strategy(id, !matches!(mode, Mode::Train(_)));
        let nhp = self.hands[p].len();
        if p != hero {
            let mut val = vec![0f32; nhh];
            for a in 0..na {
                let mut nr = self.take(p); let mut any = false;
                for (k, &h) in self.hands[p].iter().enumerate() {
                    let v = r[p][h as usize] * sigma[a * nhp + k]; nr[h as usize] = v; if v > 0.0 { any = true; }
                }
                if any {
                    let mut rr = r; rr[p] = &nr;
                    let v = self.walk(node.children[a], hero, rr, mode);
                    for i in 0..nhh { val[i] += v[i]; }
                }
                self.give(p, nr);
            }
            return val;
        }
        // hero's decision
        let mut vals: Vec<Vec<f32>> = Vec::with_capacity(na);
        for a in 0..na {
            if node.actions[a] == Action::Fold && self.icm.is_none() {
                // once hero folds, the rest of the hand cannot change hero's result
                vals.push(self.scaled_reach(hero, r, -inv[hero]));
                continue;
            }
            let mut nr = self.take(p);
            for (k, &h) in self.hands[p].iter().enumerate() { nr[h as usize] = r[p][h as usize] * sigma[a * nhp + k]; }
            let mut rr = r; rr[p] = &nr;
            vals.push(self.walk(node.children[a], hero, rr, mode));
            self.give(p, nr);
        }
        let mut val = vec![0f32; nhh];
        match mode {
            Mode::BestResponse if !node.full_lock || self.br_ignores_locks => {
                for i in 0..nhh {
                    // a locked hand cannot deviate; a free hand takes its best action
                    let fixed = !self.br_ignores_locks && node.locked.as_ref().map_or(false, |l| (0..na).any(|a| l[a * nhh + i] > 0.0));
                    if fixed { for a in 0..na { val[i] += sigma[a * nhh + i] * vals[a][i]; } }
                    else { let mut m = f32::MIN; for a in 0..na { m = m.max(vals[a][i]); } val[i] = m; }
                }
            }
            _ => { for a in 0..na { for i in 0..nhh { val[i] += sigma[a * nhh + i] * vals[a][i]; } } }
        }
        // a step abandoned part-way has holes in the values coming back up: learn nothing from them
        if let (Mode::Train(t), true) = (mode, !node.full_lock && !self.stop.load(std::sync::atomic::Ordering::Relaxed)) {
            let tf = t as f32;
            // Discounting: positive regrets by t^1.5 / (t^1.5 + 1), negative ones halved, and the
            // average strategy by (t / (t + 1))^4. The fourth power closes the gap 25-30% further
            // than the usual square at the same step count on the turn spots tried (2026-11-22).
            let (pos, neg, sd) = (tf.powf(1.5) / (tf.powf(1.5) + 1.0), 0.5f32, (tf / (tf + 1.0)).powi(4));
            // SAFETY: a node is visited by one thread at a time (river subtrees are disjoint).
            let data = unsafe { &mut *node.data.get() };
            let n = na * nhh;
            let (rs, ss) = (data.regret_scale / 32767.0, data.sum_scale / 32767.0);
            let mut fresh = self.take_buf(2 * n);
            let (mut rmax, mut smax) = (0f32, 0f32);
            for a in 0..na { for i in 0..nhh {
                let j = a * nhh + i;
                let rg = data.regrets[j] as f32 * rs; let rg = rg * if rg > 0.0 { pos } else { neg };
                let nr = rg + vals[a][i] - val[i];
                let ns = data.strat_sum[j] as f32 * ss * sd + r[p][self.hands[p][i] as usize] * sigma[j];
                fresh[j] = nr; fresh[n + j] = ns;
                rmax = rmax.max(nr.abs()); smax = smax.max(ns);
            } }
            let (re, se) = (if rmax > 0.0 { 32767.0 / rmax } else { 0.0 }, if smax > 0.0 { 32767.0 / smax } else { 0.0 });
            for j in 0..n { let v = fresh[j] * re; data.regrets[j] = (v + 0.5f32.copysign(v)) as i16; }
            for j in 0..n { data.strat_sum[j] = (fresh[n + j] * se + 0.5) as i16; }
            data.regret_scale = rmax; data.sum_scale = smax;
            self.give_buf(fresh);
        }
        val
    }

    /// One pass that returns both the value of the average strategies and the best-response value
    /// for `hero` below node `id`. The two only differ at hero's own decisions, so every showdown
    /// and fold below is worked out once instead of twice.
    pub fn walk_both(&self, id: usize, hero: usize, r: [&[f32]; 3]) -> (Vec<f32>, Vec<f32>) {
        let node = &self.nodes[id];
        match node.kind {
            Kind::FoldEnd | Kind::Showdown => { let v = self.walk(id, hero, r, Mode::Average); return (v.clone(), v); }
            Kind::Chance => {
                if node.folded[hero] && self.icm.is_none() { let v = self.scaled_reach(hero, r, -node.invested[hero]); return (v.clone(), v); }
                let parts: Vec<(Vec<f32>, Vec<f32>)> = (0..node.cards.len()).into_par_iter().map(|k| {
                    let card = node.cards[k];
                    let mut nr = [self.take(0), self.take(1), self.take(2)];
                    for p in 0..3 { for &h in &self.hands[p] { nr[p][h as usize] = r[p][h as usize]; } }
                    for &h in &self.card_hands[card as usize] { for p in 0..3 { nr[p][h as usize] = 0.0; } }
                    let (mut v, mut b) = self.walk_both(node.children[k], hero, [&nr[0], &nr[1], &nr[2]]);
                    for &h in &self.card_hands[card as usize] { let pos = self.hpos[hero][h as usize]; if pos != u32::MAX { v[pos as usize] = 0.0; b[pos as usize] = 0.0; } }
                    let [n0, n1, n2] = nr; self.give(0, n0); self.give(1, n1); self.give(2, n2);
                    (v, b)
                }).collect();
                let (pa, pb): (Vec<Vec<f32>>, Vec<Vec<f32>>) = parts.into_iter().unzip();
                let board = self.board_at(node.dealt);
                return (self.combine(hero, &board, &node.cards, &pa), self.combine(hero, &board, &node.cards, &pb));
            }
            Kind::Decision => {}
        }
        let p = node.player; let na = node.actions.len();
        let nhh = self.hands[hero].len(); let nhp = self.hands[p].len();
        let sigma = self.strategy(id, true);
        if p != hero {
            let (mut va, mut vb) = (vec![0f32; nhh], vec![0f32; nhh]);
            for a in 0..na {
                let mut nr = self.take(p); let mut any = false;
                for (k, &h) in self.hands[p].iter().enumerate() { let v = r[p][h as usize] * sigma[a * nhp + k]; nr[h as usize] = v; if v > 0.0 { any = true; } }
                if any {
                    let mut rr = r; rr[p] = &nr;
                    let (x, y) = self.walk_both(node.children[a], hero, rr);
                    for i in 0..nhh { va[i] += x[i]; vb[i] += y[i]; }
                }
                self.give(p, nr);
            }
            return (va, vb);
        }
        let mut vals: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(na);
        for a in 0..na {
            if node.actions[a] == Action::Fold && self.icm.is_none() { let v = self.scaled_reach(hero, r, -node.invested[hero]); vals.push((v.clone(), v)); continue; }
            let mut nr = self.take(p);
            for (k, &h) in self.hands[p].iter().enumerate() { nr[h as usize] = r[p][h as usize] * sigma[a * nhp + k]; }
            let mut rr = r; rr[p] = &nr;
            vals.push(self.walk_both(node.children[a], hero, rr));
            self.give(p, nr);
        }
        let (mut va, mut vb) = (vec![0f32; nhh], vec![0f32; nhh]);
        for a in 0..na { for i in 0..nhh { va[i] += sigma[a * nhh + i] * vals[a].0[i]; } }
        if !node.full_lock || self.br_ignores_locks {
            for i in 0..nhh {
                let fixed = !self.br_ignores_locks && node.locked.as_ref().map_or(false, |l| (0..na).any(|a| l[a * nhh + i] > 0.0));
                if fixed { for a in 0..na { vb[i] += sigma[a * nhh + i] * vals[a].1[i]; } }
                else { let mut m = f32::MIN; for a in 0..na { m = m.max(vals[a].1[i]); } vb[i] = m; }
            }
        } else { for a in 0..na { for i in 0..nhh { vb[i] += sigma[a * nhh + i] * vals[a].1[i]; } } }
        (va, vb)
    }

    /// Unnormalised showdown share for hero, averaged over the cards still to come.
    fn equity_raw(&self, dealt: [u8; 2], hero: usize, r: [&[f32]; 3], folded: [bool; 3]) -> Vec<f32> {
        let (o1, o2) = ((hero + 1) % 3, (hero + 2) % 3);
        let blen = self.cfg.board.len() + dealt.iter().filter(|&&c| c != 255).count();
        if blen == 5 {
            let s = self.street_of[&(dealt[0], dealt[1])];
            return if !folded[o1] && !folded[o2] { self.showdown(s, hero, o1, r[o1], r[o2], true, 1.0, 0.0) }
                else if !folded[o1] { self.showdown(s, hero, o1, r[o1], r[o2], false, 1.0, 0.0) }
                else { self.showdown(s, hero, o2, r[o2], r[o1], false, 1.0, 0.0) };
        }
        let key = if blen == 3 { 254 } else { dealt[0] };
        let deal = &self.samples[&key];
        let cards: Vec<u8> = deal.iter().map(|x| x.0).collect();
        let parts: Vec<Vec<f32>> = (0..cards.len()).into_par_iter().map(|k| {
            let card = cards[k];
            let nr = self.without_card(r, card);
            let nd = if blen == 3 { [card, 255] } else { [dealt[0], card] };
            let mut v = self.equity_raw(nd, hero, [&nr[0], &nr[1], &nr[2]], folded);
            for &h in &self.card_hands[card as usize] { let pos = self.hpos[hero][h as usize]; if pos != u32::MAX { v[pos as usize] = 0.0; } }
            v
        }).collect();
        self.combine(hero, &self.board_at(dealt), &cards, &parts)
    }

    /// Per-hand chance of winning the pot at showdown (ties count as a share) against the
    /// opponents still in the hand, given everyone's current reach. Dense over hero's hands.
    /// `dealt` says which cards have come inside the tree; later cards are averaged over.
    pub fn equity(&self, dealt: [u8; 2], hero: usize, r: [&[f32]; 3], folded: [bool; 3]) -> Vec<f32> {
        let (o1, o2) = ((hero + 1) % 3, (hero + 2) % 3);
        let z = self.reach_sum(hero, r[o1], r[o2]);
        if folded[o1] && folded[o2] { return vec![1.0; z.len()]; }
        let v = self.equity_raw(dealt, hero, r, folded);
        v.iter().zip(z.iter()).map(|(&a, &b)| if b > 0.0 { (a as f64 / b).clamp(0.0, 1.0) as f32 } else { 0.0 }).collect()
    }

    pub fn iterate(&self, t: u32) {
        let rg = &self.cfg.ranges;
        for hero in 0..3 { if !self.cfg.extra.folded[hero] { self.walk(0, hero, [&rg[0], &rg[1], &rg[2]], Mode::Train(t)); } }
    }

    /// Returns (EV, best-response EV) per player, in chips, under the average strategies.
    pub fn evaluate(&self) -> [(f64, f64); 3] {
        let rg = &self.cfg.ranges;
        let mut out = [(0.0, 0.0); 3];
        for hero in 0..3 {
            if self.cfg.extra.folded[hero] { continue; }
            let z = self.reach_sum(hero, &rg[(hero + 1) % 3], &rg[(hero + 2) % 3]);
            let (ev, br) = self.walk_both(0, hero, [&rg[0], &rg[1], &rg[2]]);
            let (mut zs, mut e, mut b) = (0f64, 0f64, 0f64);
            for (i, &h) in self.hands[hero].iter().enumerate() {
                let w = rg[hero][h as usize] as f64;
                zs += w * z[i]; e += w * ev[i] as f64; b += w * br[i] as f64;
            }
            out[hero] = (e / zs, b / zs);
        }
        out
    }
}
