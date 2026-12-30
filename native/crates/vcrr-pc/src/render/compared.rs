//! What two programs made of the same inputs, compared texel by texel ([`super::recorder::prove`]).
//!
//! Three results lie side by side: the title's program's, the same program's again, and ours. Where the first two differ the order in which threads
//! ran shows (what they add to a list, which of them wrote last), and ours cannot be held to more than that. Differences are counted in **steps**
//! of the format they are stored in, so that rounding is told from a fault: ours computes in another order here and there, and the last bits
//! of a number of 16 bits say nothing.
use std::fmt;

/// How the numbers of a texel are stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Texels {
    /// So many numbers of 32 bits.
    Floats(usize),
    /// Of 16 bits.
    Halves(usize),
    /// 11, 11 and 10 bits.
    Small,
    /// Three of nine bits with one exponent.
    Shared,
    /// Parts of one: so many, of so many bytes, with a sign or not.
    Parts(usize, usize, bool),
    /// 10, 10, 10 and 2 bits, parts of one.
    Tens,
    /// Whole numbers: so many, of so many bytes.
    Whole(usize, usize),
    /// A word nobody says anything of: numbers of 32 bits as a rule, or whole ones.
    Word,
}

/// The value of a number in `bits` bits with five for the exponent (the lowest bits are the fraction), without a sign.
fn small(v: u32, fraction: u32) -> f32 {
    let (e, m) = (v >> fraction & 31, v & ((1 << fraction) - 1));
    let whole = (1u32 << fraction) as f32;
    match e {
        0 => m as f32 / whole * 2f32.powi(-14),
        31 => if m == 0 { f32::INFINITY } else { f32::NAN },
        _ => (1.0 + m as f32 / whole) * 2f32.powi(e as i32 - 15),
    }
}

fn half(v: u16) -> f32 {
    let x = small(u32::from(v & 0x7fff), 10);
    if v >> 15 != 0 { -x } else { x }
}

/// Where a number of 32 bits stands among all of them, in steps as wide as those of one of 16 bits.
fn standing(bits: u32) -> f64 {
    let at = f64::from(bits & 0x7fff_ffff) / 8192.0;
    if bits >> 31 != 0 { -at } else { at }
}

/// Beyond where any number stands: what whole numbers in words nobody says anything of are told by.
const WHOLE: f64 = 1e9;

/// One number of a texel: its value, and where it stands in steps of its format.
type Number = (f32, f64);

impl Texels {
    /// By the card's format; words where that says nothing.
    pub(super) fn of(format: u32) -> Texels {
        match format {
            1 | 2 => Texels::Floats(4),
            5 | 6 => Texels::Floats(3),
            15 | 16 => Texels::Floats(2),
            39..=41 => Texels::Floats(1),
            9 | 10 => Texels::Halves(4),
            33 | 34 => Texels::Halves(2),
            53 | 54 => Texels::Halves(1),
            26 => Texels::Small,
            67 => Texels::Shared,
            11 => Texels::Parts(4, 2, false),
            13 => Texels::Parts(4, 2, true),
            35 => Texels::Parts(2, 2, false),
            37 => Texels::Parts(2, 2, true),
            55 | 56 => Texels::Parts(1, 2, false),
            58 => Texels::Parts(1, 2, true),
            27..=29 | 87 | 88 | 90..=93 => Texels::Parts(4, 1, false),
            31 => Texels::Parts(4, 1, true),
            48 | 49 => Texels::Parts(2, 1, false),
            51 => Texels::Parts(2, 1, true),
            60 | 61 | 65 => Texels::Parts(1, 1, false),
            63 => Texels::Parts(1, 1, true),
            23 | 24 => Texels::Tens,
            3 | 4 => Texels::Whole(4, 4),
            7 | 8 => Texels::Whole(3, 4),
            17 | 18 => Texels::Whole(2, 4),
            42 | 43 => Texels::Whole(1, 4),
            12 | 14 => Texels::Whole(4, 2),
            36 | 38 => Texels::Whole(2, 2),
            57 | 59 => Texels::Whole(1, 2),
            30 | 32 => Texels::Whole(4, 1),
            50 | 52 => Texels::Whole(2, 1),
            62 | 64 => Texels::Whole(1, 1),
            _ => Texels::Word,
        }
    }

