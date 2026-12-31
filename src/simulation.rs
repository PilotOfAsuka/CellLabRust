use crate::ecology::Diet;
use crate::lineage::{Family, Lineage, Registry};
use crate::{
    cell::Cell,
    environment::{Environment, daylight, weather},
    genome::Opcode,
    mutation::Random,
    world::{Tile::*, World},
};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Costs {
    costs: [i32; 2],
    movement: i32,
    temp_step: usize,
    threshold: usize,
}
impl Costs {
    const fn at(temp: i32) -> Self {
        let t = if temp < -15 {
            -15
        } else if temp > 15 {
            15
        } else {
            temp
        };
        let f = (t + 15) as f64 / 30.;
        Self {
            costs: [(f * (-20.) + 50.) as i32, (f * (-45.) + 50.) as i32],
            movement: (f * (-5.) + 10.) as i32,
            temp_step: (f * (-30.) + 30.) as usize,
            threshold: 1 + (f * (-5.) + 5.) as usize,
        }
    }
}
const COST_TABLE: [Costs; 31] = {
    let mut arr = [Costs::at(0); 31];
    let mut i = 0;
    while i < 31 {
        arr[i] = Costs::at(i as i32 - 15);
        i += 1
    }
    arr
};
pub struct Simulation {
    pub world: World,
    pub env: Environment,
    pub cycle: u64,
    pub temp: i32,
    pub auto_temp: bool,
    pub counted_cells: usize,
    pub counted_food: usize,
    eco: bool,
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
            eco: false,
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
    pub fn with_ecology(self) -> Self {
        let mut s = self.with_social();
        s.eco = true;
        s.env.enable_climate(s.world.w, s.world.h, s.cycle);
        for &id in &s.order {
            let gene = s.genome(id)[s.len - 1];
            Self::express(&mut s.cells[id as usize], gene);
        }
        s
    }
    fn express(c: &mut Cell, gene: u8) {
        c.diet = Diet::decode(gene);
        c.predator = c.diet == Diet::Hunter;
        c.color = c.diet.rgb();
    }
    /// Population by specialization in Eco mode.
    pub fn diets(&self) -> [usize; 6] {
        let mut counts = [0; 6];
        for &id in &self.order {
            counts[self.cell(id).diet as usize] += 1
        }
        counts
    }
    pub fn instruction(&self, c: &Cell, byte: u8) -> Opcode {
        if self.eco && byte < 15 {
            return if c.diet.mobile() && (c.diet != Diet::Omni || byte >= 9) {
                Opcode::Move
            } else {
                Opcode::Photo
            };
        }
        Opcode::instruction(byte, c.predator, self.social.is_some())
    }
    pub fn local_temp(&self, p: usize) -> i32 {
        if self.auto_temp {
            self.env.temperature(p, self.temp)
        } else {
            self.temp
        }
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
        let tile = if drop_food && self.rng.chance(0.1 + self.env.moisture(p) as f64 / 500.) {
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
        let special = !self.eco && !c.predator && c.births == 10 && c.gene(g, 2) % 2 == 1;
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
        if self.eco {
            Self::express(&mut self.cells[child as usize], genome[self.len - 1])
        }
        self.next.push(child);
        c.energy /= 4;
        if self.eco || !c.predator {
            c.births += 1
        }
        true
    }
    fn hunt(&mut self, id: u32, c: &mut Cell, direction: usize) {
        let q = self.world.target(c.pos, direction, true, false);
        let offset = match self.world.tiles[q] {
            Empty => None,
            Food(..) if self.eco && matches!(c.diet, Diet::Hunter | Diet::Parasite) => {
                c.branch(self.genome(id), 42);
                return;
            }
            Food(value, _, birth) => {
                if birth != self.cycle as u32 {
                    self.counted_food -= 1;
                }
                self.food -= 1;
                let i = id as usize * self.len;
                if self.rng.mutate(&mut self.genes[i..i + self.len], value) {
                    self.registry.slots[id as usize].shift(value)
                }
                if self.eco {
                    c.energy += if c.diet == Diet::Scavenger { 380 } else { 210 };
                    Self::express(c, self.genes[i + self.len - 1]);
                } else {
                    c.energy += 300
                }
                Some(43)
            }
            Bot(other) => {
                if self.eco {
                    if id == other
                        || c.diet == Diet::Scavenger
                        || (self.genome(id)[self.len - 1] & 1 == 0
                            && self.lineage(id).founder == self.lineage(other).founder)
                    {
                        c.branch(self.genome(id), 59);
                        return;
                    }
                    if c.diet == Diet::Parasite {
                        let host = &mut self.cells[other as usize];
                        let amount = (host.energy - 1).clamp(0, 90);
                        host.energy -= amount;
                        c.energy += amount;
                        c.branch(self.genome(id), if amount > 0 { 24 } else { 42 });
                        return;
                    }
                }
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
                c.energy += if self.eco {
                    if c.diet == Diet::Hunter { 250 } else { 90 }
                } else {
                    50
                };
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
        self.env.update(self.cycle);
        let global = Costs::at(self.temp);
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
                let Costs {
                    costs,
                    movement,
                    temp_step,
                    threshold,
                } = if self.eco && self.auto_temp {
                    COST_TABLE[(self.local_temp(p) + 15) as usize]
                } else {
                    global
                };
                c.energy -= costs[(c.predator
                    || (self.eco && matches!(c.diet, Diet::Parasite | Diet::Scavenger)))
                    as usize];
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
                match self.instruction(&c, g[c.pc]) {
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
                            if c.predator || (self.eco && c.diet.mobile()) {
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
                        let humidity = self.env.moisture(p);
                        let mut gain = (self.env.rows[y].0 as f64 * (0.35 + light as f64 / 90.)
                            + humidity as f64 / 4.
                            - ((neighbors - 3).max(0) * 8) as f64)
                            as i32;
                        if self.eco {
                            gain += (humidity - 25) / 2;
                            if c.diet == Diet::Omni {
                                gain = gain * 3 / 4
                            }
                            if c.diet == Diet::Symbiont {
                                let partner = (arg..arg + 8).find_map(|d| {
                                    let q = self.world.target(p, d, false, false);
                                    if let Bot(other) = self.world.tiles[q]
                                        && other != id
                                        && self.cell(other).energy > 0
                                        && self.cell(other).energy < 1000
                                    {
                                        Some(other)
                                    } else {
                                        None
                                    }
                                });
                                if let Some(other) = partner {
                                    let bonus = gain.max(0) / 3;
                                    self.cells[other as usize].energy += bonus;
                                    gain += bonus;
                                } else {
                                    gain = gain * 2 / 3
                                }
                            }
                        }
                        c.energy += gain;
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

#[cfg(test)]
mod eco_tests {
    use super::*;
    fn pair(gene: u8) -> Simulation {
        let mut s = Simulation::new(2, 1, 2, 8, 42);
        s.genes.fill(0);
        s.genes[1] = 2;
        s.genes[7] = gene;
        s.genes[10] = 1;
        s.with_ecology()
    }
    #[test]
    fn feeding_interactions() {
        for (gene, delta, removed) in [
            (33, 250, true),
            (41, 0, false),
            (47, 90, false),
            (59, 90, true),
        ] {
            let mut s = pair(gene);
            let mut c = s.cells[0];
            s.hunt(0, &mut c, 2);
            assert_eq!(c.energy, 500 + delta);
            assert_eq!(s.registry.active == 1, removed);
            if gene == 47 {
                assert_eq!(s.cell(1).energy, 410)
            }
        }
    }
    #[test]
    fn kin_preference_is_heritable() {
        for gene in [46, 47] {
            let mut s = pair(gene);
            s.registry.slots[1].founder = 0;
            let mut c = s.cells[0];
            s.hunt(0, &mut c, 2);
            assert_eq!(c.energy, if gene == 46 { 500 } else { 590 });
        }
    }
    #[test]
    fn food_and_live_prey_are_distinct() {
        for (gene, delta) in [(33, 0), (40, 380), (47, 0), (59, 210)] {
            let mut s = pair(gene);
            s.world.set(s.cells[1].pos, Food(4, 8, 0));
            s.food = 1;
            let mut c = s.cells[0];
            s.hunt(0, &mut c, 2);
            assert_eq!(c.energy, 500 + delta);
            assert_eq!(s.food(), usize::from(delta == 0));
            assert_eq!(c.diet, Diet::decode(s.genome(0)[7]));
        }
    }
    #[test]
    fn symbiosis_helps_both_and_omni_switches() {
        let mut a = pair(0);
        let mut b = pair(52);
        a.step();
        b.step();
        for i in 0..2 {
            assert!(b.cell(i).energy > a.cell(i).energy)
        }
        let s = pair(58);
        assert_eq!(s.instruction(s.cell(0), 8), Opcode::Photo);
        assert_eq!(s.instruction(s.cell(0), 9), Opcode::Move);
    }
    #[test]
    fn no_forced_eleventh_hunter() {
        let mut s = Simulation::new(3, 3, 1, 64, 42);
        s.genes.fill(1);
        let mut s = s.with_ecology();
        s.cells[0].births = 10;
        s.cells[0].energy = 1050;
        s.step();
        assert_eq!(s.cell(1).diet, Diet::Photo);
        assert!(!s.cell(1).predator);
    }
}
