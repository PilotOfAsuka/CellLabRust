// Read-only census. A genotype is an exact genome, independent of cell type.
use celllab::Simulation;
use std::collections::HashMap;

fn main() {
    println!("seed,cycle,living,predators,genotypes,largest_genotype");
    for seed in [42, 73, 101] {
        let mut world = Simulation::new(160, 160, 1000, 64, seed);
        for cycle in [0, 100, 1000, 5000, 10000, 20000] {
            while world.cycle < cycle {
                world.step();
            }
            let mut counts = HashMap::new();
            let mut predators = 0;
            for &id in world.ids() {
                *counts.entry(world.genome(id)).or_insert(0usize) += 1;
                predators += usize::from(world.cell(id).predator);
            }
            let largest = counts.values().max().copied().unwrap_or(0);
            println!(
                "{seed},{cycle},{},{predators},{},{largest}",
                world.population(),
                counts.len()
            );
        }
    }
}
