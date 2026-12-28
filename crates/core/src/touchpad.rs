//! The touchpad gestures of Windows that belong to Smooth. Windows recognises them itself and tells nobody, but it can
//! press a key for a gesture. So those that have a counterpart here are set to keys that the keyboard hook waits for.
use crate::Rect;
use serde::{Deserialize, Serialize};

/// F21 to F24: hardly any keyboard has them, and Windows takes no key without a place on one.
pub const SEARCH: u16 = 0x84;
pub const NOTES: u16 = 0x85;
pub const BACK: u16 = 0x86;
pub const NEXT: u16 = 0x87;

/// How many values Windows keeps for one number of fingers.
const EACH: usize = 12;
pub const COUNT: usize = 2 * EACH;
/// The name of each value in the registry, and its number in the memory of Explorer. In this order the code below counts:
/// the tap, what it does if that is chosen freely, and its keys; the set of swipes, and what each does, with its keys.
/// Explorer has another order for four fingers than for three.
pub const VALUES: [(&str, u32); COUNT] = [
    ("ThreeFingerTapEnabled", 0x0F),
    ("CustomThreeFingerTap", 0x24),
    ("CustomThreeFingerTapKeyParams", 0x25),
    ("ThreeFingerSlideEnabled", 0x11),
    ("ThreeFingerLeft", 0x14),
    ("ThreeFingerLeftKeyParams", 0x15),
    ("ThreeFingerUp", 0x16),
    ("ThreeFingerUpKeyParams", 0x17),
    ("ThreeFingerRight", 0x18),
    ("ThreeFingerRightKeyParams", 0x19),
    ("ThreeFingerDown", 0x1A),
    ("ThreeFingerDownKeyParams", 0x1B),
    ("FourFingerTapEnabled", 0x10),
    ("CustomFourFingerTap", 0x26),
    ("CustomFourFingerTapKeyParams", 0x27),
    ("FourFingerSlideEnabled", 0x12),
    ("FourFingerLeft", 0x1C),
    ("FourFingerLeftKeyParams", 0x1D),
    ("FourFingerUp", 0x20),
    ("FourFingerUpKeyParams", 0x21),
    ("FourFingerRight", 0x1E),
    ("FourFingerRightKeyParams", 0x1F),
    ("FourFingerDown", 0x22),
    ("FourFingerDownKeyParams", 0x23),
];
/// `None`: not there, or not ours.
pub type Values = [Option<u32>; COUNT];

const TAP: usize = 0;
const SWIPES: usize = 3;
const DIRECTIONS: [usize; 4] = [4, 6, 8, 10];

/// Chosen freely: the values after this one say what. For a swipe also: a key.
const CUSTOM: u32 = 0xFFFF;
const TAP_SEARCH: u32 = 1;
const TAP_NOTES: u32 = 2;
const TAP_KEY: u32 = 7;
const SWITCH_APPS: u32 = 1;
const TASK_VIEW: u32 = 2;
const DESKTOP: u32 = 3;
const SWITCH_DESKTOPS: u32 = 4;

/// What Smooth answers. A gesture goes with the shortcut for the same thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Want {
    pub search: bool,
    pub notes: bool,
    pub switch: bool,
}

