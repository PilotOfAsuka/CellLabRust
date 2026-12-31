pub enum Opcode {
    Move,
    Photo,
    Energy,
    Temperature,
    View,
    Sun,
    Jump,
}
impl Opcode {
    pub fn decode(g: u8, pred: bool) -> Self {
        match g {
            0..15 if pred => Self::Move,
            0..15 => Self::Photo,
            15..24 => Self::Energy,
            24 if pred => Self::Energy,
            24..40 => Self::Temperature,
            40..50 => Self::View,
            50..55 => Self::Sun,
            _ => Self::Jump,
        }
    }
}
