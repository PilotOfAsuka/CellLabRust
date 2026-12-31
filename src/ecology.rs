#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum Diet {
    #[default]
    Photo,
    Hunter,
    Scavenger,
    Parasite,
    Symbiont,
    Omni,
}
impl Diet {
    pub const ALL: [Self; 6] = [
        Self::Photo,
        Self::Hunter,
        Self::Scavenger,
        Self::Parasite,
        Self::Symbiont,
        Self::Omni,
    ];
    pub fn decode(gene: u8) -> Self {
        match gene {
            0..32 => Self::Photo,
            32..40 => Self::Hunter,
            40..46 => Self::Scavenger,
            46..52 => Self::Parasite,
            52..58 => Self::Symbiont,
            _ => Self::Omni,
        }
    }
    pub fn name(self) -> &'static str {
        [
            "Photo",
            "Hunter",
            "Scavenger",
            "Parasite",
            "Symbiont",
            "Omni",
        ][self as usize]
    }
    pub fn rgb(self) -> [u8; 3] {
        [
            [76, 243, 132],
            [255, 67, 105],
            [255, 181, 62],
            [205, 114, 255],
            [75, 221, 255],
            [255, 243, 183],
        ][self as usize]
    }
    pub fn mobile(self) -> bool {
        !matches!(self, Self::Photo | Self::Symbiont)
    }
}

// A pair of moving weather fronts sampled along each axis. No per-tile
// trigonometry, extra random draws, or area-sized climate rebuilds.
pub(crate) struct Climate {
    x: Vec<[f64; 2]>,
    y: Vec<[f64; 2]>,
}
impl Climate {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            x: vec![[0.; 2]; w],
            y: vec![[0.; 2]; h],
        }
    }
    pub fn update(&mut self, t: u64) {
        use std::f64::consts::TAU;
        let t = t as f64;
        let (w, h) = (self.x.len() as f64, self.y.len() as f64);
        for (i, a) in self.x.iter_mut().enumerate() {
            *a = (TAU * (i as f64 / w * 1.6 - t / 3100.)).sin_cos().into();
        }
        for (i, a) in self.y.iter_mut().enumerate() {
            *a = (TAU * (i as f64 / h * 1.15 + t / 5300.)).sin_cos().into();
        }
    }
    pub fn front(&self, p: usize) -> i32 {
        let [sx, cx] = self.x[p % self.x.len()];
        let [sy, cy] = self.y[p / self.x.len()];
        ((sx * cy + cx * sy) * 32. + sy * 12.) as i32
    }
}
