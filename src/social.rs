use crate::world::World;

#[derive(Default, Debug, PartialEq)]
pub struct Events {
    pub emissions: u64,
    pub detections: u64,
    pub transfers: u64,
    pub donated: u64,
    pub sleeps: u64,
    pub copies: u64,
    pub pursuits: u64,
}
pub struct Social {
    pub events: Events,
    field: Vec<[u8; 4]>,
    active: Vec<usize>,
}
impl Social {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            events: Events::default(),
            field: vec![[0; 4]; n],
            active: Vec::new(),
        }
    }
    pub fn signals(&self, p: usize) -> [u8; 4] {
        self.field[p]
    }
    fn add(&mut self, p: usize, ch: usize, v: u8) {
        if self.field[p] == [0; 4] {
            self.active.push(p)
        }
        self.field[p][ch] = self.field[p][ch].saturating_add(v);
    }
    pub(crate) fn emit(&mut self, w: &World, p: usize, ch: usize) {
        self.events.emissions += 1;
        let (x, y) = (p % w.w, p / w.w);
        for j in y.saturating_sub(2)..=(y + 2).min(w.h - 1) {
            for i in x.saturating_sub(2)..=(x + 2).min(w.w - 1) {
                let d = i.abs_diff(x) + j.abs_diff(y);
                if d <= 2 {
                    self.add(j * w.w + i, ch, 96 >> d)
                }
            }
        }
    }
    pub(crate) fn strongest(&self, w: &World, p: usize, ch: usize, start: usize) -> Option<usize> {
        let mut best = self.field[p][ch];
        let mut dir = None;
        for d in start..start + 8 {
            let v = self.field[w.target(p, d, false, false)][ch];
            if v > best {
                best = v;
                dir = Some(d % 8)
            }
        }
        dir
    }
    pub(crate) fn decay(&mut self) {
        self.active.retain(|&p| {
            let a = &mut self.field[p];
            for x in a.iter_mut() {
                *x = x.saturating_sub(4)
            }
            *a != [0; 4]
        });
    }
}