/// What Windows has to be told, given what it goes by now. All `None` when no gesture is ours.
pub fn plan(now: &[u32; COUNT], want: Want) -> Values {
    let mut out = Values::default();
    for f in [0, EACH] {
        let key = match if now[f + TAP] == CUSTOM { now[f + TAP + 1] } else { now[f + TAP] } {
            TAP_SEARCH if want.search => Some(SEARCH),
            TAP_NOTES if want.notes => Some(NOTES),
            _ => None,
        };
        if let Some(k) = key {
            out[f + TAP] = Some(CUSTOM);
            out[f + TAP + 1] = Some(TAP_KEY);
            out[f + TAP + 2] = Some(press(k));
        }
        let does = match now[f + SWIPES] {
            1 => [SWITCH_APPS, TASK_VIEW, SWITCH_APPS, DESKTOP],
            2 => [SWITCH_DESKTOPS, TASK_VIEW, SWITCH_DESKTOPS, DESKTOP],
            CUSTOM => DIRECTIONS.map(|d| now[f + d]),
            _ => continue,
        };
        if want.switch && does.contains(&SWITCH_APPS) {
            out[f + SWIPES] = Some(CUSTOM);
            for (i, d) in DIRECTIONS.into_iter().enumerate() {
                let ours = does[i] == SWITCH_APPS;
                out[f + d] = Some(if ours { CUSTOM } else { does[i] });
                if ours {
                    out[f + d + 1] = Some(press(if i == 0 { BACK } else { NEXT }));
                }
            }
        }
    }
    out
}
/// The key is in the upper half, what is held with it in the lower.
fn press(key: u16) -> u32 {
    (key as u32) << 16
}

/// What was there before us. It is written down before anything is changed, so that it can always be put back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub user: Values,
    pub ours: Values,
}
impl Saved {
    /// What the user wants, going by what is there now. Whatever is neither from us nor from before was chosen in the
    /// settings of Windows in the meantime, and stays.
    pub fn back(&self, now: &Values) -> Values {
        let mut out: Values = std::array::from_fn(|i| if self.ours[i].is_some() && now[i] == self.ours[i] { self.user[i] } else { now[i] });
        for f in [0, EACH] {
            for (set, parts) in [(f + TAP, f + TAP + 1..f + SWIPES), (f + SWIPES, f + SWIPES + 1..f + EACH)] {
                let chosen = parts.clone().any(|i| self.ours[i].is_some() && now[i] != self.ours[i] && now[i] != self.user[i]);
                if chosen && self.ours[set].is_some() && now[set] == self.ours[set] && self.user[set] != Some(CUSTOM) {
                    // One part of a ready-made set was changed. To Windows it already was a free choice, so only the part tells.
                    // The others go on doing what they did in that set.
                    out[set] = Some(CUSTOM);
                    for d in DIRECTIONS.map(|d| f + d).into_iter().filter(|d| parts.contains(d) && now[*d] == self.ours[*d]) {
                        out[d] = if self.ours[d] == Some(CUSTOM) { Some(SWITCH_APPS) } else { self.ours[d] };
                    }
                }
            }
        }
        out
    }
}

/// How far the fingers go for the next column and the next row, in millimetres. Measured against Windows' own switcher on
/// a precision touchpad: with these, a pointer that starts in the middle of the chosen window picks the same windows as
/// Windows did for more than nine moves in ten.
const COLUMN: f32 = 6.2;
const ROW: f32 = 5.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// The fingers went this far, right and down, in millimetres.
    By(f32, f32),
    Lift,
}

/// Follows a swipe after Windows has recognised it.
#[derive(Debug, Default)]
pub struct Swipe {
    /// Contacts still to come. Some touchpads report all fingers at once, others one by one.
    missing: u32,
    down: u32,
    sum: (f32, f32),
    /// How many there were last, and the middle between them.
    last: (u32, f32, f32),
    /// How many there were the time before. A thumb that has just come down still presses harder once more and pulls the
    /// middle along; one that has gone leaves the fingers where they are.
    before: u32,
}
impl Swipe {
    /// One report: how many contacts it begins with, 0 when it goes on with the last one, and for each whether it touches,
    /// how far to the right it is and how far down, in millimetres.
    pub fn report(&mut self, count: u32, contacts: impl IntoIterator<Item = (bool, f32, f32)>) -> Option<Move> {
        if count > 0 {
            (self.missing, self.down, self.sum) = (count, 0, (0.0, 0.0));
        }
        if self.missing == 0 {
            // Came in halfway.
            return None;
        }
        for (touches, x, y) in contacts.into_iter().take(self.missing as usize) {
            self.missing -= 1;
            if touches {
                self.down += 1;
                self.sum.0 += x;
                self.sum.1 += y;
            }
        }
        if self.missing > 0 {
            return None;
        }
        if self.down == 0 {
            return Some(Move::Lift);
        }
        let (x, y) = (self.sum.0 / self.down as f32, self.sum.1 / self.down as f32);
        // With a thumb more or a finger less the middle is somewhere else, and nobody has moved.
        let (fingers, bx, by) = std::mem::replace(&mut self.last, (self.down, x, y));
        let was = std::mem::replace(&mut self.before, fingers);
        let settled = was == 0 || was >= fingers;
        (fingers == self.down && settled && fingers >= 3 && (x, y) != (bx, by)).then_some(Move::By(x - bx, y - by))
    }
}

