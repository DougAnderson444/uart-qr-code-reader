//! User input

use fugit::Instant;
use stm32f4xx_hal::{hal::delay::DelayNs as _, pac::TIM2, timer::CounterMs};

/// User Input
///
// // Track last touch poll time
// let mut last_touch_poll = hw.shared.timer.now();
// let mut last_touch: Option<ft6x06::TouchCoordinates> = None;
// let mut attempts = 0;
pub struct UserInput {
    /// Last touch time
    pub last_touch_poll: Instant<u32, 1, 1_000>,
    /// Last touch coords for debouncing
    pub last_touch: Option<ft6x06::TouchCoordinates>,
    /// Attempts count
    pub attempts: u32,
}

impl UserInput {
    pub(crate) fn new(timer: &CounterMs<TIM2>) -> Self {
        Self {
            last_touch_poll: timer.now(),
            last_touch: None,
            attempts: 0,
        }
    }
}