    pub(super) fn bytes(self) -> usize {
        match self {
            Texels::Floats(n) => 4 * n,
            Texels::Halves(n) => 2 * n,
            Texels::Parts(n, each, _) | Texels::Whole(n, each) => n * each,
            Texels::Small | Texels::Shared | Texels::Tens | Texels::Word => 4,
        }
    }

    fn numbers(self) -> usize {
        match self {
            Texels::Floats(n) | Texels::Halves(n) | Texels::Parts(n, ..) | Texels::Whole(n, _) => n,
            Texels::Small | Texels::Shared => 3,
            Texels::Tens => 4,
            Texels::Word => 1,
        }
    }

    /// So many steps are rounding.
    fn rounding(self) -> f64 {
        match self {
            Texels::Floats(_) | Texels::Halves(_) | Texels::Word => 8.0,
            Texels::Small | Texels::Shared => 2.0,
            Texels::Parts(_, 2, _) => 32.0,
            Texels::Parts(..) | Texels::Tens => 1.0,
            Texels::Whole(..) => 0.0,
        }
    }

    /// The numbers of the texel at the front of `b`.
    fn read(self, b: &[u8]) -> [Number; 4] {
        let two = |i: usize| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]);
        let four = |i: usize| u32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        let mut out = [(0.0, 0.0); 4];
        for (i, o) in out.iter_mut().enumerate().take(self.numbers()) {
            *o = match self {
                Texels::Floats(_) => (f32::from_bits(four(i)), standing(four(i))),
                Texels::Halves(_) => {
                    let v = two(i);
                    let at = f64::from(v & 0x7fff);
                    (half(v), if v >> 15 != 0 { -at } else { at })
                }
                Texels::Small => {
                    let (shift, fraction) = [(0, 6), (11, 6), (22, 5)][i];
                    let v = four(0) >> shift & ((1 << (fraction + 5)) - 1);
                    (small(v, fraction), v.into())
                }
                Texels::Shared => {
                    let (e, m) = (four(0) >> 27, four(0) >> (9 * i) & 0x1ff);
                    let v = m as f32 * 2f32.powi(e as i32 - 24);
                    // (In steps of the greatest number that shares the exponent.)
                    (v, f64::from(m) + 256.0 * f64::from(e))
                }
                Texels::Parts(_, 1, false) => (f32::from(b[i]) / 255.0, b[i].into()),
                Texels::Parts(_, 1, true) => (f32::from(b[i] as i8) / 127.0, f64::from(b[i] as i8)),
                Texels::Parts(_, _, false) => (f32::from(two(i)) / 65535.0, two(i).into()),
                Texels::Parts(_, _, true) => (f32::from(two(i) as i16) / 32767.0, f64::from(two(i) as i16)),
                Texels::Tens => {
                    let (v, most) = if i < 3 { (four(0) >> (10 * i) & 0x3ff, 1023.0) } else { (four(0) >> 30, 3.0) };
                    (v as f32 / most, v.into())
                }
                Texels::Whole(_, each) => {
                    let v = match each {
                        1 => b[i].into(),
                        2 => two(i).into(),
                        _ => four(i),
                    };
                    (v as f32, v.into())
                }
                Texels::Word => {
                    let v = four(0);
                    if likely(v) { (f32::from_bits(v), standing(v)) } else { (v as f32, WHOLE + f64::from(v)) }
                }
            };
        }
        out
    }
}

/// Whether a word may be a number of 32 bits somebody computed: nought, or of a size that means something.
fn likely(v: u32) -> bool {
    v & 0x7fff_ffff == 0 || (0x2800_0000..0x5800_0000).contains(&(v & 0x7fff_ffff)) || v & 0x7f80_0000 == 0x7f80_0000
}

