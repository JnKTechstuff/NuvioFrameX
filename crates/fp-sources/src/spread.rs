//! Spreads a playing file's overlapping reads over several connections. Over
//! the Frame's Wi-Fi one connection fills only part of the link, less of it
//! while 8K plays: an SMB share then gave 32 MB/s on one, and 42 on four.

use crate::error::Result;
use fp_core::sync::lock;
use std::sync::Mutex;

/// Connections of its own a playing file may open beside its source's, with
/// parallel downloads on.
pub(crate) const EXTRA_CONNECTIONS: usize = 3;

pub(crate) struct Spread<C> {
    state: Mutex<State<C>>,
    /// Connections of its own the file may open beside its source's.
    most: usize,
}

struct State<C> {
    /// Reads on the source's connection now.
    on_main: usize,
    idle: Vec<C>,
    /// This file's own connections, idle or reading.
    own: usize,
    /// The server won't have more of them.
    refused: bool,
}

impl<C> Spread<C> {
    pub(crate) fn new(most: usize) -> Spread<C> {
        Spread {
            most,
            state: Mutex::new(State {
                on_main: 0,
                idle: Vec::new(),
                own: 0,
                refused: false,
            }),
        }
    }

    /// Runs one read with `on_main`, on the source's connection, or while
    /// that has one, with `on_own` on a connection `open` made for this file.
    /// Where `open` or `on_own` fails, `on_main` reads it after all.
    pub(crate) fn read<T>(
        &self,
        open: impl FnOnce() -> Result<C>,
        on_own: impl FnOnce(&C) -> Result<T>,
        on_main: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if let Some((connection, new)) = self.own(open) {
            match on_own(&connection) {
                Ok(data) => {
                    lock(&self.state).idle.push(connection);
                    return Ok(data);
                }
                Err(e) => {
                    log::info!("a file's own connection failed: {e}");
                    let mut st = lock(&self.state);
                    st.own -= 1;
                    // One that never worked isn't worth another try; one
                    // that did may only have been idle for too long.
                    st.refused |= new;
                    st.on_main += 1;
                }
            }
        }
        let data = on_main();
        lock(&self.state).on_main -= 1;
        data
    }

    /// A connection of the file's own for a read, and whether it is new;
    /// `None`, with the read counted there, for the source's.
    fn own(&self, open: impl FnOnce() -> Result<C>) -> Option<(C, bool)> {
        {
            let mut st = lock(&self.state);
            if st.on_main > 0
                && let Some(connection) = st.idle.pop()
            {
                return Some((connection, false));
            }
            if st.on_main == 0 || st.refused || st.own == self.most {
                st.on_main += 1;
                return None;
            }
            st.own += 1;
        }
        match open() {
            Ok(connection) => Some((connection, true)),
            Err(e) => {
                log::info!("no connection of a file's own: {e}");
                let mut st = lock(&self.state);
                st.own -= 1;
                st.refused = true;
                st.on_main += 1;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use std::cell::Cell;

    /// Reads while `depth` others run, the innermost first to end, and
    /// returns where each was read: 0 the source's connection, else the
    /// file's own by number.
    fn overlap(s: &Spread<u32>, depth: u32, opened: &Cell<u32>) -> Vec<u32> {
        let places = std::cell::RefCell::new(Vec::new());
        let inner = |at: u32| {
            places.borrow_mut().push(at);
            if depth > 0 {
                places.borrow_mut().extend(overlap(s, depth - 1, opened));
            }
            Ok(())
        };
        let open = || {
            opened.set(opened.get() + 1);
            Ok(opened.get())
        };
        s.read(open, |c| inner(*c), || inner(0)).unwrap();
        places.into_inner()
    }

    fn settled(s: &Spread<u32>) {
        let st = lock(&s.state);
        assert_eq!((st.on_main, st.idle.len()), (0, st.own));
    }

    #[test]
    fn reads_one_at_a_time_stay_on_the_sources_connection() {
        let (s, opened) = (Spread::new(3), Cell::new(0));
        for _ in 0..100 {
            assert_eq!(overlap(&s, 0, &opened), [0]);
        }
        assert_eq!(opened.get(), 0);
        settled(&s);
    }

    #[test]
    fn overlapping_reads_get_up_to_three_connections_and_keep_them() {
        let (s, opened) = (Spread::new(3), Cell::new(0));
        assert_eq!(overlap(&s, 3, &opened), [0, 1, 2, 3]);
        for _ in 0..10 {
            let mut places = overlap(&s, 3, &opened);
            places.sort_unstable();
            assert_eq!(places, [0, 1, 2, 3]);
        }
        // More reads than connections: the rest share the source's.
        let shared = overlap(&s, 5, &opened);
        assert_eq!(shared.iter().filter(|p| **p == 0).count(), 3, "{shared:?}");
        assert_eq!(opened.get(), 3);
        settled(&s);
    }

    fn failed<T>() -> Result<T> {
        Err(Error::Smb("no".into()))
    }

    #[test]
    fn with_none_of_its_own_every_read_is_on_the_sources_connection() {
        let (s, opened) = (Spread::new(0), Cell::new(0));
        assert_eq!(overlap(&s, 3, &opened), [0, 0, 0, 0]);
        assert_eq!(opened.get(), 0);
        settled(&s);
    }

    #[test]
    fn a_refused_connection_leaves_every_read_on_the_sources() {
        let s: Spread<u32> = Spread::new(3);
        let tries = Cell::new(0);
        for _ in 0..5 {
            let refuse = || {
                tries.set(tries.get() + 1);
                failed()
            };
            let outer = s.read(
                || unreachable!("the source's is free"),
                |_| unreachable!(),
                || s.read(refuse, |_| unreachable!(), || Ok(7)),
            );
            assert_eq!(outer.unwrap(), 7);
        }
        assert_eq!(tries.get(), 1, "asked for once");
        settled(&s);
    }

    #[test]
    fn a_read_whose_connection_drops_is_read_on_the_sources() {
        let (s, opened) = (Spread::new(3), Cell::new(0));
        overlap(&s, 1, &opened);
        // It worked before, as after a long pause: replaced.
        let dropped = s.read(
            || unreachable!(),
            |_| unreachable!(),
            || s.read(|| unreachable!("one is idle"), |_| failed(), || Ok(7)),
        );
        assert_eq!(dropped.unwrap(), 7);
        assert_eq!(overlap(&s, 1, &opened), [0, 2]);
        // New ones that never work aren't.
        let s: Spread<u32> = Spread::new(3);
        let never = s.read(
            || unreachable!(),
            |_| unreachable!(),
            || s.read(|| Ok(1), |_| failed(), || Ok(7)),
        );
        assert_eq!(never.unwrap(), 7);
        assert_eq!(overlap(&s, 1, &opened), [0, 0]);
        settled(&s);
    }

    #[test]
    fn a_read_that_fails_on_the_sources_connection_fails() {
        let s: Spread<u32> = Spread::new(3);
        let r: Result<u32> = s.read(|| unreachable!(), |_| unreachable!(), failed);
        assert!(r.is_err());
        settled(&s);
    }
}
