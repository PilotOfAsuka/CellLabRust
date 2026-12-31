// Render real population snapshots without opening a window.
use celllab::Simulation;
use std::fmt::Write;
fn main() {
    println!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 828" width="1080" height="828" font-family="monospace" font-size="17" fill="#c6e1e1">
<rect width="1080" height="828" fill="#09151c"/>
<text x="24" y="36" font-size="22" fill="#87f9be">CELL LAB / 160 × 160</text>
<text x="640" y="36" fill="#73f6ae">● Фотосинтез</text><text x="870" y="36" fill="#ff5887">● Хищники</text>"##
    );
    for (row, seed) in [42, 101].into_iter().enumerate() {
        let mut s = Simulation::new(160, 160, 1000, 64, seed);
        for (col, t) in [100, 1000, 10000].into_iter().enumerate() {
            while s.cycle < t {
                s.step()
            }
            let mut paths = [String::new(), String::new()];
            for &id in s.ids() {
                let c = s.cell(id);
                write!(
                    paths[c.predator as usize],
                    "M{} {}h1v1h-1z",
                    c.pos % 160,
                    c.pos / 160
                )
                .unwrap()
            }
            let x = 24 + col * 356;
            let y = 88 + row * 386;
            println!(
                r##"<g transform="translate({x} {y})"><text y="-12">seed {seed}   /   цикл {t}</text><g transform="scale(2)" shape-rendering="crispEdges"><rect width="160" height="160" fill="#142e37"/><path fill="#73f6ae" d="{}"/><path fill="#ff5887" d="{}"/></g><text y="345" fill="#9ab8c4">Живых клеток  {}</text></g>"##,
                paths[0],
                paths[1],
                s.population()
            );
        }
    }
    println!("</svg>");
}
