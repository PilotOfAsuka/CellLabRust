// MT19937 with integer seed expansion and bit sampling matching random.Random.
pub struct Random {
    state: [u32; 624],
    i: usize,
}
impl Random {
    pub fn new(seed: u32) -> Self {
        let mut a = [19650218u32; 624];
        let mix = |x: u32| x ^ (x >> 30);
        for i in 1..624 {
            a[i] = mix(a[i - 1])
                .wrapping_mul(1812433253)
                .wrapping_add(i as u32)
        }
        let mut i = 1;
        for (n, m) in [(624, 1664525), (623, 1566083941)] {
            for _ in 0..n {
                a[i] = (a[i] ^ mix(a[i - 1]).wrapping_mul(m)).wrapping_add(if n == 624 {
                    seed
                } else {
                    0u32.wrapping_sub(i as u32)
                });
                i += 1;
                if i == 624 {
                    a[0] = a[623];
                    i = 1
                }
            }
        }
        a[0] = 1 << 31;
        Self { state: a, i: 624 }
    }
    fn word(&mut self) -> u32 {
        let a = &mut self.state;
        if self.i == 624 {
            for i in 0..624 {
                let v = (a[i] & 0x80000000) | (a[(i + 1) % 624] & 0x7fffffff);
                a[i] = a[(i + 397) % 624] ^ (v >> 1) ^ ((v & 1) * 0x9908b0df);
            }
            self.i = 0
        }
        let mut x = a[self.i];
        self.i += 1;
        x ^= x >> 11;
        x ^= (x << 7) & 0x9d2c5680;
        x ^= (x << 15) & 0xefc60000;
        x ^ (x >> 18)
    }
    pub fn below(&mut self, n: usize) -> usize {
        debug_assert!((1..=u32::MAX as usize).contains(&n));
        loop {
            let x = (self.word() >> (n as u32).leading_zeros()) as usize;
            if x < n {
                return x;
            }
        }
    }
    pub fn chance(&mut self, p: f64) -> bool {
        let bits = ((self.word() as u64 >> 5) << 26) | (self.word() as u64 >> 6);
        (bits as f64) < p * 9007199254740992.
    }
    pub fn mutate(&mut self, g: &mut [u8], value: u8) -> bool {
        let i = self.below(g.len());
        if self.chance(0.1) && g[i] != value {
            g[i] = value;
            true
        } else {
            false
        }
    }
}

// Read the full source first, including for overlapping circular ranges.
fn copy_run(g: &mut [u8], src: usize, dst: usize, n: usize) -> bool {
    let mut buf = [0; 6];
    for i in 0..n {
        buf[i] = g[(src + i) % g.len()]
    }
    let mut changed = false;
    for (i, &v) in buf[..n].iter().enumerate() {
        let j = (dst + i) % g.len();
        changed |= g[j] != v;
        g[j] = v;
    }
    changed
}
impl Random {
    pub fn offspring(&mut self, g: &mut [u8], value: u8) -> (bool, bool) {
        if !self.chance(0.1) {
            return (false, false);
        }
        let dst = self.below(g.len());
        if self.chance(0.25) {
            let changed = copy_run(g, self.below(g.len()), dst, 2 + self.below(5));
            (changed, changed)
        } else {
            let changed = g[dst] != value;
            g[dst] = value;
            (changed, false)
        }
    }
}
#[test]
fn overlapping_ring_copy() {
    let mut g = [0, 1, 2, 3, 4, 5, 6, 7];
    assert!(copy_run(&mut g, 6, 7, 4));
    assert_eq!(g, [7, 0, 1, 3, 4, 5, 6, 6]);
}
