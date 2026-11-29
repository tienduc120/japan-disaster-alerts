//! How the settings window looks. It is kept apart from the settings: a new look shows the moment it is picked, with
//! no Save, and the background process never reads it.

/// Light or dark. Until the person picks one, the window follows Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    /// The other theme: what the theme button switches to.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

#[cfg(test)]
mod tests;
