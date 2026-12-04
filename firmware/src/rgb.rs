//! RGB controller for the BLE-MacroPad V2 SK6812 MINI-E chain.
//!
//! The RMT peripheral transmits the LED waveform asynchronously, leaving the
//! RMK keyboard, USB/BLE transports and OLED task available while pixels update.

use esp_hal::Async;
use esp_hal_smartled::{buffer_size, color_order, RmtSmartLeds};
use rmk::event::KeyboardEvent;
use rmk::macros::processor;
use smart_leds::{RGB8, SmartLedsWriteAsync};

pub const LED_COUNT: usize = 12;

// 24-bit RGB frame, transmitted in GRB order for SK6812 MINI-E.
type LedStrip<'d> =
    RmtSmartLeds<'d, { buffer_size::<RGB8>(LED_COUNT) }, Async, RGB8, color_order::Grb>;

const BRIGHTNESS: u8 = 20;

#[processor(subscribe = [KeyboardEvent], poll_interval = 20)]
pub struct RgbProcessor<'d> {
    strip: LedStrip<'d>,
    phase: u8,
}

impl<'d> RgbProcessor<'d> {
    pub fn new(strip: LedStrip<'d>) -> Self {
        Self { strip, phase: 0 }
    }

    // RMK 0.9 maps KeyboardEvent to the on_keyboard_event handler.
    async fn on_keyboard_event(&mut self, event: KeyboardEvent) {
        if event.pressed {
            // A key press gives the moving rainbow a visible phase kick.
            self.phase = self.phase.wrapping_add(18);
        }
    }

    // Called every 20 ms by RMK's PollingProcessor loop.
    async fn poll(&mut self) {
        let frame: [RGB8; LED_COUNT] = core::array::from_fn(|index| {
            let offset = ((index * 256) / LED_COUNT) as u8;
            wheel(self.phase.wrapping_add(offset), BRIGHTNESS)
        });

        // A failed LED frame should not stop the keyboard's other tasks.
        if self.strip.write(frame.iter().copied()).await.is_ok() {
            self.phase = self.phase.wrapping_add(1);
        }
    }
}

fn wheel(position: u8, brightness: u8) -> RGB8 {
    let (red, green, blue) = match position {
        0..=84 => {
            let value = position * 3;
            (255 - value, 0, value)
        }
        85..=169 => {
            let value = (position - 85) * 3;
            (0, value, 255 - value)
        }
        _ => {
            let value = (position - 170) * 3;
            (value, 255 - value, 0)
        }
    };

    RGB8::new(
        scale(red, brightness),
        scale(green, brightness),
        scale(blue, brightness),
    )
}

fn scale(value: u8, brightness: u8) -> u8 {
    ((u16::from(value) * u16::from(brightness)) / 255) as u8
}
