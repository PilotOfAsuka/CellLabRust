#[derive(Clone, Copy, Default, Debug)]
pub struct Cell {
    pub diet: crate::ecology::Diet,
    pub memory: u8,
    pub sleep: u8,
    pub last_pc: usize,
    pub age: u64,
    pub pos: usize,
    pub pc: usize,
    pub energy: i32,
    pub births: u32,
    pub predator: bool,
    pub color: [u8; 3],
}
impl Cell {
    pub fn gene(self, g: &[u8], offset: usize) -> usize {
        g[(self.pc + offset) % g.len()] as usize
    }
    pub fn branch(&mut self, g: &[u8], offset: usize) {
        self.pc = (self.pc + self.gene(g, offset)) % g.len()
    }
}
