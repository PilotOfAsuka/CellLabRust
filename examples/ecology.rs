use celllab::Simulation;
fn main() {
    println!("seed,cycle,living,families,photo,hunter,scavenger,parasite,symbiont,omni");
    for seed in [42, 73, 101] {
        let mut s = Simulation::new(160, 160, 1000, 64, seed).with_ecology();
        for cycle in [0, 1000, 5000, 10000, 20000] {
            while s.cycle < cycle {
                s.step()
            }
            let [p, h, c, a, b, o] = s.diets();
            println!(
                "{seed},{cycle},{},{},{p},{h},{c},{a},{b},{o}",
                s.population(),
                s.living_families()
            )
        }
    }
}
