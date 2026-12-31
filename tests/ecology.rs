use celllab::{Simulation, ecology::Diet};

#[test]
fn diet_matches_live_genome_after_reproduction_and_slot_reuse() {
    let mut s = Simulation::new(160, 160, 1000, 64, 42).with_ecology();
    for _ in 0..1500 {
        s.step();
        for &id in s.ids() {
            let diet = Diet::decode(s.genome(id)[63]);
            assert_eq!(s.cell(id).diet, diet);
            assert_eq!(s.cell(id).predator, diet == Diet::Hunter);
        }
    }
    assert!(s.population() > 0);
}
#[test]
fn moving_fronts_change_real_conditions() {
    let mut s = Simulation::new(93, 49, 0, 8, 42).with_ecology();
    let first = s.env.front(0);
    assert_ne!(first, s.env.front(12));
    let map = |s: &Simulation| {
        (0..93)
            .map(|p| (s.env.moisture(p), s.env.light(p, 0, 0.65), s.local_temp(p)))
            .collect::<Vec<_>>()
    };
    let before = map(&s);
    for _ in 0..770 {
        s.step()
    }
    let after = map(&s);
    assert_ne!(s.env.front(0), first);
    assert!(
        before
            .iter()
            .zip(&after)
            .any(|(a, b)| a.0 != b.0 && a.1 != b.1 && a.2 != b.2)
    );
    s.auto_temp = false;
    s.temp = -7;
    s.step();
    assert!((0..93).all(|p| s.local_temp(p) == -7));
    let classic = Simulation::new(93, 49, 0, 8, 42);
    assert_eq!(classic.env.front(12), 0);
}