/// The results of one row, in this order: before, the title's, the title's again, ours.
pub(super) type Row<'a> = [&'a [u8]; 4];

/// One number of a texel over all that changed.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Channel {
    /// The means of the title's and of ours.
    pub(super) sums: [f64; 2],
    /// How large the numbers are.
    pub(super) size: f64,
    /// Of the distance, and the greatest one.
    pub(super) apart: f64,
    pub(super) most: f64,
}

/// A texel that differs: where (column, row), and what was there, the title's and ours.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub(super) at: [u32; 2],
    pub(super) says: [[f32; 4]; 3],
    far: f64,
}

/// What came of it.
#[derive(Clone, Debug)]
pub(super) struct Found {
    texels: Texels,
    pub(super) all: u64,
    /// Texels the title's program changed, those ours did, those only the one or the other did.
    pub(super) changed: [u64; 2],
    pub(super) alone: [u64; 2],
    /// Texels the title's own two runs differ in; ours and either of them.
    pub(super) own: u64,
    pub(super) other: u64,
    /// The same, by more than rounding.
    pub(super) own_far: u64,
    pub(super) far: u64,
    /// Numbers that are none, in the title's and in ours.
    pub(super) none: [u64; 2],
    pub(super) channels: [Channel; 4],
    counted: u64,
    /// Texels by their distance: up to 1, 2, 4, 8, 32, 128, 1024 steps, and more.
    pub(super) steps: [u64; 8],
    /// The farthest, and what is farther than rounding lies between these columns and rows.
    pub(super) places: Vec<Place>,
    pub(super) within: Option<[[u32; 2]; 2]>,
    sums: [[u64; SIZES.len()]; 3],
    /// Bytes of the buffer whose things were summed.
    bytes: usize,
}

/// Sizes in words of what a program may put into a list in any order.
const SIZES: [usize; 9] = [1, 2, 3, 4, 5, 6, 8, 12, 16];
const PLACES: usize = 6;
const STEPS: [f64; 7] = [1.0, 2.0, 4.0, 8.0, 32.0, 128.0, 1024.0];

/// What is to be said of the whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Verdict {
    /// Bit by bit, or as often as not with the one of the title's two runs or the other.
    Same,
    /// But for rounding.
    Near,
    /// The same things in another order, as the title's own runs may have them.
    Set,
    /// The title's own two runs differ as much.
    Restless,
    Different,
}

impl Found {
    pub(super) fn new(texels: Texels) -> Found {
        Found {
            texels,
            all: 0,
            changed: [0; 2],
            alone: [0; 2],
            own: 0,
            other: 0,
            own_far: 0,
            far: 0,
            none: [0; 2],
            channels: Default::default(),
            counted: 0,
            steps: [0; 8],
            places: Vec::new(),
            within: None,
            sums: [[0; SIZES.len()]; 3],
            bytes: 0,
        }
    }

    /// How large the numbers are that were written: out of some of the rows, before [`Self::row`] is asked.
    pub(super) fn size(&mut self, row: Row) {
        let n = self.texels.bytes();
        for (_, is) in row[0].chunks_exact(n).zip(row[1].chunks_exact(n)).step_by(if row[0].len() > 256 { 7 } else { 1 }).filter(|(was, is)| was != is) {
            let v = self.texels.read(is);
            for (c, (v, _)) in self.channels.iter_mut().zip(v) {
                if v.is_finite() {
                    c.size += f64::from(v.abs());
                }
            }
            self.counted += 1;
        }
    }

    /// All those rows were told.
    pub(super) fn sized(&mut self) {
        let n = std::mem::take(&mut self.counted).max(1) as f64;
        self.channels.iter_mut().for_each(|c| c.size /= n);
    }

