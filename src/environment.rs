use crate::mutation::Random;
use rayon::prelude::*;
pub struct Environment {
    climate: Option<crate::ecology::Climate>,
    pub humidity: Vec<u8>,
    pub signal: Vec<u8>,
    active: Vec<usize>,
    pub rows: Vec<(i32, f64)>,
}
impl Environment {
    pub fn new(w: usize, h: usize, size: u32) -> Self {
        let mut r = Random::new((w * 31 + h * 17 + size as usize) as u32);
        let centers: [_; 10] = std::array::from_fn(|_| {
            (
                r.below(w),
                r.below(h),
                (18 + r.below(40)) as f64,
                (45 + r.below(55)) as f64,
            )
        });
        let mut humidity = vec![0; w * h];
        humidity.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for &(cx, cy, r, s) in &centers {
                if cy.abs_diff(y) >= r as usize {
                    continue;
                }
                let start = cx.saturating_sub(r as usize);
                for (dx, v) in row[start..w.min(cx + r as usize)].iter_mut().enumerate() {
                    let d = ((start + dx).abs_diff(cx) as f64).hypot(cy.abs_diff(y) as f64);
                    *v = (*v + ((1. - d / r) * s) as u8).min(100)
                }
            }
        });
        Self {
            climate: None,
            humidity,
            signal: vec![0; w * h],
            active: vec![],
            rows: (0..h)
                .map(|y| {
                    (
                        (100. - y as f64 / h as f64 * 150.) as i32,
                        (1. - y as f64 / (h - 1).max(1) as f64) * 100.,
                    )
                })
                .collect(),
        }
    }
    pub(crate) fn enable_climate(&mut self, w: usize, h: usize, t: u64) {
        let mut climate = crate::ecology::Climate::new(w, h);
        climate.update(t);
        self.climate = Some(climate);
    }
    pub(crate) fn update(&mut self, t: u64) {
        if t.is_multiple_of(32)
            && let Some(c) = self.climate.as_mut()
        {
            c.update(t)
        }
    }
    pub fn front(&self, p: usize) -> i32 {
        self.climate.as_ref().map_or(0, |c| c.front(p))
    }
    pub fn moisture(&self, p: usize) -> i32 {
        (self.humidity[p] as i32 + self.front(p)).clamp(0, 100)
    }
    pub fn temperature(&self, p: usize, base: i32) -> i32 {
        (base - self.front(p) / 5).clamp(-15, 15)
    }
    pub fn light(&self, p: usize, y: usize, day: f64) -> i32 {
        let front = self.front(p);
        let humidity = (self.humidity[p] as i32 + front).clamp(0, 100);
        (self.rows[y].1 * day - humidity as f64 * 0.22 - front.max(0) as f64 * 0.55).clamp(5., 100.)
            as i32
    }
    pub fn mark(&mut self, p: usize) -> u8 {
        let old = self.signal[p];
        if old == 0 {
            self.active.push(p)
        }
        self.signal[p] = (old + 18).min(100);
        old
    }
    pub fn decay(&mut self) {
        self.active.retain(|&p| {
            self.signal[p] = self.signal[p].saturating_sub(3);
            self.signal[p] > 0
        })
    }
}
pub fn daylight(t: u64) -> f64 {
    0.65 + 0.35 * (t as f64 / 1200.).sin()
}
pub fn weather(t: u64) -> i32 {
    (-15. + ((t as f64 / 10000. * std::f64::consts::TAU).sin() + 1.) * 30. / 2.) as i32
}
