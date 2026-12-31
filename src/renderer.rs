use super::Config;
use celllab::{Simulation, environment::daylight, world::Tile};
use macroquad::prelude::*;
pub fn run(c: Config, ambient: bool) {
    macroquad::Window::from_config(
        Conf {
            window_title: "CellLab".into(),
            window_width: 1180,
            window_height: 800,
            ..Default::default()
        },
        view(c, ambient),
    )
}
fn mix(a: [u8; 3], b: [u8; 3], k: f64) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f64 * (1. - k) + b[i] as f64 * k) as u8)
}
fn pixel(s: &Simulation, p: usize, day: f64) -> Color {
    let h = s.env.humidity[p] as f64;
    let sig = s.env.signal[p] as f64;
    let object = s.world.tiles[p] != Tile::Empty;
    let mut a = match s.world.tiles[p] {
        Tile::Bot(id) => s.cell(id).color,
        Tile::Food(_, g, _) => [67, g.max(54), g.max(34)],
        Tile::Empty => [18, 33, 37],
    };
    let cloud = if object {
        if h > 14. { (h / 260.).min(0.28) } else { 0. }
    } else if h > 8. {
        (h / 160.).min(0.55)
    } else {
        0.
    };
    a = mix(a, [2, 113, 161], cloud);
    if object && sig > 16. {
        a = mix(a, [245, 190, 64], (sig / 220.).min(0.30))
    }
    let light = 0.45 + s.env.light(p, p / s.world.w, day) as f64 / 150.;
    a = a.map(|v| (v as f64 * light) as u8);
    if !object {
        a = mix(a, [245, 190, 64], (sig / 160.).min(0.45))
    }
    Color::from_rgba(a[0], a[1], a[2], 255)
}
async fn view(mut c: Config, mut ambient: bool) {
    let mut families = true;
    let mut selected = None;
    let mut focus = vec2(0.5, 0.3);
    let mut timer = 0f32;
    let mut ticks = 0f32;
    let mut history = std::collections::VecDeque::new();
    if ambient {
        set_fullscreen(true);
        show_mouse(false)
    }

    let mut s = c.create();
    let mut pending = c;
    let mut paused = false;
    let mut speed = 1;
    let mut zoom = 1f32;
    let mut pan = Vec2::ZERO;
    let mut previous = Vec2::ZERO;
    let accent = Color::from_hex(0x81ebbc);
    loop {
        let esc = is_key_pressed(KeyCode::Escape);
        if esc && !ambient {
            break;
        }
        if is_key_pressed(KeyCode::A) || esc {
            ambient = !ambient;
            set_fullscreen(ambient);
            show_mouse(!ambient);
        }
        if is_key_pressed(KeyCode::C) {
            families = !families
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            selected = None
        }
        let dt = get_frame_time().min(0.1);

        if is_key_pressed(KeyCode::Space) {
            paused = !paused
        }
        if is_key_pressed(KeyCode::T) {
            s.auto_temp = !s.auto_temp
        }
        if is_key_pressed(KeyCode::Up) {
            speed = (speed * 2).min(256)
        }
        if is_key_pressed(KeyCode::Down) {
            speed = (speed / 2).max(1)
        }
        for (key, dir) in [(KeyCode::Left, -1), (KeyCode::Right, 1)] {
            if is_key_pressed(key) {
                s.temp = (s.temp + dir).clamp(-15, 15);
                s.auto_temp = false
            }
        }
        for (key, delta) in [(KeyCode::Key1, -1), (KeyCode::Key2, 1)] {
            if is_key_pressed(key) {
                let size = (800 / pending.width)
                    .saturating_add_signed(delta)
                    .clamp(1, 20);
                pending.width = 800 / size;
                pending.height = pending.width;
            }
        }
        for (key, delta) in [(KeyCode::Key3, -8), (KeyCode::Key4, 8)] {
            if is_key_pressed(key) {
                pending.genes = pending.genes.saturating_add_signed(delta).clamp(8, 256)
            }
        }
        for (key, delta) in [(KeyCode::Key5, -100), (KeyCode::Key6, 100)] {
            if is_key_pressed(key) {
                pending.cells = pending.cells.saturating_add_signed(delta).max(1)
            }
        }
        if is_key_pressed(KeyCode::R) {
            c = pending;
            zoom = 1.;
            pan = Vec2::ZERO;
            c.temperature = (!s.auto_temp).then_some(s.temp);
            s = c.create();
            selected = None;
            history.clear();
            ticks = 0.;
            timer = 0.;
            focus = vec2(0.5, 0.3);
        }
        if is_key_pressed(KeyCode::Home) {
            zoom = 1.;
            pan = Vec2::ZERO
        }
        let mouse: Vec2 = mouse_position().into();
        if !ambient && is_mouse_button_down(MouseButton::Left) {
            pan += mouse - previous
        }
        previous = mouse;
        let area = vec2(
            (screen_width() - if ambient { 0. } else { 320. }).max(1.),
            screen_height(),
        );
        let z = (zoom * 1.2f32.powf(mouse_wheel().1.clamp(-1., 1.))).clamp(1., 100.);
        pan += (mouse - area * 0.5 - pan) * (1. - z / zoom);
        zoom = z;
        let start = get_time();
        let steps = if paused {
            usize::from(is_key_pressed(KeyCode::N))
        } else {
            ticks += dt * 60. * speed as f32;
            let count = (ticks as usize).min(256);
            ticks = ticks.fract();
            count
        };
        for _ in 0..steps {
            s.step();
            if s.cycle.is_multiple_of(30) {
                if history.len() == 128 {
                    history.pop_front();
                }
                history.push_back(s.population() as f32);
            }
        }
        let ms = (get_time() - start) * 1000.;
        clear_background(Color::from_hex(0x091417));
        let dims = vec2(c.width as f32, c.height as f32);
        let (scale, base) = if ambient {
            if !paused {
                timer += dt
            }
            let mut center = Vec2::ZERO;
            let mut n = 0;
            for &id in s.ids() {
                if selected.is_some_and(|f| s.lineage(id).founder != f) {
                    continue;
                }
                let p = s.cell(id).pos;
                center += vec2((p % c.width) as f32 + 0.5, (p / c.width) as f32 + 0.5);
                n += 1;
            }
            if n > 0 && !paused {
                let target = center / n as f32 / dims
                    + vec2((timer * 0.12).sin() * 0.16, (timer * 0.17).sin() * 0.06);
                focus += (target - focus) * (1. - (-dt * 0.55).exp());
            }
            let scale =
                (area.x / dims.x).max(area.y / dims.y) * (1.23 + 0.19 * (timer * 0.11).sin());
            let base = (area * 0.5 - focus * dims * scale)
                .max(area - dims * scale)
                .min(Vec2::ZERO);
            (scale, base)
        } else {
            let scale = (area.x / dims.x).min(area.y / dims.y) * zoom;
            (scale, (area - dims * scale) * 0.5 + pan)
        };
        if !ambient && mouse.x < area.x && is_mouse_button_pressed(MouseButton::Left) {
            let q = (mouse - base) / scale;
            if q.min_element() >= 0. && q.x < dims.x && q.y < dims.y {
                selected = match s.world.tiles[q.y as usize * c.width + q.x as usize] {
                    Tile::Bot(id) => Some(s.lineage(id).founder),
                    _ => None,
                }
            }
        }
        let from = (-base / scale).floor().max(Vec2::ZERO);
        let to = ((area - base) / scale).ceil().min(dims);
        let day = daylight(s.cycle);
        for y in from.y as usize..to.y.max(0.) as usize {
            for x in from.x as usize..to.x.max(0.) as usize {
                let v = base + vec2(x as f32, y as f32) * scale;
                let p = y * c.width + x;
                let mut color = pixel(&s, p, day);
                if let Tile::Bot(id) = s.world.tiles[p] {
                    let line = s.lineage(id);
                    if families {
                        let [r, g, b] = line.rgb();
                        color = Color::from_rgba(r, g, b, 255);
                    }
                    if selected.is_some_and(|f| line.founder != f) {
                        color = Color::new(color.r * 0.24, color.g * 0.24, color.b * 0.24, 1.);
                    }
                    if ambient {
                        draw_rectangle(
                            v.x,
                            v.y,
                            scale.ceil(),
                            scale.ceil(),
                            Color::from_hex(0x091417),
                        );
                        continue;
                    }
                }
                draw_rectangle(v.x, v.y, scale.ceil(), scale.ceil(), color);
                if families
                    && scale >= 4.
                    && matches!(s.world.tiles[p],Tile::Bot(id) if s.cell(id).predator)
                {
                    draw_circle(v.x + scale * 0.5, v.y + scale * 0.5, scale * 0.23, BLACK);
                }
            }
        }
        if ambient {
            for &id in s.ids() {
                let c = s.cell(id);
                let v = base
                    + (vec2((c.pos % s.world.w) as f32, (c.pos / s.world.w) as f32) + 0.5) * scale;
                if v.x < -scale || v.y < -scale || v.x > area.x + scale || v.y > area.y + scale {
                    continue;
                }
                let l = s.lineage(id);
                let [r, g, b] = if families { l.rgb() } else { c.color };
                let mut col = Color::from_rgba(r, g, b, 255);
                let intensity = if selected.is_some_and(|f| l.founder != f) {
                    0.16
                } else {
                    0.8 + day as f32 * 0.2
                };
                col.r *= intensity;
                col.g *= intensity;
                col.b *= intensity;
                if scale >= 4. {
                    for (radius, alpha) in [(1.35, 0.055), (0.78, 0.13), (0.45, 1.)] {
                        draw_circle(v.x, v.y, scale * radius, Color { a: alpha, ..col });
                    }
                    if c.predator {
                        draw_circle(v.x, v.y, scale * 0.23, BLACK)
                    }
                } else {
                    draw_rectangle(v.x - scale * 0.5, v.y - scale * 0.5, scale, scale, col)
                }
            }
            next_frame().await;
            continue;
        }
        let x = area.x + 24.;
        draw_rectangle(area.x, 0., 320., area.y, Color::from_hex(0x102226));
        let unit = (area.y / 800.).min(1.);
        let mut y = 45. * unit;
        let mut row = |text: &str, size: f32, col: Color| {
            draw_text(text, x, y, size * unit, col);
            y += (size + 6.) * unit;
        };
        row("CELL LAB   /   02", 30., accent);
        row(
            &format!(
                "{}    {}x    {} fps",
                if paused { "PAUSED" } else { "LIVE" },
                speed,
                get_fps()
            ),
            20.,
            WHITE,
        );
        row(&format!("Cycle {}   {:.2} ms", s.cycle, ms), 20., WHITE);
        row(
            &format!("Living {}   Food {}", s.population(), s.food()),
            20.,
            WHITE,
        );
        row(
            &format!(
                "Temp {:+} {}   Seed {}",
                s.temp,
                if s.auto_temp { "auto" } else { "fixed" },
                c.seed
            ),
            20.,
            WHITE,
        );
        row(
            &format!("Families {} / {}", s.living_families(), s.families().len()),
            22.,
            accent,
        );
        let leader = selected.or_else(|| {
            s.families()
                .iter()
                .enumerate()
                .filter(|(_, f)| f.living > 0)
                .max_by_key(|(_, f)| f.living)
                .map(|(i, _)| i as u32)
        });
        if let Some(id) = leader {
            let f = s.families()[id as usize];
            let [r, g, b] = celllab::lineage::Lineage {
                founder: id,
                ..Default::default()
            }
            .rgb();
            row(
                &format!(
                    "{} #{}    {} alive",
                    if selected.is_some() {
                        "Focus"
                    } else {
                        "Leader"
                    },
                    id,
                    f.living
                ),
                20.,
                Color::from_rgba(r, g, b, 255),
            );
            row(
                &format!(
                    "Peak {}   {}",
                    f.peak,
                    f.extinct_at
                        .map_or(String::new(), |t| format!("lost at {t}"))
                ),
                18.,
                WHITE,
            );
        }
        row(
            if families {
                "C   Lineage colors"
            } else {
                "C   Classic colors"
            },
            20.,
            accent,
        );
        for label in [
            "A   Ambient / return",
            "Click   Focus family",
            "Right click   Clear",
            "Space   Pause    N   Step",
            "Up/down   Speed",
            "T   Weather   L/R   Temp",
            "Wheel / drag   Camera",
            "Home   Reset camera",
            "R   Apply & restart",
            "Esc   Return / quit",
        ] {
            row(label, 18., WHITE)
        }
        row(
            &format!("1/2  Grid {} x {}", pending.width, pending.height),
            18.,
            accent,
        );
        row(&format!("3/4  Genes {}", pending.genes), 18., accent);
        row(
            &format!(
                "5/6  Cells {}",
                pending.cells.min(pending.width * pending.height)
            ),
            18.,
            accent,
        );
        row("POPULATION   /   30 ticks", 17., WHITE);
        let max = history.iter().copied().fold(1f32, f32::max);
        for i in 1..history.len() {
            let point =
                |j: usize| vec2(x + j as f32 * 2.1, y + unit * 70. * (1. - history[j] / max));
            let (a, b) = (point(i - 1), point(i));
            draw_line(a.x, a.y, b.x, b.y, 2., accent);
        }
        next_frame().await
    }
}
