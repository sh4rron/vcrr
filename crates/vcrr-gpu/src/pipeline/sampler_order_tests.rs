use super::*;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vcrr-sampler-order-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A run whose driver numbers the samplers as `numbering` says.
struct Run {
    numbering: u8,
    salt: u32,
    /// Refuses every blob, as after a change of driver.
    refuses: bool,
}

fn run(numbering: u8, salt: u32) -> Run {
    Run { numbering, salt, refuses: false }
}

impl Prover for Run {
    fn prove(&self) -> Result<Proof, String> {
        let part = Part { answers: vec![7, 8], blob: vec![self.numbering; 5] };
        Ok(Proof { salt: self.salt, parts: vec![part] })
    }

    fn holds(&self, proof: &Proof) -> Result<Option<bool>, String> {
        Ok((!self.refuses).then(|| proof.parts[0].blob == [self.numbering; 5]))
    }
}

#[test]
fn a_run_finds_the_order_of_its_own_numbering_only() {
    let dir = Dir::new("find");
    let first = find(&dir.0, &run(0, 1)).unwrap();
    let other = find(&dir.0, &run(1, 2)).unwrap();
    assert_eq!((first.1, other.1), (0, 1));
    assert_ne!(first.0, other.0, "blobs of another numbering have other names");
    assert_eq!(find(&dir.0, &run(0, 3)).unwrap(), first, "found again in a later run");
    assert_eq!(find(&dir.0, &run(1, 4)).unwrap(), other);
    for n in 2..KEPT as u8 {
        assert_eq!(find(&dir.0, &run(n, 9)).unwrap().1, usize::from(n));
    }
    assert_eq!(find(&dir.0, &run(100, 9)).unwrap().0, Order::OwnRun, "no place left");
    assert_eq!(find(&dir.0, &run(0, 9)).unwrap(), first);
}

#[test]
fn a_broken_or_refused_proof_is_made_anew() {
    let dir = Dir::new("broken");
    let first = find(&dir.0, &run(0, 1)).unwrap();
    let path = dir.0.join("sampler-order-0.bin");
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() - 3]).unwrap();
    let second = find(&dir.0, &run(0, 2)).unwrap();
    assert_eq!(second.1, 0);
    assert_ne!(second.0, first.0);
    let third = find(&dir.0, &Run { refuses: true, ..run(0, 3) }).unwrap();
    assert_eq!(third.1, 0);
    assert_ne!(third.0, second.0);
    let files = std::fs::read_dir(&dir.0).unwrap().count();
    assert_eq!(files, 1, "no temporary file stays");
}

#[test]
fn a_proof_reads_back_as_written() {
    let proof = Proof {
        salt: 77,
        parts: vec![
            Part { answers: vec![1, 2, 3], blob: vec![4; 9] },
            Part { answers: Vec::new(), blob: Vec::new() },
        ],
    };
    let bytes = proof.bytes();
    assert_eq!(Proof::parse(&bytes), Some(proof));
    for cut in 0..bytes.len() {
        assert_eq!(Proof::parse(&bytes[..cut]), None);
    }
}

#[test]
fn the_check_reads_through_every_title_sampler_once() {
    assert_eq!(PARTS[0].start, 0);
    assert_eq!(PARTS[0].end, PARTS[1].start);
    assert_eq!(PARTS[1].end, TITLE.len());
    for part in PARTS {
        assert!(part.len() <= 16, "the compiler takes 16 sampler registers");
        assert!((part.len() * READS.len() * 4) < OUT as usize - 4);
        let text = source(part.clone(), 5);
        assert_eq!(text.matches(": register(s").count(), part.len());
        assert_eq!(text.matches("asuint(").count(), part.len() * READS.len());
    }
}

/// Needs a card: its proof holds in the process that made it, and the title's
/// samplers do not all read the same. Run it alone: another test of the card
/// removes the device they share.
#[test]
#[ignore = "needs a D3D12 card"]
fn the_card_proves_its_own_order() {
    let device = &crate::host::host().expect("a device").device;
    let bench = Bench::new(device).unwrap();
    let proof = bench.prove().unwrap();
    assert_eq!(bench.holds(&proof).unwrap(), Some(true));
    let answers: Vec<_> = proof.parts.iter().flat_map(|p| p.answers.chunks_exact(READS.len())).collect();
    assert_eq!(answers.len(), TITLE.len());
    assert_ne!(answers[0], answers[1], "clamp and wrap");
}
