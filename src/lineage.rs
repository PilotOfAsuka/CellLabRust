// Stored outside the VM. Slot reuse must never resurrect an extinct founder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lineage {
    pub founder: u32,
    pub generation: u64,
    pub drift: i8,
}
impl Lineage {
    pub(crate) fn shift(&mut self, value: u8) {
        let delta = if value & 1 == 0 { 5 } else { -5 };
        self.drift = (self.drift + delta).clamp(-24, 24);
    }
    pub fn rgb(self) -> [u8; 3] {
        let hue = ((self.founder as f64 * 137.50776405 + self.drift as f64).rem_euclid(360.) / 60.)
            as f32;
        [0., 4., 2.].map(|n| {
            let k = (hue + n) % 6.;
            (76. + 174. * ((k - 3.).abs() - 1.).clamp(0., 1.)) as u8
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Family {
    pub living: u32,
    pub peak: u32,
    pub extinct_at: Option<u64>,
}
#[derive(Default)]
pub(crate) struct Registry {
    pub slots: Vec<Lineage>,
    pub families: Vec<Family>,
    pub active: usize,
}
impl Registry {
    pub fn root(&mut self, id: u32) {
        self.slots.push(Lineage {
            founder: id,
            ..Default::default()
        });
        self.families.push(Family {
            living: 1,
            peak: 1,
            extinct_at: None,
        });
        self.active += 1;
    }
    pub fn birth(&mut self, parent: u32, id: u32) {
        let mut l = self.slots[parent as usize];
        l.generation += 1;
        if id as usize == self.slots.len() {
            self.slots.push(l)
        } else {
            self.slots[id as usize] = l
        }
        let f = &mut self.families[l.founder as usize];
        f.living += 1;
        f.peak = f.peak.max(f.living);
    }
    pub fn retire(&mut self, id: u32, cycle: u64) {
        let f = &mut self.families[self.slots[id as usize].founder as usize];
        f.living -= 1;
        if f.living == 0 {
            f.extinct_at = Some(cycle);
            self.active -= 1
        }
    }
}
