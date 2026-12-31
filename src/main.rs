use celllab::Simulation;
#[cfg(feature = "gui")]
mod renderer;
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Classic,
    Social,
    Eco,
}

#[derive(Clone, Copy)]
struct Config {
    mode: Mode,
    width: usize,
    height: usize,
    cells: usize,
    genes: usize,
    seed: u32,
    steps: u64,
    temperature: Option<i32>,
}
impl Config {
    fn create(self) -> Simulation {
        let mut s = Simulation::new(self.width, self.height, self.cells, self.genes, self.seed);
        if self.mode == Mode::Eco {
            s = s.with_ecology()
        } else if self.mode == Mode::Social {
            s = s.with_social()
        }
        if let Some(t) = self.temperature {
            s.auto_temp = false;
            s.temp = t
        }
        s
    }
}
fn main() {
    let mut c = Config {
        mode: Mode::Eco,
        width: 160,
        height: 160,
        cells: 1000,
        genes: 64,
        seed: 42,
        steps: 1000,
        temperature: None,
    };
    let mut gui = false;
    let mut ambient = false;
    let mut args = std::env::args().skip(1);
    let usage = "celllab [--gui | --ambient] [--classic | --social | --eco] [--width N] [--height N] [--cells N] [--genes N >= 8] [--seed U32] [--steps N] [--temp -15..15]";
    let fail = || -> ! {
        eprintln!("Invalid argument. {usage}");
        std::process::exit(2)
    };
    while let Some(k) = args.next() {
        macro_rules! value {
            () => {
                args.next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| fail())
            };
        }
        match k.as_str() {
            "--classic" => c.mode = Mode::Classic,
            "--social" => c.mode = Mode::Social,
            "--eco" => c.mode = Mode::Eco,
            "--gui" => gui = true,
            "--ambient" => ambient = true,
            "--width" => c.width = value!(),
            "--height" => c.height = value!(),
            "--cells" => c.cells = value!(),
            "--genes" => c.genes = value!(),
            "--seed" => c.seed = value!(),
            "--temp" => c.temperature = Some(value!()),
            "--steps" => c.steps = value!(),
            "--help" | "-h" => {
                println!("{usage}");
                return;
            }
            _ => fail(),
        }
    }
    if !c
        .width
        .checked_mul(c.height)
        .is_some_and(|n| (1..=u32::MAX as usize).contains(&n))
        || !(8..=u32::MAX as usize).contains(&c.genes)
        || c.temperature.is_some_and(|t| !(-15..=15).contains(&t))
    {
        fail()
    }
    if gui || ambient {
        #[cfg(feature = "gui")]
        {
            renderer::run(c, ambient);
            return;
        }
        #[cfg(not(feature = "gui"))]
        {
            eprintln!("Run cargo run --release --features gui -- --gui");
            std::process::exit(2)
        }
    }
    let mut s = c.create();
    let time = std::time::Instant::now();
    for _ in 0..c.steps {
        s.step()
    }
    let elapsed = time.elapsed().as_secs_f64();
    println!(
        "steps={} cells={} predators={} food={} families={} seconds={elapsed:.6} steps/s={:.0}",
        s.cycle,
        s.population(),
        s.ids().iter().filter(|&&id| s.cell(id).predator).count(),
        s.food(),
        s.living_families(),
        c.steps as f64 / elapsed
    );
    if c.mode == Mode::Eco {
        let counts = s.diets();
        for diet in celllab::ecology::Diet::ALL {
            print!("{}={} ", diet.name(), counts[diet as usize])
        }
        println!()
    }
    if let Some(net) = s.social() {
        println!("Social {:?}", net.events)
    }
}
