#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opcode {
    Move,
    Photo,
    Energy,
    Temperature,
    View,
    Sun,
    Jump,
    Remember,
    Recall,
    Sleep,
    Emit,
    Sense,
    Share,
    Track,
}
impl Opcode {
    pub fn instruction(g: u8, pred: bool, social: bool) -> Self {
        if !social {
            return Self::decode(g, pred);
        }
        match g {
            55 => Self::Remember,
            56 => Self::Recall,
            57 => Self::Sleep,
            58 => Self::Emit,
            60 | 61 => Self::Sense,
            62 => Self::Share,
            63 => Self::Track,
            _ => Self::decode(g, pred),
        }
    }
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
