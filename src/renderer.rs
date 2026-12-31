use super::Config;
use celllab::{Simulation, environment::daylight, world::Tile};
use macroquad::prelude::*;
pub fn run(c: Config) {
    macroquad::Window::from_config(
        Conf {
            window_title: "CellLab".into(),
            window_width: 1180,
            window_height: 800,
            ..Default::default()
        },
        view(c),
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
async fn view(mut c: Config) {
    let mut s = c.create();
    let mut pending = c;
    let mut paused = false;
    let mut speed = 1;
    let mut zoom = 1f32;
    let mut pan = Vec2::ZERO;
    let mut previous = Vec2::ZERO;
    let accent = Color::from_hex(0x81ebbc);
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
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
            s = c.create()
        }
        if is_key_pressed(KeyCode::Home) {
            zoom = 1.;
            pan = Vec2::ZERO
        }
        let mouse: Vec2 = mouse_position().into();
        if is_mouse_button_down(MouseButton::Left) {
            pan += mouse - previous
        }
        previous = mouse;
        let area = vec2((screen_width() - 320.).max(1.), screen_height());
        let z = (zoom * 1.2f32.powf(mouse_wheel().1.clamp(-1., 1.))).clamp(1., 100.);
        pan += (mouse - area * 0.5 - pan) * (1. - z / zoom);
        zoom = z;
        let start = get_time();
        if !paused || is_key_pressed(KeyCode::N) {
            for _ in 0..if paused { 1 } else { speed } {
                s.step()
            }
        }
        let ms = (get_time() - start) * 1000.;
        clear_background(Color::from_hex(0x091417));
        let dims = vec2(c.width as f32, c.height as f32);
        let scale = (area.x / dims.x).min(area.y / dims.y) * zoom;
        let base = (area - dims * scale) * 0.5 + pan;
        let from = (-base / scale).floor().max(Vec2::ZERO);
        let to = ((area - base) / scale).ceil().min(dims);
        let day = daylight(s.cycle);
        for y in from.y as usize..to.y.max(0.) as usize {
            for x in from.x as usize..to.x.max(0.) as usize {
                let v = base + vec2(x as f32, y as f32) * scale;
                draw_rectangle(
                    v.x,
                    v.y,
                    scale.ceil(),
                    scale.ceil(),
                    pixel(&s, y * c.width + x, day),
                )
            }
        }
        let x = area.x + 24.;
        draw_rectangle(area.x, 0., 320., area.y, Color::from_hex(0x102226));
        draw_text("CELL LAB", x, 52., 34., accent);
        let mut y = 96.;
        for line in [
            format!("{}   {}x", if paused { "PAUSED" } else { "RUNNING" }, speed),
            format!("Cycle       {}", s.cycle),
            format!("Living      {}", s.population()),
            format!("Food        {}", s.food()),
            format!(
                "Temp        {:+}  {}",
                s.temp,
                if s.auto_temp { "auto" } else { "fixed" }
            ),
            format!("Batch       {ms:.2} ms"),
            format!("Frame rate  {}", get_fps()),
            format!("Grid        {} x {}", c.width, c.height),
            format!("Genes       {}", c.genes),
            format!("Seed        {}", c.seed),
        ] {
            draw_text(&line, x, y, 23., WHITE);
            y += 30.;
        }
        y += 28.;
        for line in [
            "SPACE   Run / pause",
            "N       Single step",
            "UP/DOWN Speed",
            "T       Auto weather",
            "< / >   Temperature",
            "Wheel   Zoom",
            "Drag    Pan",
            "Home    Fit world",
            "R       Apply & restart",
            "Esc     Exit",
        ] {
            draw_text(line, x, y, 20., accent);
            y += 26.;
        }
        draw_text(
            format!("1/2  Grid  {} x {}", pending.width, pending.height),
            x,
            y,
            19.,
            WHITE,
        );
        draw_text(
            format!("3/4  Genes {}", pending.genes),
            x,
            y + 24.,
            19.,
            WHITE,
        );
        draw_text(
            format!(
                "5/6  Cells {}",
                pending.cells.min(pending.width * pending.height)
            ),
            x,
            y + 48.,
            19.,
            WHITE,
        );
        next_frame().await
    }
}
