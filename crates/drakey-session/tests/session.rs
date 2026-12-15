//! The session drives a host: the effects it returns are applied to a text
//! buffer, exactly as an adapter would do.

use drakey_core::{Method, Options, UnicodeForm};
use drakey_session::{Capabilities, Effect, InlineEdit, Session, SessionEvent, Status};

/// A minimal host: it keeps a buffer and applies the effects of a session.
struct Host {
    buffer: String,
    preedit: Option<String>,
}

impl Host {
    fn new() -> Self {
        Host {
            buffer: String::new(),
            preedit: None,
        }
    }

    /// Type a key and apply what the session asks for.
    ///
    /// A key the session does not consume is inserted by the host, exactly as
    /// an adapter does.
    fn key(&mut self, session: &mut Session, ch: char) -> bool {
        let outcome = session.key(ch);
        for effect in outcome.effects {
            self.apply(effect);
        }
        if !outcome.consumed {
            self.buffer.push(ch);
        }
        outcome.consumed
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::Replace { before, text } => {
                let keep = self.buffer.chars().count().saturating_sub(before);
                self.buffer = self.buffer.chars().take(keep).collect();
                self.buffer.push_str(&text);
            }
            Effect::Preedit { text } => {
                self.preedit = Some(text);
            }
            Effect::CommitPreedit { text } => {
                self.buffer.push_str(&text);
                self.preedit = None;
            }
        }
    }

    /// What the user sees: the document plus the open preedit.
    fn text(&self) -> String {
        match &self.preedit {
            Some(preedit) => format!("{}{preedit}", self.buffer),
            None => self.buffer.clone(),
        }
    }
}

fn session(capabilities: Capabilities, policy: InlineEdit) -> Session {
    let mut session = Session::new(Options {
        method: Method::Telex,
        ..Options::default()
    });
    session.set_capabilities(capabilities);
    session.set_inline_edit(policy);
    session
}

const INLINE: Capabilities = Capabilities {
    delete_before: true,
    preedit: false,
    surrounding_text: false,
};

const PREEDIT: Capabilities = Capabilities {
    delete_before: true,
    preedit: true,
    surrounding_text: false,
};

#[test]
fn a_sentence_is_typed_inline() {
    let mut session = session(INLINE, InlineEdit::Auto);
    let mut host = Host::new();
    for ch in "vieejt ban".chars() {
        host.key(&mut session, ch);
    }
    assert_eq!(host.text(), "việt ban");
}

#[test]
fn a_sentence_is_typed_in_a_preedit() {
    let mut session = session(PREEDIT, InlineEdit::Never);
    let mut host = Host::new();
    for ch in "vieejt ban".chars() {
        host.key(&mut session, ch);
    }
    assert_eq!(host.text(), "việt ban");
}

#[test]
fn the_preedit_is_only_committed_at_the_end() {
    let mut session = session(PREEDIT, InlineEdit::Never);
    let mut host = Host::new();
    for ch in "vieejt".chars() {
        host.key(&mut session, ch);
    }
    // The document is still empty; the text lives in the preedit.
    assert_eq!(host.buffer, "");
    assert_eq!(host.preedit.as_deref(), Some("việt"));
    host.key(&mut session, ' ');
    assert_eq!(host.buffer, "việt ");
    assert_eq!(host.preedit, None);
}

#[test]
fn a_backspace_in_a_preedit_shortens_it() {
    let mut session = session(PREEDIT, InlineEdit::Never);
    let mut host = Host::new();
    for ch in "vieejt".chars() {
        host.key(&mut session, ch);
    }
    let outcome = session.backspace();
    assert!(outcome.consumed);
    for effect in outcome.effects {
        host.apply(effect);
    }
    // One backspace removes one raw key: the `t` is gone, the tone stays on
    // the vowel it belongs to.
    assert_eq!(host.preedit.as_deref(), Some("việ"));
    let outcome = session.backspace();
    for effect in outcome.effects {
        host.apply(effect);
    }
    // The next backspace removes the tone key, so the tone is gone.
    assert_eq!(host.preedit.as_deref(), Some("viê"));
}

#[test]
fn a_secure_field_never_composes() {
    let mut session = session(INLINE, InlineEdit::Auto);
    session.event(SessionEvent::SecureInput(true));
    let mut host = Host::new();
    for ch in "vieejt".chars() {
        assert!(!host.key(&mut session, ch));
    }
    assert_eq!(host.text(), "vieejt");
}

#[test]
fn a_host_that_reports_once_keeps_the_session_composing() {
    let mut session = session(
        Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        },
        InlineEdit::Auto,
    );
    let mut host = Host::new();
    // The host reports the text once, before the word starts. The session
    // knows what it wrote, so it does not need a report per key.
    session.event(SessionEvent::SurroundingText(Some(String::new())));
    for ch in "vieejt".chars() {
        assert!(host.key(&mut session, ch));
    }
    assert_eq!(host.text(), "việt");
}

#[test]
fn the_session_can_write_decomposed_text() {
    let mut session = Session::new(Options {
        method: Method::Telex,
        unicode: UnicodeForm::Nfd,
        ..Options::default()
    });
    session.set_capabilities(INLINE);
    let mut host = Host::new();
    for ch in "vieejt".chars() {
        host.key(&mut session, ch);
    }
    // `việt` in NFD: the dot below comes before the circumflex.
    assert_eq!(host.text(), "vie\u{0323}\u{0302}t");
}

#[test]
fn the_session_abandons_a_token_when_the_host_rewrites_the_text() {
    let mut session = session(
        Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        },
        InlineEdit::Auto,
    );
    let mut host = Host::new();
    for ch in "vie".chars() {
        host.key(&mut session, ch);
    }
    session.event(SessionEvent::SurroundingText(Some("vie".to_string())));
    // The application rewrote the document behind the session's back.
    session.event(SessionEvent::SurroundingText(Some("XY".to_string())));
    // The key would replace two characters, so the session must check first.
    let outcome = session.key('e');
    assert_eq!(outcome.status, Status::SurroundingMismatch);
    assert!(!outcome.consumed);
    assert_eq!(host.text(), "vie");
}
