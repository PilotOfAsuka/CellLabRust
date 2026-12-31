use celllab::Simulation;
#[test]
fn census_survives_hunting_and_slot_reuse() {
    let mut s = Simulation::new(160, 160, 1000, 64, 42);
    let mut counts = vec![0u32; 1000];
    let mut lost = vec![None; 1000];
    let mut drift = false;
    for _ in 0..1500 {
        s.step();
        counts.fill(0);
        for &id in s.ids() {
            let l = s.lineage(id);
            counts[l.founder as usize] += 1;
            assert!(l.generation <= s.cycle);
            drift |= l.drift != 0;
        }
        assert_eq!(
            s.living_families(),
            counts.iter().filter(|&&n| n > 0).count()
        );
        for (i, f) in s.families().iter().enumerate() {
            if counts[i] == 0 {
                lost[i].get_or_insert(s.cycle);
            }
            assert_eq!(lost[i], f.extinct_at);
            assert_eq!(counts[i], f.living);
            assert!(f.peak >= f.living);
            if lost[i].is_some() {
                assert_eq!(f.living, 0)
            }
        }
    }
    assert!(drift);
    assert!(s.ids().iter().any(|&id| s.lineage(id).generation > 1));
}
#[test]
fn no_founders() {
    let mut s = Simulation::new(5, 5, 0, 8, 0);
    s.step();
    assert_eq!(s.living_families(), 0);
    assert!(s.families().is_empty());
}
