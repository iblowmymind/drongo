//! Positions: where a file stands among its directory's children, as a
//! sequence of words compared word by word. A client lists a directory in
//! parts by asking for what stands past the last position it has, and puts
//! a file between two others by giving it a position between theirs, so
//! positions always grow in the order the directory lists its children.
//!
//! SDS keeps them so in its accelerator tables (NewPositionForEntry,
//! CheckPositionsInDir, GetMidPosition): a file keeps its position while it
//! fits between its neighbours', and else takes one halfway between them.

/// `firstPosition` and `lastPosition`: before and after every file. No file
/// has either; one given to a file asks for that end.
pub const FIRST: [u16; 1] = [0];
pub const LAST: [u16; 1] = [0xffff];
/// The most words a position has (SDS: "Position has reached its size
/// limit").
pub const MAX_WORDS: usize = 100;

/// A Position attribute's words; None for a null one.
pub fn words(value: &[u16]) -> Option<&[u16]> {
    let (&n, rest) = value.split_first()?;
    rest.get(..usize::from(n)).filter(|w| !w.is_empty())
}

/// The attribute's value for a position's words.
pub fn value(words: &[u16]) -> Vec<u16> {
    let mut v = vec![words.len() as u16];
    v.extend_from_slice(words);
    v
}

/// A position halfway between two (SDS GetMidPosition); None when there is
/// none of at most `MAX_WORDS` words.
pub fn between(after: &[u16], before: &[u16]) -> Option<Vec<u16>> {
    let mut mid = Vec::new();
    // Whether what is made so far is a prefix of `before`.
    let mut bounded = true;
    while mid.len() < MAX_WORDS {
        let lo = after.get(mid.len()).map_or(0, |&w| u32::from(w));
        let hi = if bounded { u32::from(*before.get(mid.len())?) } else { 0x10000 };
        match hi.checked_sub(lo)? {
            0 => mid.push(lo as u16),
            1 => {
                mid.push(lo as u16);
                bounded = false;
            }
            gap => {
                mid.push((lo + gap / 2) as u16);
                return Some(mid);
            }
        }
    }
    None
}

/// Positions for a directory's children, given in the order it lists them:
/// as many as can keep the ones they have, and the rest get new ones
/// between their neighbours'. None when every child keeps its own.
pub fn settle(have: &[Option<&[u16]>]) -> Option<Vec<Vec<u16>>> {
    let keep = longest_rise(have);
    if keep.len() == have.len() {
        return None;
    }
    let mut out = vec![Vec::new(); have.len()];
    let mut from = 0usize;
    let mut fits = true;
    for i in keep.into_iter().chain([have.len()]) {
        let before = have.get(i).copied().flatten().unwrap_or(&LAST);
        if let Some(own) = out.get_mut(i) {
            *own = before.to_vec();
        }
        let after = from.checked_sub(1).map_or(Vec::new(), |k| out[k].clone());
        fits &= fill(&mut out[from..i], &after, before);
        from = i + 1;
    }
    // No room somewhere: spread them all anew (SDS
    // AssignNewPositionsForTable).
    if !fits {
        fill(&mut out, &[], &LAST);
    }
    Some(out)
}

/// Spread `out` between two positions; false when there is no room.
fn fill(out: &mut [Vec<u16>], after: &[u16], before: &[u16]) -> bool {
    let middle = out.len() / 2;
    let (left, rest) = out.split_at_mut(middle);
    let Some((own, right)) = rest.split_first_mut() else { return true };
    let Some(mid) = between(after, before) else { return false };
    let done = fill(left, after, &mid) && fill(right, &mid, before);
    *own = mid;
    done
}

/// The indices of the longest run of positions that only grow, passing
/// over those out of order, null, or outside `FIRST` to `LAST`.
fn longest_rise(have: &[Option<&[u16]>]) -> Vec<usize> {
    // tails[k]: the last of the rise of k + 1 positions that ends lowest.
    let mut tails: Vec<(usize, &[u16])> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; have.len()];
    for (i, p) in have.iter().enumerate() {
        let Some(p) = p.filter(|p| *p > &FIRST[..] && *p < &LAST[..] && p.len() <= MAX_WORDS) else { continue };
        let k = tails.partition_point(|(_, t)| *t < p);
        previous[i] = k.checked_sub(1).map(|k| tails[k].0);
        match tails.get_mut(k) {
            Some(t) => *t = (i, p),
            None => tails.push((i, p)),
        }
    }
    let mut keep: Vec<usize> = std::iter::successors(tails.last().map(|t| t.0), |&i| previous[i]).collect();
    keep.reverse();
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_between_two_others_is_past_the_one_and_before_the_other() {
        assert_eq!(between(&[], &LAST), Some(vec![0x7fff]));
        assert_eq!(between(&[1], &LAST), Some(vec![0x8000]), "SDS MidPosWithEnd");
        assert_eq!(between(&[], &[0x4000]), Some(vec![0x2000]), "SDS MidPosWithStart");
        for (a, b) in [(&[5][..], &[6][..]), (&[5, 9], &[6]), (&[5], &[5, 8]), (&[5, 9], &[6, 3]), (&[], &[1]), (&[0xfffe], &LAST), (&[5], &[5, 0, 1])] {
            let m = between(a, b).unwrap();
            assert!(a < m.as_slice() && m.as_slice() < b, "{a:?} {m:?} {b:?}");
        }
        assert_eq!(between(&[5], &[5]), None);
        assert_eq!(between(&[5], &[5, 0]), None, "nothing fits before a zero word");
        assert_eq!(between(&[6], &[5]), None);
    }

    #[test]
    fn settling_keeps_what_is_in_order_and_places_the_rest_between_their_neighbours() {
        let rising = |v: &[Vec<u16>]| v.windows(2).all(|w| w[0] < w[1]);
        assert_eq!(settle(&[]), None);
        assert_eq!(settle(&[Some(&[3]), Some(&[9])]), None);
        let one = settle(&[Some(&[10]), None, Some(&[40]), Some(&[20]), Some(&[30])]).unwrap();
        assert!(rising(&one), "{one:?}");
        assert_eq!((&one[0][..], &one[3][..], &one[4][..]), (&[10][..], &[20][..], &[30][..]));
        let many = settle(&vec![None; 70_000]).unwrap();
        assert!(rising(&many) && many.iter().all(|p| p.len() <= 2 && p.as_slice() < &LAST[..]));
        let tight = settle(&[Some(&[5]), None, Some(&[5, 0])]).unwrap();
        assert!(rising(&tight), "no room, so all are spread anew: {tight:?}");
        let ends = settle(&[Some(&LAST), Some(&FIRST)]).unwrap();
        assert!(rising(&ends) && ends[0] != LAST && ends[1] != LAST, "no file has an end's own position");
    }

    #[test]
    fn a_position_value_cut_short_or_empty_is_no_position() {
        assert_eq!(words(&value(&[7, 8])), Some(&[7, 8][..]));
        assert_eq!((words(&[]), words(&[0]), words(&[3, 1])), (None, None, None));
    }
}
