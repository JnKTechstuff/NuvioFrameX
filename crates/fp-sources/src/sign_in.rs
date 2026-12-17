//! Keeps a wrong password from locking the account it is for. NAS boxes,
//! Windows and Jellyfin lock one after a few failed sign-ins, and a source
//! signs in for every folder, picture and file asked of it: once a password
//! is refused, none of them tries it again. Saving the sources starts them
//! afresh, and opening the source's first page tries once more.

use crate::error::{Error, Result};
use fp_core::sync::lock;
use std::sync::{Mutex, MutexGuard};

/// Refusals in a row that stop a password the server took before: a folder
/// of a web server can want another login than the rest.
const STRAY_REFUSALS: u8 = 3;

/// How one source's password has fared.
#[derive(Debug, Default)]
pub(crate) struct SignIn {
    state: Mutex<State>,
    /// Held by the one trying a password not taken yet, so that a wrong one
    /// is tried once, however many threads need it.
    turn: Mutex<()>,
}

#[derive(Clone, Copy, Debug, Default)]
struct State {
    accepted: bool,
    refusals: u8,
    stopped: bool,
}

impl SignIn {
    /// To be called before the password is sent to `server`, holding on to
    /// what it returns until the answer is known. An error once it has been
    /// refused.
    pub(crate) fn begin(&self, server: &str) -> Result<Option<MutexGuard<'_, ()>>> {
        let ready = || {
            let state = *lock(&self.state);
            if state.stopped {
                return Err(Error::SignInRefused(server.to_string()));
            }
            Ok(state.accepted)
        };
        if ready()? {
            return Ok(None);
        }
        let turn = lock(&self.turn);
        Ok((!ready()?).then_some(turn))
    }

    /// The server took the password.
    pub(crate) fn accepted(&self) {
        *lock(&self.state) = State {
            accepted: true,
            ..State::default()
        };
    }

    /// The server refused the password for one request; whether that stops
    /// it.
    pub(crate) fn refused(&self) -> bool {
        let mut state = lock(&self.state);
        state.refusals = state.refusals.saturating_add(1);
        state.stopped |= !state.accepted || state.refusals >= STRAY_REFUSALS;
        state.stopped
    }

    /// The server refused the password itself.
    pub(crate) fn stop(&self) {
        lock(&self.state).stopped = true;
    }

    /// The server ended a sign-in the password began: the next is a try of
    /// its own.
    pub(crate) fn expired(&self) {
        let mut state = lock(&self.state);
        state.accepted = false;
    }

    /// The viewer opens the source: a stopped password may be tried once.
    pub(crate) fn ask_again(&self) {
        let mut state = lock(&self.state);
        if state.stopped {
            *state = State::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_wrong_password_is_tried_once_by_however_many_threads() {
        let sign_in = SignIn::default();
        let tried = AtomicUsize::new(0);
        let ask = || {
            let turn = sign_in.begin("nas");
            if let Ok(turn) = &turn {
                assert!(turn.is_some());
                tried.fetch_add(1, Ordering::Relaxed);
                assert!(sign_in.refused());
            }
        };
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(ask);
            }
        });
        assert_eq!(tried.load(Ordering::Relaxed), 1);
        assert!(matches!(
            sign_in.begin("nas"),
            Err(Error::SignInRefused(server)) if server == "nas"
        ));
        sign_in.ask_again();
        ask();
        ask();
        assert_eq!(tried.load(Ordering::Relaxed), 2, "once more when opened");
    }

    #[test]
    fn a_password_taken_before_survives_a_stray_refusal() {
        let sign_in = SignIn::default();
        drop(sign_in.begin("nas").unwrap());
        sign_in.accepted();
        assert!(sign_in.begin("nas").unwrap().is_none(), "no more turns");
        assert!(!sign_in.refused() && !sign_in.refused());
        sign_in.accepted();
        assert!(!sign_in.refused() && !sign_in.refused());
        assert!(sign_in.refused(), "changed on the server");
        assert!(sign_in.begin("nas").is_err());
    }
}
