//! UI State Management Module
#[derive(Default)]
pub enum QrState {
    #[default]
    Idle,
    Scanning,
}

impl QrState {
    pub fn toggle(&self) -> Self {
        match self {
            QrState::Idle => QrState::Scanning,
            QrState::Scanning => QrState::Idle,
        }
    }
}
