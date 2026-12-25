//! H.264 scaling lists (7.3.2.1.1.1, 7.4.2.1.1.1): read as coded, worked out
//! with their fall-back rules, and written out in full.

use super::Bad;
use super::bits::{Reader, Writer};

/// Each list's delta_scale codes as read, None for a list left out.
pub(crate) type Coded = Vec<Option<Vec<i32>>>;
/// The lists in force, in coded (zig-zag) order: six 4x4, then the 8x8 ones.
pub(super) type Lists = Vec<Vec<u8>>;

const INTRA_4X4: [u8; 16] = [
    6, 13, 13, 20, 20, 20, 28, 28, 28, 28, 32, 32, 32, 37, 37, 42,
];
const INTER_4X4: [u8; 16] = [
    10, 14, 14, 20, 20, 20, 24, 24, 24, 24, 27, 27, 27, 30, 30, 34,
];
const INTRA_8X8: [u8; 64] = [
    6, 10, 10, 13, 11, 13, 16, 16, 16, 16, 18, 18, 18, 18, 18, 23, 23, 23, 23, 23, 23, 25, 25, 25,
    25, 25, 25, 25, 27, 27, 27, 27, 27, 27, 27, 27, 29, 29, 29, 29, 29, 29, 29, 31, 31, 31, 31, 31,
    31, 33, 33, 33, 33, 33, 36, 36, 36, 36, 38, 38, 38, 40, 40, 42,
];
const INTER_8X8: [u8; 64] = [
    9, 13, 13, 15, 13, 15, 17, 17, 17, 17, 19, 19, 19, 19, 19, 21, 21, 21, 21, 21, 21, 22, 22, 22,
    22, 22, 22, 22, 24, 24, 24, 24, 24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 27, 27, 27, 27, 27,
    27, 28, 28, 28, 28, 28, 30, 30, 30, 30, 32, 32, 32, 33, 33, 35,
];

fn size(i: usize) -> usize {
    if i < 6 { 16 } else { 64 }
}

fn default(i: usize) -> Vec<u8> {
    match i {
        0..=2 => INTRA_4X4.to_vec(),
        3..=5 => INTER_4X4.to_vec(),
        _ if i.is_multiple_of(2) => INTRA_8X8.to_vec(),
        _ => INTER_8X8.to_vec(),
    }
}

/// `count` lists, each after its present flag.
pub(super) fn read(r: &mut Reader, count: usize) -> Result<Coded, Bad> {
    (0..count)
        .map(|i| {
            Ok(if r.flag()? {
                Some(read_list(r, size(i))?)
            } else {
                None
            })
        })
        .collect()
}

fn read_list(r: &mut Reader, size: usize) -> Result<Vec<i32>, Bad> {
    let mut codes = Vec::new();
    let mut last = 8;
    while codes.len() < size {
        let delta = r.se()?;
        codes.push(delta);
        last = next_scale(last, delta);
        if last == 0 {
            break;
        }
    }
    Ok(codes)
}

fn next_scale(last: i32, delta: i32) -> i32 {
    last.wrapping_add(delta).rem_euclid(256)
}

/// The values a list's codes stand for: a scale of 0 repeats the one before
/// to the end, or asks for the default list (None) when it comes first.
fn values(codes: &[i32], size: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut last = 8;
    for &delta in codes {
        last = next_scale(last, delta);
        if last == 0 {
            break;
        }
        out.push(last as u8);
    }
    let &end = out.last()?;
    out.resize(size, end);
    Some(out)
}

/// The lists `coded` puts in force, those left out by fall-back rule set B
/// from the `sequence`'s, or A without them (Table 7-2).
fn resolve(coded: &Coded, sequence: Option<&Lists>) -> Lists {
    let mut out: Lists = Vec::with_capacity(coded.len());
    for (i, codes) in coded.iter().enumerate() {
        let list = match (codes, i) {
            (Some(c), _) => values(c, size(i)).unwrap_or_else(|| default(i)),
            (None, 0 | 3 | 6 | 7) => sequence.map_or_else(|| default(i), |s| s[i].clone()),
            (None, 1 | 2 | 4 | 5) => out[i - 1].clone(),
            (None, _) => out[i - 2].clone(),
        };
        out.push(list);
    }
    out
}

/// The first `count` lists in force for pictures of a PPS with the lists
/// `picture`, whose SPS has the lists `sequence`.
pub(super) fn in_force(sequence: Option<&Coded>, picture: Option<&Coded>, count: usize) -> Lists {
    let sequence = sequence.map(|s| resolve(s, None));
    let mut lists = match (picture, sequence) {
        (Some(p), s) => resolve(p, s.as_ref()),
        (None, Some(s)) => s,
        (None, None) => (0..count).map(|i| vec![16; size(i)]).collect(),
    };
    lists.truncate(count);
    lists
}

/// Every list written out, present flag first.
pub(super) fn write(w: &mut Writer, lists: &Lists) {
    for list in lists {
        w.flag(true);
        let mut last = 8;
        let mut code = |w: &mut Writer, scale: u8| {
            // delta_scale is -128..127; scales count modulo 256.
            w.se((i32::from(scale) - last + 128).rem_euclid(256) - 128);
            last = i32::from(scale);
        };
        let end = list.last().copied().unwrap_or(16);
        let varied = list.iter().rposition(|&v| v != end).map_or(1, |i| i + 2);
        for &v in &list[..varied.min(list.len())] {
            code(w, v);
        }
        if varied < list.len() {
            code(w, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_back(lists: &Lists) -> Coded {
        let mut w = Writer::new();
        write(&mut w, lists);
        w.trailing();
        read(&mut Reader::new(&w.into_bytes(), 0), lists.len()).unwrap()
    }

    #[test]
    fn lists_written_out_read_back_the_same() {
        let mut lists: Lists = (0..8).map(default).collect();
        lists[0] = vec![16; 16];
        lists[1] = (0..16).map(|i| if i % 2 == 0 { 1 } else { 255 }).collect();
        lists[7] = vec![200; 64];
        lists[7][63] = 3;
        assert_eq!(in_force(None, Some(&read_back(&lists)), 8), lists);
        // Over any sequence's lists: nothing is left to fall back on.
        let other = read_back(&(0..8).map(|i| vec![9; size(i)]).collect());
        assert_eq!(in_force(Some(&other), Some(&read_back(&lists)), 8), lists);
    }

    #[test]
    fn lists_left_out_fall_back_as_table_7_2_has_it() {
        assert_eq!(in_force(None, None, 6), vec![vec![16; 16]; 6]);
        let none: Coded = vec![None; 8];
        let defaults: Lists = (0..8).map(default).collect();
        assert_eq!(in_force(Some(&none), None, 8), defaults);
        // A list starting with a scale of 0 is the default one.
        let mut sequence: Coded = none.clone();
        sequence[3] = Some(vec![-8]);
        assert_eq!(in_force(Some(&sequence), None, 8), defaults);
        // The picture's go to the sequence's (4x4 inter, set here), and Cb
        // and Cr to the list before.
        sequence[3] = Some(vec![4, -12]);
        let mut picture = none;
        picture[0] = Some(vec![2, -10]);
        let lists = in_force(Some(&sequence), Some(&picture), 8);
        assert_eq!(lists[..3], vec![vec![10; 16]; 3]);
        assert_eq!(lists[3..6], vec![vec![12; 16]; 3]);
        assert_eq!(lists[6..], defaults[6..]);
    }
}
