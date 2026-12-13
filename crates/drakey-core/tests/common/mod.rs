//! Host simulation shared by integration tests.

// Each integration test binary compiles this module separately, so not every
// helper is used everywhere.
#![allow(dead_code)]

use drakey_core::{Action, Engine, Options};

/// Minimal text buffer that applies engine actions the way a real adapter
/// would: delete `before` characters, then insert `text`.
#[derive(Debug, Default)]
pub struct Host {
    pub buffer: String,
    pub engine: Engine,
}

impl Host {
    #[must_use]
    pub fn new(options: Options) -> Self {
        Host {
            buffer: String::new(),
            engine: Engine::new(options),
        }
    }

    pub fn key(&mut self, ch: char) {
        match self.engine.key(ch) {
            Action::PassThrough => self.buffer.push(ch),
            Action::Replace { before, text } => self.replace(before, &text),
        }
    }

    pub fn keys(&mut self, keys: &str) {
        for ch in keys.chars() {
            self.key(ch);
        }
    }

    pub fn backspace(&mut self) {
        match self.engine.backspace() {
            Action::PassThrough => {
                self.buffer.pop();
            }
            Action::Replace { before, text } => self.replace(before, &text),
        }
    }

    fn replace(&mut self, before: usize, text: &str) {
        let keep = self.buffer.chars().count().saturating_sub(before);
        self.buffer = self.buffer.chars().take(keep).collect();
        self.buffer.push_str(text);
    }
}
