//! What a mesh program hands on to the pixel program behind it. A PC's mesh program may hand on 32 KB in all; some of the console's hand on
//! more. Their translation hands on the position alone, and the translator makes both halves of a pair with only what the pixel program reads
//! (`emit::link_mesh`, `emit::link_pixel`, as the classic version does for each such pipeline). Here is which programs those are and which
//! belong together. (The idea of finding the pairs by what they declare: upstream, `emit/handed.rs`.)
use vcrr_shader::{Container, FourCC};

/// A value between two programs: not one of the hardware's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Value {
    name: String,
    index: u32,
    row: u32,
    /// Its components in the row, and those of them that are read (all, for one that is handed on).
    mask: u8,
    read: u8,
}

/// The values of a signature part.
fn values(part: &[u8]) -> Result<Vec<Value>, String> {
    let word = |at: usize| part.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four"))).ok_or("a signature cut short");
    let first = word(4)? as usize;
    let mut out = Vec::new();
    for at in (0..word(0)? as usize).map(|i| first + 32 * i) {
        let name = part.get(word(at + 4)? as usize..).and_then(|s| s.split(|&b| b == 0).next()).ok_or("a signature cut short")?;
        let [mask, read, ..] = word(at + 24)?.to_le_bytes();
        // (Nought: no value of the hardware's.)
        if word(at + 12)? == 0 {
            out.push(Value { name: String::from_utf8_lossy(name).to_ascii_lowercase(), index: word(at + 8)?, row: word(at + 20)?, mask, read });
        }
    }
    Ok(out)
}

fn of(container: &[u8], part: FourCC) -> Result<Vec<Value>, String> {
    let c = Container::parse(container).map_err(|e| e.to_string())?;
    c.part(part).map_or(Ok(Vec::new()), |p| values(p.data))
}

/// The values the program in `container` hands on (`outputs`) or takes, by name.
pub(crate) fn declared(container: &[u8], outputs: bool) -> Result<Vec<(String, u32, u8)>, String> {
    let mut out: Vec<_> = of(container, if outputs { FourCC::OSG1 } else { FourCC::ISG1 })?.into_iter().map(|v| (v.name, v.index, v.mask)).collect();
    out.sort();
    Ok(out)
}

/// Whether the program in `container` is a mesh program (it hands on values) or a pixel program (it takes some); `None`: another one.
pub(crate) fn stage(container: &[u8]) -> Option<bool> {
    // (The kind of a program stands in the upper half of the first word of its part.)
    let c = Container::parse(container).ok()?;
    let kind = u32::from_le_bytes(*c.part(FourCC::DXIL)?.data.first_chunk()?) >> 16;
    match kind {
        0 => Some(false),
        13 => Some(true),
        _ => None,
    }
}

/// Whether any of the values between the two stages has 16 bits (what `vcrr_shader`'s signatures call one).
pub(crate) fn halves(container: &[u8], outputs: bool) -> bool {
    let kinds = || {
        let c = Container::parse(container).ok()?;
        let part = c.part(if outputs { FourCC::OSG1 } else { FourCC::ISG1 })?.data;
        let word = |at: usize| Some(u32::from_le_bytes(*part.get(at..)?.first_chunk()?));
        let (count, first) = (word(0)? as usize, word(4)? as usize);
        (0..count).map(|i| Some((word(first + 32 * i + 12)?, word(first + 32 * i + 16)?))).collect::<Option<Vec<_>>>()
    };
    kinds().is_some_and(|all| all.iter().any(|&(system, kind)| system == 0 && kind == 6))
}

