//! Bounded projection of model loading, not CAD geometry or raw IR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelValidation {
    Valid,
    Invalid(String),
    Unavailable(String),
}

impl ModelValidation {
    pub fn bounded(self) -> Self {
        const MAX_MESSAGE_CHARS:usize=2048;
        let message=|s:String|s.chars().take(MAX_MESSAGE_CHARS).collect::<String>();
        match self {
            Self::Valid=>Self::Valid,
            Self::Invalid(s) if s.trim().is_empty()=>Self::Unavailable("Missing validation diagnostics".into()),
            Self::Invalid(s)=>Self::Invalid(message(s)),
            Self::Unavailable(s)=>Self::Unavailable(message(s)),
        }
    }
}
