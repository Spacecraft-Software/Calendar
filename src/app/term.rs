// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Takes over the terminal and gives it back on every way out: return, error,
//! panic and SIGTERM/SIGHUP/SIGINT.

use std::io::{self, IsTerminal, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::protocols::{self, Protocol};

static KEYBOARD: AtomicBool = AtomicBool::new(false);
static POINTER: AtomicBool = AtomicBool::new(false);

/// Extra modes on top of ratatui's raw mode and alternate screen.
fn modes_on() {
    let mut out = io::stdout();
    let _ = crossterm::execute!(out, EnableMouseCapture);
    // Probed (bounded, DA1-fenced) by crossterm; only Esc and modified keys
    // change, so typed text arrives as before.
    if protocols::enabled(Protocol::Keyboard, out.is_terminal()) && crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false) {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
        KEYBOARD.store(crossterm::execute!(out, PushKeyboardEnhancementFlags(flags)).is_ok(), Ordering::SeqCst);
    }
}

/// Undoes [`modes_on`] and the pointer shape, in reverse order.
fn modes_off() {
    let mut out = io::stdout();
    if KEYBOARD.swap(false, Ordering::SeqCst) {
        let _ = crossterm::execute!(out, PopKeyboardEnhancementFlags);
    }
    pointer(false);
    let _ = crossterm::execute!(out, DisableMouseCapture);
}

/// A hand-shaped mouse pointer (OSC 22) over things that can be clicked.
pub fn pointer(hand: bool) {
    let mut out = io::stdout();
    if POINTER.load(Ordering::SeqCst) == hand || !protocols::enabled(Protocol::Pointer, out.is_terminal()) {
        return;
    }
    let shape = if hand { "pointer" } else { "default" };
    let _ = write!(out, "\x1b]22;{shape}\x1b\\").and_then(|()| out.flush());
    POINTER.store(hand, Ordering::SeqCst);
}

/// Owns the terminal; dropping it restores the terminal.
#[derive(Debug)]
pub struct Screen {
    pub terminal: ratatui::DefaultTerminal,
    stop: Arc<AtomicBool>,
}

impl Screen {
    pub fn enter() -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        for signal in [SIGTERM, SIGHUP, SIGINT] {
            signal_hook::flag::register(signal, Arc::clone(&stop))?;
        }
        let terminal = ratatui::try_init()?;
        // Runs before ratatui's hook, which then leaves the alternate screen.
        let earlier = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            modes_off();
            earlier(info);
        }));
        modes_on();
        Ok(Screen { terminal, stop })
    }

    /// A signal asked the app to end.
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Lends the terminal to another program, such as `$EDITOR`.
    pub fn suspend<T>(&mut self, run: impl FnOnce() -> T) -> T {
        modes_off();
        ratatui::restore();
        let out = run();
        let _ = crossterm::terminal::enable_raw_mode();
        let _ = crossterm::execute!(io::stdout(), crossterm::terminal::EnterAlternateScreen);
        modes_on();
        let _ = self.terminal.clear();
        out
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        modes_off();
        ratatui::restore();
    }
}
