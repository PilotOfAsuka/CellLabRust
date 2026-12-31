use crate::mutation::Random;
use rayon::prelude::*;
pub struct Environment {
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
    pub fn light(&self, p: usize, y: usize, day: f64) -> i32 {
        (self.rows[y].1 * day - self.humidity[p] as f64 * 0.22).clamp(5., 100.) as i32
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
