use std::fmt::{Display, Formatter};

/// A rejected eye configuration or an exhausted generation budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EyeError(pub(crate) String);

impl Display for EyeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for EyeError {}

pub(crate) fn fail(message: impl Into<String>) -> EyeError {
    EyeError(message.into())
}