    /// The distance of two texels in steps, the greatest of their numbers; nought where it is so small beside what else is there that
    /// nobody sees it.
    fn distance(&self, a: &[Number; 4], b: &[Number; 4]) -> f64 {
        let mut far = 0f64;
        for ((a, b), c) in a.iter().zip(b).zip(&self.channels) {
            let apart = f64::from((a.0 - b.0).abs());
            // (There is no rounding in whole numbers.)
            if a.1 != b.1 && (matches!(self.texels, Texels::Whole(..)) || a.1.abs().max(b.1.abs()) >= WHOLE) {
                return f64::INFINITY;
            }
            if a.0.is_nan() != b.0.is_nan() || a.0.is_infinite() != b.0.is_infinite() {
                far = f64::INFINITY;
            } else if apart > 0.002 * c.size {
                far = far.max((a.1 - b.1).abs());
            }
        }
        far
    }

    /// Row `y`.
    pub(super) fn row(&mut self, y: u32, row: Row) {
        let n = self.texels.bytes();
        self.all += (row[0].len() / n) as u64;
        if row[1] == row[2] && row[1] == row[3] && row[0] == row[1] {
            return;
        }
        for x in 0..row[0].len() / n {
            let of = row.map(|r| &r[n * x..n * (x + 1)]);
            let [was, title, again, ours] = of;
            let changed = [title != was, ours != was];
            if !changed[0] && !changed[1] && again == title {
                continue;
            }
            for i in 0..2 {
                self.changed[i] += u64::from(changed[i]);
                self.alone[i] += u64::from(changed[i] && !changed[1 - i]);
            }
            let [a, b] = [title, ours].map(|b| self.texels.read(b));
            for (c, (a, b)) in self.channels.iter_mut().zip(a.iter().zip(&b)) {
                for (sum, v) in c.sums.iter_mut().zip([a.0, b.0]) {
                    *sum += if v.is_finite() { v.into() } else { 0.0 };
                }
                let apart = f64::from((a.0 - b.0).abs());
                if apart.is_finite() {
                    c.apart += apart;
                    c.most = c.most.max(apart);
                }
            }
            self.counted += 1;
            for (n, v) in self.none.iter_mut().zip([&a, &b]) {
                *n += u64::from(v.iter().any(|v| !v.0.is_finite()));
            }
            if again != title {
                self.own += 1;
                self.own_far += u64::from(self.distance(&a, &self.texels.read(again)) > self.texels.rounding());
            }
            if ours == title || ours == again {
                continue;
            }
            self.other += 1;
            let far = self.distance(&a, &b);
            self.steps[STEPS.iter().position(|s| far <= *s).unwrap_or(7)] += 1;
            if far > self.texels.rounding() {
                self.far += 1;
                let at = [x as u32, y];
                let [low, high] = self.within.get_or_insert([at; 2]);
                (0..2).for_each(|i| (low[i], high[i]) = (low[i].min(at[i]), high[i].max(at[i])));
                self.place(Place { at, far, says: [self.texels.read(was), a, b].map(|v| v.map(|v| v.0)) });
            }
        }
    }

    /// One of the farthest: the first few of each size, not all from one spot.
    fn place(&mut self, p: Place) {
        let near = |q: &Place| q.at[0].abs_diff(p.at[0]) < 16 && q.at[1].abs_diff(p.at[1]) < 16;
        if let Some(q) = self.places.iter_mut().find(|q| near(q)) {
            if p.far > q.far {
                *q = p;
            }
        } else if self.places.len() < PLACES {
            self.places.push(p);
        } else if let Some(q) = self.places.iter_mut().min_by(|a, b| a.far.total_cmp(&b.far))
            && p.far > q.far
        {
            *q = p;
        }
    }