/// A place over the windows of the switcher that the fingers move, the way Windows does it: a column or a row for so many
/// millimetres, both at once, and no further than the edge. The window under it is the chosen one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    x: f32,
    y: f32,
}
impl Pointer {
    /// In the middle of window `at`.
    pub fn new(tiles: &[Rect], at: usize) -> Option<Pointer> {
        let t = tiles.get(at)?;
        Some(Pointer { x: t.cx(), y: t.y + t.h / 2.0 })
    }
    /// Move by what the fingers did, and say which window is under it now.
    pub fn by(&mut self, tiles: &[Rect], dx: f32, dy: f32) -> Option<usize> {
        let first = tiles.first()?;
        // A column is from one window to the next in the first row, a row from the first row to the second.
        let column = tiles.get(1).filter(|t| (t.y - first.y).abs() < 1.0).map_or(first.w, |t| t.cx() - first.cx());
        let row = tiles.iter().find(|t| t.y - first.y >= 1.0).map_or(first.h, |t| t.y - first.y);
        let (left, right) = tiles.iter().fold((f32::MAX, f32::MIN), |(l, r), t| (l.min(t.x), r.max(t.x + t.w)));
        let (top, bottom) = tiles.iter().fold((f32::MAX, f32::MIN), |(u, d), t| (u.min(t.y), d.max(t.y + t.h)));
        self.x = (self.x + dx / COLUMN * column).clamp(left, right - 0.5);
        self.y = (self.y + dy / ROW * row).clamp(top, bottom - 0.5);
        self.over(tiles)
    }
    /// The window under it.
    pub fn over(&self, tiles: &[Rect]) -> Option<usize> {
        let (x, y) = (self.x, self.y);
        // In a gap, or beside a short row: the nearest window in the row it is in, then across.
        let gap = |from: f32, to: f32, v: f32| (from - v).max(v - to).max(0.0);
        let away = |t: &Rect| (gap(t.y, t.y + t.h, y), gap(t.x, t.x + t.w, x));
        (0..tiles.len()).min_by(|a, b| away(&tiles[*a]).partial_cmp(&away(&tiles[*b])).unwrap_or(std::cmp::Ordering::Equal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: Want = Want { search: true, notes: true, switch: true };
    /// What Explorer goes by when nothing was ever chosen.
    const FRESH: [u32; COUNT] = [1, 1, 0, 1, 1, 0, 2, 0, 1, 0, 3, 0, 2, 2, 0, 2, 4, 0, 2, 0, 4, 0, 3, 0];
    fn with(changes: &[(usize, u32)]) -> [u32; COUNT] {
        let mut v = FRESH;
        changes.iter().for_each(|(i, x)| v[*i] = *x);
        v
    }
    /// The registry after we have written to it.
    fn written(user: &Values, ours: &Values) -> Values {
        std::array::from_fn(|i| ours[i].or(user[i]))
    }

    #[test]
    fn the_gestures_windows_comes_with() {
        let p = plan(&FRESH, ALL);
        assert_eq!(p[..3], [Some(CUSTOM), Some(TAP_KEY), Some(0x84_0000)]);
        assert_eq!(p[3..12], [Some(CUSTOM), Some(CUSTOM), Some(0x86_0000), Some(TASK_VIEW), None, Some(CUSTOM), Some(0x87_0000), Some(DESKTOP), None]);
        assert_eq!(p[12..15], [Some(CUSTOM), Some(TAP_KEY), Some(0x85_0000)]);
        assert_eq!(p[15..], [None; 9], "desktops stay with Windows");
    }
    #[test]
    fn what_is_not_ours_stays() {
        assert_eq!(plan(&FRESH, Want::default()), Values::default());
        // Play and pause, the middle button, sound, nothing.
        assert_eq!(plan(&with(&[(0, 3), (3, 3), (12, 4), (15, 0)]), ALL), Values::default());
        let p = plan(&FRESH, Want { notes: true, ..Want::default() });
        assert_eq!((p[0], p[3], p[12]), (None, None, Some(CUSTOM)));
    }
    #[test]
    fn free_choices() {
        // Up switches apps, left presses a key of the user's.
        let p = plan(&with(&[(0, CUSTOM), (1, TAP_NOTES), (3, CUSTOM), (4, CUSTOM), (5, 0x41_0001), (6, 1), (8, 12)]), ALL);
        assert_eq!(p[2], Some(0x85_0000));
        assert_eq!(p[4..10], [Some(CUSTOM), None, Some(CUSTOM), Some(0x87_0000), Some(12), None]);
        assert_eq!(plan(&with(&[(0, CUSTOM), (1, TAP_KEY), (3, CUSTOM), (4, 4), (8, 4), (12, 0)]), ALL), Values::default());
    }
    #[test]
    fn everything_comes_back() {
        let mut user = Values::default();
        (user[0], user[7]) = (Some(2), Some(0x9_0010));
        let s = Saved { user, ours: plan(&with(&[(0, 2)]), ALL) };
        assert_eq!(s.back(&written(&user, &s.ours)), user);
        assert_eq!(s.back(&user), user);
        // Ended in the middle of writing.
        for n in 0..COUNT {
            let half = std::array::from_fn(|i| if i < n { s.ours[i].or(user[i]) } else { user[i] });
            assert_eq!(s.back(&half), user, "after {n}");
        }
    }
    #[test]
    fn what_was_chosen_in_the_meantime_stays() {
        let user = Values::default();
        let s = Saved { user, ours: plan(&FRESH, ALL) };
        let mut now = written(&user, &s.ours);
        (now[0], now[3]) = (Some(3), Some(2));
        let mut want = user;
        (want[0], want[3]) = (Some(3), Some(2));
        assert_eq!(s.back(&now), want);
        // Only one direction, and only what the tap does.
        let mut now = written(&user, &s.ours);
        (now[10], now[13]) = (Some(13), Some(4));
        let back = s.back(&now);
        assert_eq!(back[3..12], [Some(CUSTOM), Some(SWITCH_APPS), None, Some(TASK_VIEW), None, Some(SWITCH_APPS), None, Some(13), None]);
        assert_eq!(back[12..15], [Some(CUSTOM), Some(4), None]);
        assert_eq!(back[..3], [None; 3]);
    }

    fn all(s: &mut Swipe, x: f32) -> Option<Move> {
        s.report(3, [(true, x - 10.0, 50.0), (true, x, 50.0), (true, x + 10.0, 50.0), (true, 90.0, 50.0)])
    }
    #[test]
    fn a_swipe_says_how_far_the_fingers_went() {
        let mut s = Swipe::default();
        assert_eq!(all(&mut s, 40.0), None);
        assert_eq!(all(&mut s, 42.5), Some(Move::By(2.5, 0.0)));
        assert_eq!(all(&mut s, 42.5), None, "nobody moved");
        assert_eq!(all(&mut s, 40.0), Some(Move::By(-2.5, 0.0)));
        // The fingers leave one after the other.
        assert_eq!(s.report(3, [(true, 30.0, 50.0), (true, 40.0, 50.0), (false, 50.0, 50.0)]), None);
        assert_eq!(s.report(1, [(true, 10.0, 50.0)]), None);
        assert_eq!(s.report(1, [(false, 10.0, 50.0)]), Some(Move::Lift));
    }
    /// The middle of the fingers on a real touchpad, where a thumb came down for a while.
    #[test]
    fn a_thumb_that_comes_and_goes() {
        let mut s = Swipe::default();
        let recorded = [(3, 45.2), (4, 58.1), (4, 48.7), (4, 46.6), (4, 48.1), (3, 31.9), (3, 37.7), (3, 43.6), (3, 50.6), (3, 53.9), (3, 47.7), (3, 40.5), (4, 52.7), (4, 47.3)];
        let moved: Vec<f32> =
            recorded.into_iter().filter_map(|(n, x)| s.report(n, vec![(true, x, 50.0); n as usize])).map(|m| if let Move::By(dx, _) = m { (dx * 10.0).round() / 10.0 } else { 0.0 }).collect();
        // Neither the thumb coming down and pressing harder nor it going away moves anything; the fingers in between do.
        assert_eq!(moved, [-2.1, 1.5, 5.8, 5.9, 7.0, 3.3, -6.2, -7.2]);
    }
    #[test]
    fn fingers_that_are_reported_one_by_one() {
        let mut s = Swipe::default();
        assert_eq!(s.report(0, [(true, 90.0, 50.0)]), None, "came in halfway");
        let mut frame = |x: f32, touches: bool| {
            assert_eq!(s.report(3, [(touches, x - 10.0, 50.0)]), None);
            assert_eq!(s.report(0, [(touches, x, 50.0)]), None);
            s.report(0, [(touches, x + 10.0, 50.0)])
        };
        assert_eq!(frame(60.0, true), None);
        assert_eq!(frame(45.0, true), Some(Move::By(-15.0, 0.0)));
        assert_eq!(frame(45.0, false), Some(Move::Lift));
    }

    /// Two rows of four, as the switcher lays them out.
    fn grid() -> Vec<Rect> {
        (0..8).map(|i| crate::rect(20.0 + (i % 4) as f32 * 330.0, 20.0 + (i / 4) as f32 * 238.0, 310.0, 218.0)).collect()
    }
    #[test]
    fn the_pointer_goes_a_window_for_each_column_or_row_of_finger() {
        let t = grid();
        let mut p = Pointer::new(&t, 1).unwrap();
        assert_eq!(p.by(&t, 3.0, 0.0), Some(1), "half a column is not the next one yet");
        assert_eq!(p.by(&t, 3.2, 0.0), Some(2));
        assert_eq!(p.by(&t, 0.0, 5.2), Some(6));
        assert_eq!(p.by(&t, -6.2, -5.2), Some(1), "both at once");
    }
    #[test]
    fn the_pointer_stops_at_the_edge_and_comes_straight_back() {
        let t = grid();
        let mut p = Pointer::new(&t, 1).unwrap();
        assert_eq!(p.by(&t, 100.0, 0.0), Some(3));
        assert_eq!(p.by(&t, 0.0, 100.0), Some(7));
        // However far it went over, the way back starts at once.
        assert_eq!(p.by(&t, -6.2, 0.0), Some(6));
        assert_eq!(p.by(&t, -100.0, -100.0), Some(0));
    }
    #[test]
    fn the_pointer_knows_when_another_window_was_chosen() {
        let t = grid();
        let mut p = Pointer::new(&t, 1).unwrap();
        assert_eq!(p.over(&t), Some(1));
        assert_eq!(p.by(&t, 6.2, 5.2), Some(6));
        assert_eq!(p.over(&t), Some(6), "still there with the next report");
        // Fewer windows after typing: it is over another one than before.
        assert_ne!(p.over(&t[..3]), Some(0));
        assert_eq!(p.over(&[]), None);
    }
    #[test]
    fn a_short_last_row_is_reached_from_above() {
        // Four above, two in the middle below.
        let mut t = grid();
        t.truncate(6);
        t[4].x = 350.0;
        t[5].x = 680.0;
        let mut p = Pointer::new(&t, 0).unwrap();
        assert_eq!(p.by(&t, 0.0, 5.2), Some(4), "the nearest below");
        let mut p = Pointer::new(&t, 3).unwrap();
        assert_eq!(p.by(&t, 0.0, 5.2), Some(5));
    }
}
