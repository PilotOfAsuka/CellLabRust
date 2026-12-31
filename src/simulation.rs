use crate::lineage::{Family, Lineage, Registry};
use crate::{
    cell::Cell,
    environment::{Environment, daylight, weather},
    genome::Opcode,
    mutation::Random,
    world::{Tile::*, World},
};
use std::collections::VecDeque;

pub struct Simulation {
    pub world: World,
    pub env: Environment,
    pub cycle: u64,
    pub temp: i32,
    pub auto_temp: bool,
    pub counted_cells: usize,
    pub counted_food: usize,
    social: Option<crate::social::Social>,
    registry: Registry,
    rng: Random,
    cells: Vec<Cell>,
    genes: Vec<u8>,
    len: usize,
    order: Vec<u32>,
    next: Vec<u32>,
    free: Vec<u32>,
    retired: Vec<u32>,
    expires: VecDeque<(u64, usize)>,
    food: usize,
}
impl Simulation {
    pub fn new(w: usize, h: usize, n: usize, len: usize, seed: u32) -> Self {
        assert!(
            w > 0
                && h > 0
                && w.checked_mul(h).is_some_and(|a| a <= u32::MAX as usize)
                && (8..=u32::MAX as usize).contains(&len)
        );
        let mut s = Self {
            world: World::new(w, h),
            env: Environment::new(w, h, (800 / w).max(1) as u32),
            cycle: 0,
            temp: 0,
            auto_temp: true,
            counted_cells: 0,
            counted_food: 0,
            social: None,
            registry: Registry::default(),
            rng: Random::new(seed),
            cells: vec![],
            genes: vec![],
            len,
            order: vec![],
            next: vec![],
            free: vec![],
            retired: vec![],
            expires: VecDeque::new(),
            food: 0,
        };
        for _ in 0..n.min(w * h) {
            let pos = loop {
                let p = s.rng.below(w) + w * s.rng.below(h);
                if s.world.tiles[p] == Empty {
                    break p;
                }
            };
            let id = s.insert(Cell {
                pos,
                energy: 500,
                color: [0, 255, 0],
                ..Cell::default()
            });
            for _ in 0..len {
                s.genes.push(s.rng.below(64) as u8)
            }
            s.registry.root(id);
            s.order.push(id);
        }
        s
    }
    pub fn lineage(&self, id: u32) -> Lineage {
        self.registry.slots[id as usize]
    }
    pub fn families(&self) -> &[Family] {
        &self.registry.families
    }
    pub fn living_families(&self) -> usize {
        self.registry.active
    }
    pub fn with_social(mut self) -> Self {
        self.social = Some(crate::social::Social::new(self.world.tiles.len()));
        self
    }
    pub fn social(&self) -> Option<&crate::social::Social> {
        self.social.as_ref()
    }
    pub fn population(&self) -> usize {
        self.order.len()
    }
    pub fn food(&self) -> usize {
        self.food
    }
    pub fn ids(&self) -> &[u32] {
        &self.order
    }
    pub fn cell(&self, id: u32) -> &Cell {
        &self.cells[id as usize]
    }
    pub fn genome(&self, id: u32) -> &[u8] {
        let i = id as usize * self.len;
        &self.genes[i..i + self.len]
    }
    fn insert(&mut self, c: Cell) -> u32 {
        let id = if let Some(id) = self.free.pop() {
            self.cells[id as usize] = c;
            id
        } else {
            self.cells.push(c);
            (self.cells.len() - 1) as u32
        };
        self.world.set(c.pos, Bot(id));
        id
    }
    fn die(&mut self, id: u32, c: Cell, drop_food: bool) {
        let p = c.pos;
        let tile = if drop_food && self.rng.chance(0.1 + self.env.humidity[p] as f64 / 500.) {
            self.food += 1;
            self.expires.push_back((self.cycle + 10001, p));
            let g = self.genome(id);
            Food(c.gene(g, 1) as u8, g[0], self.cycle as u32)
        } else {
            Empty
        };
        self.world.set(p, tile);
        self.registry.retire(id, self.cycle + 1);
        self.retired.push(id);
    }
    fn reproduce(&mut self, id: u32, c: &mut Cell) -> bool {
        let mut options = [0; 8];
        let mut n = 0;
        for d in 0..8 {
            let q = self.world.target(c.pos, d, false, false);
            if self.world.tiles[q] == Empty {
                options[n] = q;
                n += 1
            }
        }
        if n == 0 {
            self.die(id, *c, !c.predator);
            return false;
        }
        let g = self.genome(id);
        let special = !c.predator && c.births == 10 && c.gene(g, 2) % 2 == 1;
        let color = if special {
            [230, 1, 92]
        } else if c.predator {
            [c.color[0].saturating_sub(1).max(90), 0, 0]
        } else {
            [50, 192 + g[0], 50]
        };
        let pos = options[if c.predator {
            self.rng.below(n)
        } else {
            c.gene(g, 1) % n
        }];
        let child = self.insert(Cell {
            pos,
            color,
            predator: c.predator || special,
            energy: c.energy / if special { 2 } else { 4 },
            ..Cell::default()
        });
        let i = id as usize * self.len;
        let j = child as usize * self.len;
        if j == self.genes.len() {
            self.genes.extend_from_within(i..i + self.len)
        } else {
            self.genes.copy_within(i..i + self.len, j)
        }
        let value = self.rng.below(64) as u8;
        self.registry.birth(id, child);
        let genome = &mut self.genes[j..j + self.len];
        let changed = if let Some(net) = &mut self.social {
            let (changed, copied) = self.rng.offspring(genome, value);
            net.events.copies += copied as u64;
            changed
        } else {
            self.rng.mutate(genome, value)
        };
        if changed {
            self.registry.slots[child as usize].shift(value)
        }
        self.next.push(child);
        c.energy /= 4;
        if !c.predator {
            c.births += 1
        }
        true
    }
    fn hunt(&mut self, id: u32, c: &mut Cell, direction: usize) {
        let q = self.world.target(c.pos, direction, true, false);
        let offset = match self.world.tiles[q] {
            Empty => None,
            Food(value, _, birth) => {
                if birth != self.cycle as u32 {
                    self.counted_food -= 1;
                }
                self.food -= 1;
                let i = id as usize * self.len;
                if self.rng.mutate(&mut self.genes[i..i + self.len], value) {
                    self.registry.slots[id as usize].shift(value)
                }
                c.energy += 300;
                Some(43)
            }
            Bot(other) => {
                let prey = self.cell(other);
                if prey.predator {
                    c.branch(self.genome(id), 59);
                    return;
                }
                if !(1..5).contains(&(prey.gene(self.genome(other), 2) % 10)) {
                    c.branch(self.genome(id), 42);
                    return;
                }
                self.registry.retire(other, self.cycle + 1);
                self.retired.push(other);
                c.energy += 50;
                Some(24)
            }
        };
        self.world.set(c.pos, Empty);
        self.world.set(q, Bot(id));
        c.pos = q;
        if let Some(o) = offset {
            c.branch(self.genome(id), o)
        }
    }
    pub fn step(&mut self) {
        if self.auto_temp {
            self.temp = weather(self.cycle)
        }
        let scale = |a: i32, b: i32| {
            ((self.temp.clamp(-15, 15) + 15) as f64 / 30. * (b - a) as f64 + a as f64) as i32
        };
        let costs = [scale(50, 30), scale(50, 5)];
        let movement = scale(10, 5);
        let temp_step = scale(30, 0) as usize;
        let threshold = 1 + scale(5, 0) as usize;
        let day = daylight(self.cycle);
        self.counted_cells = 0;
        // Legacy statistics count only food present at the start and still alive at the end.
        self.counted_food = self.food;
        for k in 0..self.order.len() {
            let id = self.order[k];
            let mut c = self.cells[id as usize];
            let p = c.pos;
            if self.world.tiles[p] != Bot(id) {
                continue;
            }
            let neighbors = self.world.neighbors[p] as i32;
            if c.sleep > 0 {
                c.sleep -= 1;
                c.energy -= 2 + (neighbors - 4).max(0) * 4;
                if c.energy <= 0 {
                    self.die(id, c, true);
                    continue;
                }
                c.age += 1;
                self.cells[id as usize] = c;
                self.next.push(id);
                self.counted_cells += 1;
                continue;
            }
            if c.energy > 0 {
                c.energy -= (neighbors - 4).max(0) * 4;
                let signal = self.env.mark(p);
                if signal > 45 {
                    c.branch(self.genome(id), 1 + signal as usize % 5)
                }
            }
            if c.energy >= 1000 {
                if !self.reproduce(id, &mut c) {
                    continue;
                }
            } else {
                c.energy -= costs[c.predator as usize];
                if c.energy <= 0 {
                    self.die(id, c, true);
                    continue;
                }
                let y = p / self.world.w;
                let g = self.genome(id);
                c.last_pc = c.pc;
                let arg = c.gene(g, 1);
                let channel = arg % 4;
                let advance = (c.pc + 2) % self.len;
                match Opcode::instruction(g[c.pc], c.predator, self.social.is_some()) {
                    Opcode::Remember => {
                        c.memory = arg as u8;
                        c.pc = advance
                    }
                    Opcode::Recall => c.branch(g, if c.memory as usize >= arg { 2 } else { 3 }),
                    Opcode::Sleep => {
                        c.sleep = 1 + arg as u8 % 16;
                        c.pc = advance;
                        self.social.as_mut().unwrap().events.sleeps += 1
                    }
                    Opcode::Emit => {
                        self.social.as_mut().unwrap().emit(&self.world, p, channel);
                        c.pc = advance
                    }
                    Opcode::Sense => {
                        let value = self.social.as_ref().unwrap().signals(p)[channel];
                        c.memory = value / 4;
                        let hit = value > 0 && c.memory as usize >= arg / 4;
                        c.branch(g, if hit { 2 } else { 3 });
                        self.social.as_mut().unwrap().events.detections += hit as u64;
                    }
                    Opcode::Share => {
                        let mut weakest = None;
                        let mut min = c.energy - 1;
                        for d in arg..arg + 8 {
                            let q = self.world.target(p, d, false, false);
                            if let Bot(other) = self.world.tiles[q]
                                && other != id
                                && self.lineage(other).founder == self.lineage(id).founder
                            {
                                let e = self.cell(other).energy;
                                if e > 0 && e < min {
                                    min = e;
                                    weakest = Some(other)
                                }
                            }
                        }
                        if let Some(other) = weakest {
                            let amount = ((c.energy - min) / 2).min(64);
                            self.cells[other as usize].energy += amount;
                            c.energy -= amount;
                            let events = &mut self.social.as_mut().unwrap().events;
                            events.transfers += 1;
                            events.donated += amount as u64;
                        }
                        c.pc = advance
                    }
                    Opcode::Track => {
                        if let Some(dir) = self.social.as_ref().unwrap().strongest(
                            &self.world,
                            p,
                            channel,
                            arg / 4,
                        ) {
                            c.memory = dir as u8;
                            if c.predator {
                                c.energy -= movement;
                                if c.energy <= 0 {
                                    self.die(id, c, true);
                                    continue;
                                }
                                self.social.as_mut().unwrap().events.pursuits += 1;
                                self.hunt(id, &mut c, dir)
                            } else {
                                c.branch(g, 2)
                            }
                        } else {
                            c.branch(g, 3)
                        }
                    }
                    Opcode::Photo => {
                        let light = self.env.light(p, y, day);
                        c.energy += (self.env.rows[y].0 as f64 * (0.35 + light as f64 / 90.)
                            + self.env.humidity[p] as f64 / 4.
                            - ((neighbors - 3).max(0) * 8) as f64)
                            as i32;
                        c.energy = c.energy.min(1100);
                        c.pc = (c.pc + 1) % self.len;
                    }
                    Opcode::Energy => c.branch(
                        g,
                        if c.energy >= c.gene(g, threshold) as i32 * 1000 / 63 {
                            2
                        } else {
                            3
                        },
                    ),
                    Opcode::Temperature => c.branch(g, temp_step),
                    Opcode::Sun => c.branch(g, (5 - self.env.light(p, y, day) * 5 / 100) as usize),
                    Opcode::Jump => c.branch(g, 0),
                    Opcode::View => {
                        let q = self.world.target(p, c.gene(g, 1), true, true);
                        c.branch(
                            g,
                            match self.world.tiles[q] {
                                Empty => 2,
                                Food(..) => 43,
                                Bot(i) if self.cell(i).predator => 24,
                                Bot(_) => 59,
                            },
                        )
                    }
                    Opcode::Move => {
                        c.energy -= movement;
                        if c.energy <= 0 {
                            self.die(id, c, true);
                            continue;
                        }
                        self.hunt(id, &mut c, arg)
                    }
                }
            }
            c.age += 1;
            self.cells[id as usize] = c;
            self.next.push(id);
            self.counted_cells += 1;
        }
        // An earlier actor can be eaten later. Keep its legacy counter but never reuse
        // its slot while an old queue entry could still refer to it.
        self.next
            .retain(|&id| self.world.tiles[self.cells[id as usize].pos] == Bot(id));
        self.free.append(&mut self.retired);
        self.order.clear();
        std::mem::swap(&mut self.order, &mut self.next);
        while let Some(&(t, p)) = self.expires.front() {
            if t > self.cycle {
                break;
            }
            self.expires.pop_front();
            if matches!(self.world.tiles[p],Food(_,_,birth) if birth==(t-10001) as u32) {
                self.world.set(p, Empty);
                self.food -= 1;
                self.counted_food -= 1;
            }
        }
        if self.cycle.is_multiple_of(4) {
            self.env.decay()
        }
        if let Some(net) = &mut self.social {
            net.decay()
        }
        self.cycle += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn birth_order_and_eleventh_birth() {
        let mut s = Simulation::new(3, 3, 1, 8, 42);
        s.cells[0].energy = 1000;
        s.cells[0].births = 10;
        s.genes.fill(1);
        s.step();
        assert_eq!(s.ids(), [1, 0]);
        assert_eq!(s.cell(1).age, 0);
        assert!(s.cell(1).predator);
        assert_eq!((s.cell(1).energy, s.cell(0).energy), (500, 250));
        assert_eq!(s.counted_cells, 1);
    }
    #[test]
    fn predator_eats_before_prey_turn() {
        let mut s = Simulation::new(2, 1, 2, 8, 0);
        s.cells[0].predator = true;
        s.genes.fill(1);
        s.genes[0] = 0;
        s.genes[1] = 2;
        let prey = s.cells[1].pos;
        s.step();
        assert_eq!(s.ids(), [0]);
        assert_eq!(s.cell(0).pos, prey);
        assert_eq!(s.cell(0).energy, 516);
        assert_eq!(s.world.neighbors[prey], 0);
        assert_eq!(s.env.signal[prey], 0);
    }
    #[test]
    fn stale_expiry_does_not_remove_new_food() {
        let mut s = Simulation::new(1, 1, 0, 8, 1);
        s.world.set(0, Food(3, 4, 1));
        s.food = 1;
        s.expires.extend([(10001, 0), (10002, 0)]);
        s.cycle = 10001;
        s.step();
        assert_eq!(s.food(), 1);
        s.step();
        assert_eq!(s.food(), 0);
    }
    #[test]
    fn division_in_full_world_kills_predator() {
        let mut s = Simulation::new(1, 1, 1, 8, 42);
        s.cells[0].predator = true;
        s.cells[0].energy = 1000;
        s.step();
        assert_eq!(s.world.tiles, [Empty]);
        assert_eq!(s.population(), 0);
    }
    #[test]
    fn signal_decays_after_first_step() {
        let mut s = Simulation::new(1, 1, 1, 8, 5);
        s.step();
        assert_eq!(s.env.signal, [15]);
        s.step();
        assert_eq!(s.env.signal, [33]);
    }
    #[test]
    fn different_edge_rules() {
        let w = World::new(4, 4);
        assert_eq!(w.target(0, 7, true, true), 15);
        assert_eq!(w.target(0, 7, true, false), 3);
        assert_eq!(w.target(0, 7, false, false), 0);
    }
}

#[cfg(test)]
mod social_tests {
    use super::*;

