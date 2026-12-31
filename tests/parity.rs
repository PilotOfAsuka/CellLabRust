use celllab::{Simulation, world::Tile};
#[test]
fn python_dev_seed_42() {
    let mut s = Simulation::new(160, 160, 1000, 64, 42);
    for line in include_str!("python.tsv").lines() {
        let cycle = line
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        while s.cycle < cycle {
            s.step()
        }
        let mut energy = 0;
        let mut pc = 0;
        let mut predators = 0;
        for &id in s.ids() {
            let c = s.cell(id);
            assert_eq!(s.world.tiles[c.pos], Tile::Bot(id));
            energy += c.energy;
            pc += c.pc;
            predators += c.predator as usize;
        }
        let sum = |v: &[u8]| v.iter().map(|&x| x as usize).sum::<usize>();
        assert_eq!(
            format!(
                "{cycle} {} {} {energy} {pc} {} {} {predators}",
                s.population(),
                s.food(),
                sum(&s.env.signal),
                sum(&s.env.humidity)
            ),
            line
        )
    }
}
#[test]
fn ordered_state_at_1000() {
    let mut s = Simulation::new(160, 160, 1000, 64, 42);
    for _ in 0..1000 {
        s.step()
    }
    let mut digest = 14695981039346656037u64;
    let mut feed = |v: u64| digest = (digest ^ v).wrapping_mul(1099511628211);
    for &id in s.ids() {
        let c = s.cell(id);
        for x in [
            c.pos as u64,
            c.pc as u64,
            c.energy as u64,
            c.age,
            c.births as u64,
            c.predator as u64,
        ] {
            feed(x)
        }
        for &x in c.color.iter().chain(s.genome(id)) {
            feed(x as u64)
        }
    }
    for (p, t) in s.world.tiles.iter().enumerate() {
        if let &Tile::Food(g, v, _) = t {
            feed(p as u64);
            for x in [g, 67, v.max(54), v.max(34)] {
                feed(x as u64)
            }
        }
    }
    for &x in s
        .env
        .humidity
        .iter()
        .chain(&s.env.signal)
        .chain(&s.world.neighbors)
    {
        feed(x as u64)
    }
    assert_eq!(digest, 6016216289791535681);
}