    /// The bytes of a buffer as a whole: whether the same things are in it, whatever their order. (The sum of a number for each, for things of
    /// several sizes.)
    pub(super) fn things(&mut self, all: Row) {
        self.bytes = all[0].len();
        for (sums, bytes) in self.sums.iter_mut().zip(&all[1..]) {
            for (sum, words) in sums.iter_mut().zip(SIZES) {
                for (i, thing) in bytes.chunks_exact(4 * words).enumerate() {
                    // (What is left where neither wrote stands in both.)
                    if all[0].get(4 * words * i..4 * words * (i + 1)) == Some(thing) {
                        continue;
                    }
                    let mut h = 0xcbf2_9ce4_8422_2325u64;
                    for w in thing.chunks_exact(4) {
                        h = (h ^ u64::from(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        h ^= h >> 29;
                    }
                    *sum = sum.wrapping_add(h);
                }
            }
        }
    }

    /// The largest things of which the title's and ours have the same, in words.
    pub(super) fn same_things(&self, with: usize) -> Option<usize> {
        // (A size that does not go into the buffer leaves some of it out, and one nothing was summed of is no proof.)
        let whole = |i: usize| self.bytes.is_multiple_of(4 * SIZES[i]) && self.bytes > 4 * SIZES[i] && self.sums[0][i] != 0;
        SIZES.iter().enumerate().rev().find(|&(i, _)| whole(i) && self.sums[0][i] == self.sums[with][i]).map(|(_, &n)| n)
    }

    pub(super) fn verdict(&self) -> Verdict {
        match () {
            () if self.other == 0 => Verdict::Same,
            () if self.far == 0 => Verdict::Near,
            () if self.same_things(2).is_some_and(|n| n > 1 || self.same_things(1) == Some(1)) => Verdict::Set,
            () if self.own_far != 0 && self.far <= 2 * self.own_far => Verdict::Restless,
            () => Verdict::Different,
        }
    }
}

/// `least..most` without what nobody needs to know.
fn number(v: f64) -> String {
    if v != 0.0 && !(1e-3..1e6).contains(&v.abs()) { format!("{v:.3e}") } else { format!("{v:.4}") }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {} of {} written, ours {}", self.verdict(), self.changed[0], self.all, self.changed[1])?;
        if self.alone != [0; 2] {
            write!(f, " (alone {} and {})", self.alone[0], self.alone[1])?;
        }
        if self.own != 0 {
            write!(f, "; its own runs differ in {} ({} far)", self.own, self.own_far)?;
        }
        if self.none != [0; 2] {
            write!(f, "; no numbers {} and {}", self.none[0], self.none[1])?;
        }
        if self.other == 0 {
            return Ok(());
        }
        write!(f, "; other {} ({} far), steps {:?}", self.other, self.far, self.steps)?;
        let n = self.counted.max(1) as f64;
        for c in self.channels.iter().take(self.texels.numbers()) {
            write!(f, "; mean {} ours {} apart {} most {}", number(c.sums[0] / n), number(c.sums[1] / n), number(c.apart / n), number(c.most))?;
        }
        if let Some(w) = self.within {
            write!(f, "; within {:?} to {:?}", w[0], w[1])?;
        }
        if let (Some(a), Some(b)) = (self.same_things(2), self.same_things(1)) {
            write!(f, "; the same things of {a} words (its own of {b})")?;
        }
        let numbers = self.texels.numbers();
        for p in &self.places {
            let says = p.says.map(|v| v[..numbers].iter().map(|v| number((*v).into())).collect::<Vec<_>>().join(" "));
            write!(f, "; at {:?} was {} title {} ours {}", p.at, says[0], says[1], says[2])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn found(texels: Texels, rows: [&[u8]; 4]) -> Found {
        let mut f = Found::new(texels);
        f.size(rows);
        f.sized();
        f.row(0, rows);
        f.things(rows);
        f
    }

    #[test]
    fn formats_are_read_as_the_card_stores_them() {
        let read = |t: Texels, w: &[u32]| t.read(&bytes(w)).map(|n| n.0);
        assert_eq!(read(Texels::Halves(4), &[0x3c00_c000, 0x7bff_0001]), [-2.0, 1.0, 2f32.powi(-24), 65504.0]);
        // (One half in each of the three: exponent 14.)
        assert_eq!(read(Texels::Small, &[14 << 6 | 14 << 17 | 14 << 27]), [0.5, 0.5, 0.5, 0.0]);
        assert_eq!(read(Texels::Shared, &[16 << 27 | 256 | 128 << 9 | 511 << 18]), [1.0, 0.5, 511.0 / 256.0, 0.0]);
        assert_eq!(read(Texels::Tens, &[1023 | 3 << 30]), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(read(Texels::Parts(4, 1, false), &[0xff00_00ff]), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(read(Texels::Parts(2, 2, true), &[0x8001_7fff]), [1.0, -1.0, 0.0, 0.0]);
        assert_eq!(read(Texels::Word, &[7]), [7.0, 0.0, 0.0, 0.0]);
        assert_eq!(read(Texels::Word, &[1.5f32.to_bits()]), [1.5, 0.0, 0.0, 0.0]);
        for (format, size) in [(2, 16), (10, 8), (26, 4), (28, 4), (24, 4), (34, 4), (54, 2), (61, 1), (56, 2), (41, 4), (42, 4), (0, 4)] {
            assert_eq!(Texels::of(format).bytes(), size, "format {format}");
        }
    }

    #[test]
    fn rounding_is_told_from_a_fault() {
        let was = bytes(&[0; 4]);
        let title = bytes(&[1.0f32, 2.0, 3.0, 4.0].map(f32::to_bits));
        let near = bytes(&[1.0f32, 2.000_01, 3.0, 3.999_99].map(f32::to_bits));
        // (As a program that keeps its colours in whole numbers has them.)
        let cut = bytes(&[1.0f32, 2.0, 3.5, 4.0].map(f32::to_bits));
        let t = Texels::Floats(1);
        assert_eq!(found(t, [&was, &title, &title, &title]).verdict(), Verdict::Same);
        let f = found(t, [&was, &title, &title, &near]);
        assert_eq!((f.verdict(), f.other, f.far, f.changed), (Verdict::Near, 2, 0, [4, 4]));
        let f = found(t, [&was, &title, &title, &cut]);
        assert_eq!((f.verdict(), f.far, f.places[0].at, f.within), (Verdict::Different, 1, [2, 0], Some([[2, 0]; 2])));
        assert!(f.to_string().starts_with("Different 4 of 4 written, ours 4; other 1 (1 far)"), "{f}");
        // One that is not written, and one that is no number.
        let f = found(t, [&was, &title, &title, &bytes(&[1.0f32, 0.0, 3.0, f32::NAN].map(f32::to_bits))]);
        assert_eq!((f.verdict(), f.alone, f.none, f.far), (Verdict::Different, [1, 0], [0, 1], 2));
        // The title's own two runs are as far apart.
        assert_eq!(found(t, [&was, &title, &cut, &cut]).verdict(), Verdict::Same);
        let third = bytes(&[1.0f32, 2.0, 3.8, 4.0].map(f32::to_bits));
        assert_eq!(found(t, [&was, &title, &cut, &third]).verdict(), Verdict::Restless);
        // A tiny number beside large ones.
        let [a, b] = [1e-7f32, 0.0].map(|v| bytes(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, v].map(f32::to_bits)));
        assert_eq!(found(t, [&bytes(&[0; 8]), &a, &a, &b]).verdict(), Verdict::Near);
    }

    #[test]
    fn a_list_in_another_order_is_the_same_list() {
        let was = bytes(&[0; 8]);
        let title = bytes(&[1, 10, 2, 20, 3, 30, 0, 0]);
        let again = bytes(&[2, 20, 1, 10, 3, 30, 0, 0]);
        let ours = bytes(&[3, 30, 2, 20, 1, 10, 0, 0]);
        let f = found(Texels::Word, [&was, &title, &again, &ours]);
        assert_eq!((f.verdict(), f.same_things(2)), (Verdict::Set, Some(2)));
        // Another thing in it.
        let other = bytes(&[3, 30, 2, 20, 1, 11, 0, 0]);
        assert_ne!(found(Texels::Word, [&was, &title, &again, &other]).verdict(), Verdict::Set);
        // The words of two things mixed up: only words are the same, and the title keeps its things whole.
        let mixed = bytes(&[3, 20, 2, 30, 1, 10, 0, 0]);
        assert_ne!(found(Texels::Word, [&was, &title, &again, &mixed]).verdict(), Verdict::Set);
    }
}
