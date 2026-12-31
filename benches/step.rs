use celllab::Simulation;
use std::time::Instant;
fn main() {
    for (w, n, steps) in [(160, 1000, 1000), (800, 50000, 500), (1024, 250000, 100)] {
        let mut s = Simulation::new(w, w, n, 64, 42);
        let start = Instant::now();
        let mut visits = 0u64;
        for _ in 0..steps {
            visits += s.population() as u64;
            s.step()
        }
        let t = start.elapsed().as_secs_f64();
        println!(
            "{w}x{w} initial={n} steps={steps} final={} {:.2} ms, {:.2} M queued bots/s",
            s.population(),
            t * 1000.,
            visits as f64 / t / 1e6
        );
    }
}