    #[test]
    fn ordered_message_between_cells() {
        let mut s = Simulation::new(2, 1, 2, 8, 42).with_social();
        s.genes[..8].copy_from_slice(&[58, 2, 0, 0, 0, 0, 0, 0]);
        s.genes[8..].copy_from_slice(&[60, 2, 5, 7, 0, 0, 0, 0]);
        s.step();
        assert_eq!((s.cell(1).memory, s.cell(1).pc), (12, 5));
        let net = s.social().unwrap();
        assert_eq!(net.signals(s.cell(1).pos), [0, 0, 44, 0]);
        assert_eq!(net.events.detections, 1);
        for _ in 0..23 {
            s.social.as_mut().unwrap().decay()
        }
        assert_eq!(s.social().unwrap().signals(s.cell(0).pos), [0; 4]);
    }

    #[test]
    fn memory_branch_and_sleep() {
        let mut s = Simulation::new(1, 1, 1, 8, 42).with_social();
        s.genes.copy_from_slice(&[55, 30, 56, 25, 4, 1, 57, 1]);
        s.step();
        assert_eq!(s.cell(0).memory, 30);
        s.step();
        assert_eq!(s.cell(0).pc, 6);
        s.step();
        assert_eq!(s.cell(0).sleep, 2);
        let energy = s.cell(0).energy;
        s.step();
        s.step();
        assert_eq!(
            (s.cell(0).sleep, s.cell(0).energy, s.cell(0).pc),
            (0, energy - 4, 0)
        );
        s.step();
        // Legacy trail at 48 redirects the waking cell to photosynthesis at PC 4.
        assert_eq!((s.cell(0).last_pc, s.cell(0).pc), (4, 5));
        assert!(s.cell(0).energy > energy - 4);
    }

    #[test]
    fn gift_conserves_energy_after_costs_and_requires_kin() {
        for related in [false, true] {
            let mut s = Simulation::new(2, 1, 2, 8, 42).with_social();
            if related {
                s.registry.slots[1].founder = 0
            }
            s.genes.fill(59);
            s.genes[0] = 62;
            s.cells[1].energy = 100;
            s.step();
            assert_eq!(s.cell(0).energy + s.cell(1).energy, 520);
            assert_eq!(s.cell(1).energy, if related { 124 } else { 60 });
            assert_eq!(s.social().unwrap().events.transfers, related as u64)
        }
    }

    #[test]
    fn predator_moves_up_gradient() {
        let mut s = Simulation::new(5, 1, 1, 8, 42).with_social();
        let p = s.cells[0].pos;
        let target = if p <= 2 { p + 2 } else { p - 2 };
        s.social.as_mut().unwrap().emit(&s.world, target, 0);
        s.cells[0].predator = true;
        s.genes[0] = 63;
        s.genes[1] = 0;
        s.step();
        assert_eq!(s.cell(0).pos.abs_diff(target), 1);
        assert_eq!(s.social().unwrap().events.pursuits, 1);
    }
}
