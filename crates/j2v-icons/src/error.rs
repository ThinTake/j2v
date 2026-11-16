use std::fmt;

#[derive(Debug, Clone)]
pub enum IconError {
    UnknownSet { input: String, known: Vec<&'static str> },
    UnknownVariant { set: &'static str, input: String, valid: Vec<&'static str> },
    UnknownIcon { set: &'static str, input: String, suggestions: Vec<String> },
    CorruptPack(&'static str),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IconError::UnknownSet { input, known } => {
                write!(f, "unknown icon set \"{input}\". Known sets: {}", known.join(", "))
            }
            IconError::UnknownVariant { set, input, valid } => {
                write!(f, "unknown variant \"{input}\" for set \"{set}\". Valid: {}", valid.join(", "))
            }
            IconError::UnknownIcon { set, input, suggestions } => {
                if suggestions.is_empty() {
                    write!(f, "unknown icon \"{input}\" in set \"{set}\"")
                } else {
                    write!(f, "unknown icon \"{input}\" in set \"{set}\". Did you mean: {}?", suggestions.join(", "))
                }
            }
            IconError::CorruptPack(msg) => write!(f, "corrupt icon pack: {msg}"),
        }
    }
}

impl std::error::Error for IconError {}
