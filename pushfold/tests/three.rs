use pushfold::three::*;
fn spot(stacks: [f64; 3], payouts: Vec<f64>) -> Spot3 { Spot3 { stacks, small_blind: 0.5, ante: 0.0, bb_ante: 0.0, payouts, others: vec![], bounties: vec![], bounty_paid_pct: None, bounty_added_pct: None, iterations: 300 } }
#[test]
fn chips_and_prizes() {
    let t = std::time::Instant::now();
    let c = pushfold::three::solve(&spot([10.0, 10.0, 10.0], vec![])).unwrap();
    println!("chips 10/10/10: {:?} value {:?} gain {:?} in {:?}", c.decisions.iter().map(|d| (d.id.clone(), d.pct)).collect::<Vec<_>>(), c.value, c.max_gain, t.elapsed());
    assert!((c.value.iter().sum::<f64>()).abs() < 1e-3, "chips are zero-sum");
    assert!(c.max_gain.iter().all(|&g| g < 0.02), "close to equilibrium: {:?}", c.max_gain);
    let p = pushfold::three::solve(&spot([10.0, 10.0, 10.0], vec![50.0, 30.0, 20.0])).unwrap();
    println!("prizes 10/10/10: {:?} value {:?} gain {:?}", p.decisions.iter().map(|d| (d.id.clone(), d.pct)).collect::<Vec<_>>(), p.value, p.max_gain);
    assert!((p.value.iter().sum::<f64>() - 100.0).abs() < 1e-2);
    // playing for prizes makes calling tighter than playing for chips
    assert!(p.decisions[3].pct < c.decisions[3].pct && p.decisions[1].pct < c.decisions[1].pct);
    let b = pushfold::three::solve(&Spot3 { others: vec![2.0], ..spot([12.0, 8.0, 15.0], vec![50.0, 30.0, 20.0]) }).unwrap();
    println!("bubble with a 2bb stack waiting: {:?} value {:?}", b.decisions.iter().map(|d| (d.id.clone(), d.pct)).collect::<Vec<_>>(), b.value);
}

#[test]
fn bounties() {
    let base = spot([10.0, 10.0, 20.0], vec![50.0, 30.0, 20.0]);
    let plain = solve(&base).unwrap();
    // bounties of nothing change nothing
    let zero = solve(&Spot3 { bounties: vec![0.0, 0.0, 0.0], ..base.clone() }).unwrap();
    for d in 0..6 { assert_eq!(plain.decisions[d].freq, zero.decisions[d].freq); }
    assert_eq!(plain.value, zero.value);
    // a bounty on the button: the big blind, who covers, calls the button's all-in wider, and the button jams tighter
    let b = solve(&Spot3 { bounties: vec![10.0, 0.0, 0.0], ..base.clone() }).unwrap();
    println!("plain {:?}", plain.decisions.iter().map(|d| (d.id.clone(), d.pct)).collect::<Vec<_>>());
    println!("button bounty 10 {:?} value {:?}", b.decisions.iter().map(|d| (d.id.clone(), d.pct)).collect::<Vec<_>>(), b.value);
    assert!(b.decisions[3].pct > plain.decisions[3].pct + 0.03, "the big blind calls the button wider for its bounty");
    assert!(b.decisions[0].pct < plain.decisions[0].pct, "the button jams less when it is hunted");
    assert!(b.max_gain.iter().all(|&g| g < 0.05), "close to equilibrium: {:?}", b.max_gain);
    // the prizes still add to 100; what is above that is bounty money actually won
    let extra = b.value.iter().sum::<f64>() - 100.0;
    assert!(extra > 0.0 && extra < 10.0, "bounty money paid on average: {extra}");
    // a progressive bounty counted at half is the same as a plain bounty of half
    let half = solve(&Spot3 { bounties: vec![20.0, 0.0, 0.0], bounty_paid_pct: Some(50.0), ..base.clone() }).unwrap();
    assert_eq!(half.value, b.value);
    // the big blind has the biggest stack: a bounty on it is never paid and changes nothing
    let safe = solve(&Spot3 { bounties: vec![0.0, 0.0, 25.0], ..base.clone() }).unwrap();
    assert_eq!(safe.value, plain.value);
    // bounties without prizes are refused
    assert!(solve(&Spot3 { payouts: vec![], bounties: vec![1.0, 1.0, 1.0], ..base }).is_err());
}