/// What the mesh program `code` hands on, and to how many vertices and primitives of which kind (first): as D3D12 has to find it for another to stand
/// in its place, a line for each value. (In whatever row: behind a mesh program a value is found by its name.)
pub(crate) fn interface(code: &[u8]) -> Result<Vec<String>, String> {
    let c = Container::parse(code).map_err(|e| e.to_string())?;
    let psv = c.part(FourCC::PSV0).ok_or("the code does not say what it hands on")?.data;
    let short = "the code's list of what it hands on is cut short";
    let byte = |at: usize| psv.get(at).copied().ok_or(short);
    let word = |at: usize| psv.get(at..).and_then(|b| b.first_chunk()).map(|b| u32::from_le_bytes(*b)).ok_or(short);
    let maxima = word(4 + 12)?;
    let mut out = vec![format!("{} vertices and {} primitives of kind {}", maxima & 0xffff, maxima >> 16, byte(4 + 27)?)];
    let [first, count] = [byte(4 + 28)?, byte(4 + 29)?.checked_add(byte(4 + 30)?).ok_or(short)?].map(usize::from);
    // Behind the resources: the names, the numbers behind them, and the values.
    let mut at = 4 + word(0)? as usize;
    let resources = word(at)? as usize;
    at += if resources == 0 { 4 } else { 8 + resources * word(at + 4)? as usize };
    let names = at + 4;
    at = names + word(at)? as usize;
    let numbers = at + 4;
    at = numbers + 4 * word(at)? as usize;
    let size = if count == 0 { 0 } else { word(at)? as usize };
    for value in (first..first + count).map(|i| at + 4 + i * size) {
        let name = psv.get(names + word(value)? as usize..).and_then(|s| s.split(|&b| b == 0).next()).ok_or(short)?;
        let (name, number) = (String::from_utf8_lossy(name).to_ascii_lowercase(), word(numbers + 4 * word(value + 4)? as usize)?);
        let [rows, _, columns, system, kind, weighed] = *psv.get(value + 8..).and_then(|b| b.first_chunk()).ok_or(short)?;
        let name = if system == 0 { name } else { format!("system value {system}, number ") };
        out.push(format!("{name}{number} ({rows} x {} of type {kind}, weighed as {weighed})", columns & 15));
    }
    Ok(out)
}

/// Whether the translation `code` of the mesh program in `container` hands on less than that does: too much for a PC.
pub(crate) fn too_much(container: &[u8], code: &[u8]) -> Result<bool, String> {
    Ok(of(container, FourCC::OSG1)?.len() > of(code, FourCC::OSG1)?.len())
}

/// `code` without everything but its signatures: all the translator looks at of the one half when it makes the other. (Eight thousand programs
/// are kept until the pairs are known.)
pub(crate) fn signatures(code: &[u8]) -> Result<Vec<u8>, String> {
    let c = Container::parse(code).map_err(|e| e.to_string())?;
    let parts: Vec<_> = [FourCC::ISG1, FourCC::OSG1].into_iter().filter_map(|p| c.part(p)).collect();
    let mut at = 32 + 4 * parts.len();
    let mut out = b"DXBC".to_vec();
    out.extend([0; 16]);
    out.extend([1, 0, 0, 0]);
    out.extend(((at + parts.iter().map(|p| 8 + p.data.len()).sum::<usize>()) as u32).to_le_bytes());
    out.extend((parts.len() as u32).to_le_bytes());
    for p in &parts {
        out.extend((at as u32).to_le_bytes());
        at += 8 + p.data.len();
    }
    for p in &parts {
        out.extend(p.fourcc.0);
        out.extend((p.data.len() as u32).to_le_bytes());
        out.extend(p.data);
    }
    Ok(out)
}

/// Of each value the mesh program in `container` hands on, how many components the translator lets through to a pixel program, the
/// translation `pixel`. Those for which it is the same can share a form. (`vcrr-shader`, `lower.rs`, `linked_exports`.)
pub(crate) fn columns(container: &[u8], pixel: &[u8]) -> Result<Vec<u32>, String> {
    let taken = of(pixel, FourCC::ISG1)?;
    let through = |out: &Value| {
        let (first, count) = (out.mask.trailing_zeros(), out.mask.count_ones());
        let of_one = |v: &Value| {
            let end = 8 - v.read.leading_zeros();
            if v.row != out.row || v.mask.trailing_zeros() < first || end > first + count { count } else { end - first }
        };
        taken.iter().filter(|v| v.read != 0 && v.index == out.index && v.name == out.name).map(of_one).max().unwrap_or(0)
    };
    Ok(of(container, FourCC::OSG1)?.iter().map(through).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A signature part of (name, index, hardware's number, row, mask, read).
    pub(crate) fn part(all: &[(&str, u32, u32, u32, u8, u8)]) -> Vec<u8> {
        let mut out = [all.len() as u32, 8].map(u32::to_le_bytes).concat();
        let mut name = 8 + 32 * all.len();
        for v in all {
            for w in [0, name as u32, v.1, v.2, 3, v.3] {
                out.extend(w.to_le_bytes());
            }
            out.extend([v.4, v.5, 0, 0, 0, 0, 0, 0]);
            name += v.0.len() + 1;
        }
        all.iter().for_each(|v| out.extend(v.0.bytes().chain([0])));
        out
    }

    fn container(fourcc: &[u8; 4], part: &[u8]) -> Vec<u8> {
        parts(&[(fourcc, part)])
    }

    pub(crate) fn parts(all: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let first = 0x20 + 4 * all.len();
        let size = first + all.iter().map(|(_, part)| 8 + part.len()).sum::<usize>();
        let mut out = [&b"DXBC"[..], &[0; 16], &[1, 0, 0, 0], &(size as u32).to_le_bytes(), &(all.len() as u32).to_le_bytes()].concat();
        let mut at = first;
        for (_, part) in all {
            out.extend((at as u32).to_le_bytes());
            at += 8 + part.len();
        }
        for (fourcc, part) in all {
            out.extend([&fourcc[..], &(part.len() as u32).to_le_bytes(), part].concat());
        }
        out
    }

    #[test]
    fn a_pixel_program_is_given_the_components_it_reads() {
        let mesh = container(b"OSG1", &part(&[("SV_Position", 0, 1, 0, 15, 0), ("TEXCOORD", 0, 0, 1, 7, 0), ("TEXCOORD", 1, 0, 2, 15, 0), ("COLOR", 0, 0, 3, 15, 0)]));
        // It reads y of the first, nothing of the second, and takes the last from another row: then all of it goes.
        let pixel = container(b"ISG1", &part(&[("texcoord", 0, 0, 1, 7, 2), ("TEXCOORD", 1, 0, 2, 15, 0), ("COLOR", 0, 0, 5, 15, 1)]));
        assert_eq!(columns(&mesh, &pixel).unwrap(), [2, 0, 4]);
        assert_eq!(declared(&mesh, true).unwrap(), [("color".to_owned(), 0, 15), ("texcoord".to_owned(), 0, 7), ("texcoord".to_owned(), 1, 15)]);
        let position = container(b"OSG1", &part(&[("SV_Position", 0, 1, 0, 15, 0)]));
        assert_eq!(declared(&signatures(&mesh).unwrap(), true), declared(&mesh, true));
        assert!(too_much(&mesh, &position).unwrap() && !too_much(&mesh, &mesh).unwrap());
    }

    #[test]
    fn halves_are_told_by_their_kind() {
        let mut p = part(&[("SV_Position", 0, 1, 0, 15, 0), ("TEXCOORD", 0, 0, 1, 15, 0)]);
        assert!(!halves(&container(b"OSG1", &p), true));
        // (The hardware's own do not count.)
        p[8 + 16] = 6;
        assert!(!halves(&container(b"OSG1", &p), true));
        p[8 + 32 + 16] = 6;
        assert!(halves(&container(b"OSG1", &p), true) && !halves(&container(b"OSG1", &p), false));
        let of = |kind: u32| stage(&container(b"DXIL", &(kind << 16 | 0x66).to_le_bytes()));
        assert_eq!([0, 13, 1, 5].map(of), [Some(false), Some(true), None, None]);
        assert_eq!(stage(b"no container"), None);
    }

    #[test]
    fn what_is_cut_short_is_an_error() {
        let mut p = part(&[("COLOR", 0, 0, 0, 15, 15)]);
        p.truncate(30);
        assert!(values(&p).is_err() && values(&[]).is_err());
    }
}
